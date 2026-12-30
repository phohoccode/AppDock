//! Crash-safe, TOCTOU-protected batch mutation executor consuming ONLY sealed
//! [`appdock_safety::ValidatedExecutionPlan`] values.
//!
//! Guarantees:
//! - Compile-time safety gating (no raw command or raw package-list execution path)
//! - Plan freshness, duplicate operation, session-generation, and physical-serial enforcement
//! - Pre-execution dynamic safety re-verification (prevents TOCTOU drift)
//! - Durable SQLite WAL journal written BEFORE and AFTER every ADB mutation
//! - NEVER retries an uncertain mutation after ADB disconnect/timeout; halts batch cleanly
//! - Single-package post-condition verification (no full-device rescan)
//! - Per-device sequential lock + global concurrency semaphore + cooperative cancellation

use crate::commands::{
    SinglePackageLiveState, build_action_commands, classify_oem_command_error, install_state_label,
    verify_device_physical_serial, verify_single_package_state,
};
use crate::error::{CoreError, CoreResult};
use crate::snapshot::live_matches_target;
use appdock_adb::{AdbError, AdbTransport};
use appdock_android::PackageId;
use appdock_safety::{
    PackageAction, UserAcknowledgments, ValidatedExecutionPlan, ValidatedStep,
    probe_dynamic_protections_for_device,
};
use appdock_store::{AppDockStore, JournalOperationRecord, JournalOperationStatus, NewJournalItem};
use jiff::Timestamp;
use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;
use tokio::sync::{Mutex as TokioMutex, Semaphore};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

/// Bounded concurrency guard: enforces strictly sequential mutation per physical device
/// (`concurrency = 1` per `physical_serial`) and bounds simultaneous devices globally.
#[derive(Debug, Clone)]
pub struct DeviceLockRegistry {
    per_device: Arc<StdMutex<HashMap<String, Arc<TokioMutex<()>>>>>,
    global_semaphore: Arc<Semaphore>,
}

impl Default for DeviceLockRegistry {
    fn default() -> Self {
        Self::new(4)
    }
}

impl DeviceLockRegistry {
    pub fn new(max_concurrent_devices: usize) -> Self {
        Self {
            per_device: Arc::new(StdMutex::new(HashMap::new())),
            global_semaphore: Arc::new(Semaphore::new(max_concurrent_devices.max(1))),
        }
    }

    pub fn device_mutex(&self, physical_serial: &str) -> Arc<TokioMutex<()>> {
        let mut map = self
            .per_device
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::clone(
            map.entry(physical_serial.to_string())
                .or_insert_with(|| Arc::new(TokioMutex::new(()))),
        )
    }

    pub fn global_semaphore(&self) -> Arc<Semaphore> {
        Arc::clone(&self.global_semaphore)
    }
}

#[derive(Debug, Clone)]
pub struct ExecutionOptions {
    pub per_command_timeout: Duration,
    pub stop_on_item_failure: bool,
    pub snapshot_id: Option<String>,
    /// Optional list of other accessible user IDs to observe for OEM cross-user drift.
    pub other_accessible_users: Vec<u32>,
}

impl Default for ExecutionOptions {
    fn default() -> Self {
        Self {
            per_command_timeout: Duration::from_secs(20),
            stop_on_item_failure: false,
            snapshot_id: None,
            other_accessible_users: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepExecutionOutcome {
    Committed,
    Failed,
    Uncertain,
    Skipped,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchStepPhase {
    Running,
    Finished(StepExecutionOutcome),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchProgressUpdate {
    /// 1-based index of the step being processed.
    pub step_index: usize,
    pub total_steps: usize,
    pub package_id: PackageId,
    pub action: PackageAction,
    pub phase: BatchStepPhase,
    pub succeeded_so_far: usize,
    pub failed_so_far: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepExecutionRecord {
    pub item_id: i64,
    pub package_id: PackageId,
    pub outcome: StepExecutionOutcome,
    pub observed_after_state: Option<String>,
    pub detail: Option<String>,
    pub cross_user_note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchExecutionReport {
    pub op_id: String,
    pub status: JournalOperationStatus,
    pub records: Vec<StepExecutionRecord>,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct BatchExecutor;

impl BatchExecutor {
    /// Executes a sealed [`ValidatedExecutionPlan`] under full safety, TOCTOU, and WAL journal invariants.
    ///
    /// `current_session_generation` is queried right before starting and before every step so
    /// a disconnect/reconnect during a batch immediately halts execution instead of silently
    /// continuing on a fresh session.
    #[allow(clippy::too_many_arguments)]
    pub async fn execute<T, G>(
        transport: &T,
        store: &mut AppDockStore,
        locks: &DeviceLockRegistry,
        plan: &ValidatedExecutionPlan,
        ack: UserAcknowledgments,
        options: ExecutionOptions,
        current_session_generation: G,
        cancel: CancellationToken,
    ) -> CoreResult<BatchExecutionReport>
    where
        T: AdbTransport + ?Sized,
        G: Fn() -> u64,
    {
        Self::execute_with_progress(
            transport,
            store,
            locks,
            plan,
            ack,
            options,
            current_session_generation,
            cancel,
            |_| {},
        )
        .await
    }

    /// Executes a sealed [`ValidatedExecutionPlan`] while reporting per-step progress updates
    /// immediately before and after each package mutation.
    #[allow(clippy::too_many_arguments)]
    pub async fn execute_with_progress<T, G, F>(
        transport: &T,
        store: &mut AppDockStore,
        locks: &DeviceLockRegistry,
        plan: &ValidatedExecutionPlan,
        ack: UserAcknowledgments,
        options: ExecutionOptions,
        current_session_generation: G,
        cancel: CancellationToken,
        mut on_progress: F,
    ) -> CoreResult<BatchExecutionReport>
    where
        T: AdbTransport + ?Sized,
        G: Fn() -> u64,
        F: FnMut(BatchProgressUpdate),
    {
        // 1. Plan freshness, acknowledgments, and non-empty check.
        plan.check_freshness(Timestamp::now())?;
        plan.check_acknowledgments(&ack)?;
        if plan.steps().is_empty() {
            return Err(CoreError::Safety(
                appdock_safety::SafetyError::EmptyExecutablePlan,
            ));
        }

        // 2. Session generation check (rejects plans created before a reconnect).
        let target = plan.target();
        let active_gen = current_session_generation();
        if active_gen != target.session_generation {
            return Err(CoreError::SessionGenerationMismatch {
                expected: target.session_generation,
                actual: active_gen,
            });
        }

        // 3. Acquire bounded global permit + per-device sequential lock.
        let _global_permit = locks
            .global_semaphore()
            .acquire_owned()
            .await
            .map_err(|_| CoreError::InvalidState("global execution semaphore closed".into()))?;
        let dev_lock = locks.device_mutex(&target.physical_serial);
        let _dev_guard = dev_lock.lock().await;

        // 4. Reject duplicate execution of an already-journaled plan/op_id.
        if store.operation_exists(plan.plan_id())? {
            return Err(CoreError::DuplicateOperation {
                op_id: plan.plan_id().to_string(),
            });
        }

        // 5. Re-verify device physical serial immediately before execution (TOCTOU guard).
        let live_serial = verify_device_physical_serial(
            transport,
            &target.transport_serial,
            options.per_command_timeout,
            cancel.clone(),
        )
        .await?;
        if live_serial != target.physical_serial {
            return Err(CoreError::DeviceIdentityMismatch {
                transport: target.transport_serial.clone(),
                expected: target.physical_serial.clone(),
                actual: live_serial,
            });
        }

        // 6. Re-verify dynamic protection conditions immediately before execution (TOCTOU guard)
        // for any plan that contains destructive actions.
        verify_pre_execution_dynamic_protections(transport, plan, cancel.clone()).await?;

        // 7. Create durable SQLite WAL operation & all Pending items BEFORE any ADB mutation.
        let (op_id, planned_rows) = seed_journal_operation(store, plan, &options)?;

        // 8. Execute sequentially with cancellation, TOCTOU checks, write-ahead journal, and post-checks.
        let total_steps = planned_rows.len();
        let mut records = Vec::with_capacity(total_steps);
        let mut had_failure = false;
        let mut succeeded_so_far = 0usize;
        let mut failed_so_far = 0usize;
        let mut halted_status: Option<JournalOperationStatus> = None;

        for (pos, (item_id, step, cmds)) in planned_rows.iter().enumerate() {
            // Check cooperative cancellation before starting this step.
            if cancel.is_cancelled() {
                mark_remaining_items(
                    store,
                    &planned_rows[pos..],
                    &mut records,
                    StepExecutionOutcome::Skipped,
                    "Cancelled by user before step started",
                )?;
                halted_status = Some(JournalOperationStatus::Cancelled);
                break;
            }

            on_progress(BatchProgressUpdate {
                step_index: pos + 1,
                total_steps,
                package_id: step.package_id.clone(),
                action: step.effective_action,
                phase: BatchStepPhase::Running,
                succeeded_so_far,
                failed_so_far,
            });

            // Re-check session generation (detects reconnect during batch!).
            let cur_gen = current_session_generation();
            if cur_gen != target.session_generation {
                let msg = format!(
                    "Session generation changed mid-batch (expected {}, got {cur_gen}); halting batch",
                    target.session_generation
                );
                warn!(op_id = %op_id, "{msg}");
                mark_remaining_items(
                    store,
                    &planned_rows[pos..],
                    &mut records,
                    StepExecutionOutcome::Interrupted,
                    &msg,
                )?;
                halted_status = Some(JournalOperationStatus::Interrupted);
                break;
            }

            // Re-verify device physical serial before sending mutation.
            match verify_device_physical_serial(
                transport,
                &target.transport_serial,
                options.per_command_timeout,
                cancel.clone(),
            )
            .await
            {
                Ok(serial) if serial == target.physical_serial => {}
                Ok(wrong_serial) => {
                    let msg = format!(
                        "Device identity changed mid-batch: expected '{}', saw '{wrong_serial}'",
                        target.physical_serial
                    );
                    warn!(op_id = %op_id, "{msg}");
                    mark_remaining_items(
                        store,
                        &planned_rows[pos..],
                        &mut records,
                        StepExecutionOutcome::Interrupted,
                        &msg,
                    )?;
                    halted_status = Some(JournalOperationStatus::Interrupted);
                    break;
                }
                Err(e) => {
                    if cancel.is_cancelled() {
                        mark_remaining_items(
                            store,
                            &planned_rows[pos..],
                            &mut records,
                            StepExecutionOutcome::Skipped,
                            "Cancelled by user before step executed",
                        )?;
                        halted_status = Some(JournalOperationStatus::Cancelled);
                    } else {
                        let msg = format!("Lost device before step '{}': {e}", step.package_id);
                        warn!(op_id = %op_id, "{msg}");
                        mark_remaining_items(
                            store,
                            &planned_rows[pos..],
                            &mut records,
                            StepExecutionOutcome::Interrupted,
                            &msg,
                        )?;
                        halted_status = Some(JournalOperationStatus::Interrupted);
                    }
                    break;
                }
            }

            // Pre-step TOCTOU verification: ensure live package state still matches plan expectation.
            let pre_state = match verify_single_package_state(
                transport,
                &target.transport_serial,
                &step.package_id,
                target.user_id,
                plan.device_sdk(),
                options.per_command_timeout,
                cancel.clone(),
            )
            .await
            {
                Ok(st) => st,
                Err(e) => {
                    if cancel.is_cancelled() {
                        mark_remaining_items(
                            store,
                            &planned_rows[pos..],
                            &mut records,
                            StepExecutionOutcome::Skipped,
                            "Cancelled by user before step executed",
                        )?;
                        halted_status = Some(JournalOperationStatus::Cancelled);
                    } else {
                        let msg = format!(
                            "Failed pre-step verification for '{}': {e}",
                            step.package_id
                        );
                        mark_remaining_items(
                            store,
                            &planned_rows[pos..],
                            &mut records,
                            StepExecutionOutcome::Interrupted,
                            &msg,
                        )?;
                        halted_status = Some(JournalOperationStatus::Interrupted);
                    }
                    break;
                }
            };

            let pre_matches = matches!(
                pre_state,
                SinglePackageLiveState::Present { state, .. } if state == step.expected_before_state
            );
            if !pre_matches {
                let reason = format!(
                    "TOCTOU drift: expected before_state={}, observed {}",
                    install_state_label(step.expected_before_state),
                    pre_state.state_label()
                );
                store.mark_item_skipped(*item_id, &reason)?;
                records.push(StepExecutionRecord {
                    item_id: *item_id,
                    package_id: step.package_id.clone(),
                    outcome: StepExecutionOutcome::Skipped,
                    observed_after_state: Some(pre_state.state_label().to_string()),
                    detail: Some(reason),
                    cross_user_note: None,
                });
                had_failure = true;
                failed_so_far += 1;
                on_progress(BatchProgressUpdate {
                    step_index: pos + 1,
                    total_steps,
                    package_id: step.package_id.clone(),
                    action: step.effective_action,
                    phase: BatchStepPhase::Finished(StepExecutionOutcome::Skipped),
                    succeeded_so_far,
                    failed_so_far,
                });
                continue;
            }

            // Snapshot cross-user state before mutation if additional users are monitored.
            let cross_before = capture_other_users_state(
                transport,
                &target.transport_serial,
                &step.package_id,
                &options.other_accessible_users,
                plan.device_sdk(),
                options.per_command_timeout,
                cancel.clone(),
            )
            .await;

            // WRITE-AHEAD JOURNAL: persist `Executing` BEFORE sending the ADB mutation command!
            store.mark_item_executing(*item_id)?;

            // Execute primary mutation command (and optional secondary command like force-stop).
            // Once a step enters `Executing`, do NOT abort its in-flight I/O or post-condition
            // verification on cooperative batch cancellation — let the in-flight step conclude
            // cleanly under `per_command_timeout`, then cancel before starting the next step.
            let step_cancel = CancellationToken::new();
            let StepCommandRun {
                combined_stdout,
                mut cmd_error,
                uncertain_transport_err,
            } = run_step_adb_commands(
                transport,
                &target.transport_serial,
                cmds,
                options.per_command_timeout,
                step_cancel.clone(),
            )
            .await;

            // Read-only Deep Sleep diagnosis when `pm enable` hits a non-root SecurityException
            // (e.g., Samsung One UI Deep Sleeping Apps: `enabled=4` / `lastDisabledCaller: auto_disabler`).
            if step.effective_action == PackageAction::Enable
                && let Some(ref orig_err) = cmd_error
                && (orig_err.contains("SecurityException")
                    || orig_err.contains("Insufficient shell permissions"))
                && let Ok(dump) = transport
                    .shell(
                        &target.transport_serial,
                        &format!("dumpsys package {}", step.package_id.as_str()),
                        Some(Duration::from_secs(6)),
                        step_cancel.clone(),
                    )
                    .await
                && appdock_android::is_deep_sleeping_in_dumpsys(&dump.stdout, target.user_id)
            {
                cmd_error = Some(format!(
                    "DEEP_SLEEPING_APP (enabled=4 / auto_disabler): {orig_err}"
                ));
            }

            if let Some(uncertain_msg) = uncertain_transport_err {
                warn!(op_id = %op_id, pkg = %step.package_id, "{uncertain_msg}");
                store.mark_item_uncertain(*item_id, &uncertain_msg)?;
                records.push(StepExecutionRecord {
                    item_id: *item_id,
                    package_id: step.package_id.clone(),
                    outcome: StepExecutionOutcome::Uncertain,
                    observed_after_state: None,
                    detail: Some(uncertain_msg),
                    cross_user_note: None,
                });
                failed_so_far += 1;
                on_progress(BatchProgressUpdate {
                    step_index: pos + 1,
                    total_steps,
                    package_id: step.package_id.clone(),
                    action: step.effective_action,
                    phase: BatchStepPhase::Finished(StepExecutionOutcome::Uncertain),
                    succeeded_so_far,
                    failed_so_far,
                });
                // Remaining unstarted items stay `Pending` / marked Interrupted so recovery knows cleanly.
                if pos + 1 < planned_rows.len() {
                    mark_remaining_items(
                        store,
                        &planned_rows[pos + 1..],
                        &mut records,
                        StepExecutionOutcome::Interrupted,
                        "Halted after prior step ended with uncertain transport outcome",
                    )?;
                }
                halted_status = Some(JournalOperationStatus::Interrupted);
                break;
            }

            // Post-condition verification directly on the device (1 lightweight round-trip).
            let post_state = match verify_single_package_state(
                transport,
                &target.transport_serial,
                &step.package_id,
                target.user_id,
                plan.device_sdk(),
                options.per_command_timeout,
                step_cancel.clone(),
            )
            .await
            {
                Ok(st) => st,
                Err(e) => {
                    let msg = format!(
                        "Mutation sent, but lost connection during post-condition verification: {e}"
                    );
                    store.mark_item_uncertain(*item_id, &msg)?;
                    records.push(StepExecutionRecord {
                        item_id: *item_id,
                        package_id: step.package_id.clone(),
                        outcome: StepExecutionOutcome::Uncertain,
                        observed_after_state: None,
                        detail: Some(msg),
                        cross_user_note: None,
                    });
                    failed_so_far += 1;
                    on_progress(BatchProgressUpdate {
                        step_index: pos + 1,
                        total_steps,
                        package_id: step.package_id.clone(),
                        action: step.effective_action,
                        phase: BatchStepPhase::Finished(StepExecutionOutcome::Uncertain),
                        succeeded_so_far,
                        failed_so_far,
                    });
                    if pos + 1 < planned_rows.len() {
                        mark_remaining_items(
                            store,
                            &planned_rows[pos + 1..],
                            &mut records,
                            StepExecutionOutcome::Interrupted,
                            "Halted after post-condition verification lost connection",
                        )?;
                    }
                    halted_status = Some(JournalOperationStatus::Interrupted);
                    break;
                }
            };

            let cross_note = detect_cross_user_drift(
                transport,
                &target.transport_serial,
                &step.package_id,
                &cross_before,
                plan.device_sdk(),
                options.per_command_timeout,
                step_cancel,
            )
            .await;

            let post_ok = live_matches_target(
                &post_state,
                step.origin,
                step.effective_action,
                step.expected_after_state,
            );
            let excerpt = truncate_excerpt(&combined_stdout, 512);

            if cmd_error.is_none() && post_ok {
                store.mark_item_committed(
                    *item_id,
                    post_state.state_label(),
                    excerpt.as_deref(),
                    cross_note.as_deref(),
                )?;
                info!(
                    op_id = %op_id,
                    pkg = %step.package_id,
                    after = post_state.state_label(),
                    "Package operation committed and verified"
                );
                records.push(StepExecutionRecord {
                    item_id: *item_id,
                    package_id: step.package_id.clone(),
                    outcome: StepExecutionOutcome::Committed,
                    observed_after_state: Some(post_state.state_label().to_string()),
                    detail: None,
                    cross_user_note: cross_note,
                });
                succeeded_so_far += 1;
                on_progress(BatchProgressUpdate {
                    step_index: pos + 1,
                    total_steps,
                    package_id: step.package_id.clone(),
                    action: step.effective_action,
                    phase: BatchStepPhase::Finished(StepExecutionOutcome::Committed),
                    succeeded_so_far,
                    failed_so_far,
                });
            } else {
                let err_msg = cmd_error.unwrap_or_else(|| {
                    format!(
                        "Post-condition mismatch: command returned 0, expected state {} but device still reports {}",
                        install_state_label(step.expected_after_state),
                        post_state.state_label()
                    )
                });
                store.mark_item_failed(
                    *item_id,
                    Some(post_state.state_label()),
                    excerpt.as_deref(),
                    &err_msg,
                )?;
                records.push(StepExecutionRecord {
                    item_id: *item_id,
                    package_id: step.package_id.clone(),
                    outcome: StepExecutionOutcome::Failed,
                    observed_after_state: Some(post_state.state_label().to_string()),
                    detail: Some(err_msg),
                    cross_user_note: cross_note,
                });
                had_failure = true;
                failed_so_far += 1;
                on_progress(BatchProgressUpdate {
                    step_index: pos + 1,
                    total_steps,
                    package_id: step.package_id.clone(),
                    action: step.effective_action,
                    phase: BatchStepPhase::Finished(StepExecutionOutcome::Failed),
                    succeeded_so_far,
                    failed_so_far,
                });

                if options.stop_on_item_failure && pos + 1 < planned_rows.len() {
                    mark_remaining_items(
                        store,
                        &planned_rows[pos + 1..],
                        &mut records,
                        StepExecutionOutcome::Skipped,
                        "Stopped batch after prior step failed (stop_on_item_failure=true)",
                    )?;
                    break;
                }
            }
        }

        let final_status = halted_status.unwrap_or(if had_failure {
            JournalOperationStatus::PartialFailure
        } else {
            JournalOperationStatus::Completed
        });
        store.update_operation_status(&op_id, final_status, true)?;

        Ok(BatchExecutionReport {
            op_id,
            status: final_status,
            records,
        })
    }
}

type PlannedJournalRow<'a> = (i64, &'a ValidatedStep, Vec<String>);

struct StepCommandRun {
    combined_stdout: String,
    cmd_error: Option<String>,
    uncertain_transport_err: Option<String>,
}

async fn verify_pre_execution_dynamic_protections<T: AdbTransport + ?Sized>(
    transport: &T,
    plan: &ValidatedExecutionPlan,
    cancel: CancellationToken,
) -> CoreResult<()> {
    if !plan
        .steps()
        .iter()
        .any(|s| s.effective_action.is_destructive())
    {
        return Ok(());
    }
    let target = plan.target();
    let tv_env = plan.is_tv_environment();
    let live_dyn = probe_dynamic_protections_for_device(
        transport,
        &target.transport_serial,
        target.user_id,
        plan.device_sdk(),
        tv_env,
        cancel,
    )
    .await?;
    if !live_dyn.health.all_mandatory_verified() || (tv_env && !live_dyn.health.tv_probes_requested)
    {
        return Err(CoreError::PreExecutionSafetyDegraded {
            reason: format!(
                "mandatory protection probes could not be verified: {}",
                live_dyn.health.unverified_domains().join(", ")
            ),
        });
    }
    let mut rem_launchers = live_dyn.all_launchers.clone();
    let mut rem_imes = live_dyn.enabled_imes.clone();
    let mut rem_webviews = live_dyn.valid_webviews.clone();
    for step in plan
        .steps()
        .iter()
        .filter(|s| s.effective_action.is_destructive())
    {
        let pkg = &step.package_id;
        let removes_last_launcher = rem_launchers.contains(pkg) && rem_launchers.len() <= 1;
        let removes_last_ime = rem_imes.contains(pkg) && rem_imes.len() <= 1;
        let removes_last_webview = rem_webviews.contains(pkg) && rem_webviews.len() <= 1;
        let is_tv_protected = tv_env
            && (live_dyn.bluetooth_remote_services.contains(pkg)
                || live_dyn.tv_input_services.contains(pkg)
                || live_dyn.setup_wizard_packages.contains(pkg));
        if live_dyn.is_mdm_owner(pkg)
            || live_dyn.active_launcher.as_ref() == Some(pkg)
            || live_dyn.active_ime.as_ref() == Some(pkg)
            || live_dyn.active_webview.as_ref() == Some(pkg)
            || live_dyn.active_settings.as_ref() == Some(pkg)
            || is_tv_protected
            || removes_last_launcher
            || removes_last_ime
            || removes_last_webview
        {
            return Err(CoreError::PreExecutionSafetyDegraded {
                reason: format!(
                    "package '{pkg}' became dynamically protected or last-remaining (Launcher/IME/WebView/Settings/MDM/TV Core) after Dry Run"
                ),
            });
        }
        rem_launchers.remove(pkg);
        rem_imes.remove(pkg);
        rem_webviews.remove(pkg);
    }
    Ok(())
}

fn seed_journal_operation<'a>(
    store: &mut AppDockStore,
    plan: &'a ValidatedExecutionPlan,
    options: &ExecutionOptions,
) -> CoreResult<(String, Vec<PlannedJournalRow<'a>>)> {
    let target = plan.target();
    let op_id = plan.plan_id().to_string();
    store.create_operation(&JournalOperationRecord {
        op_id: op_id.clone(),
        physical_serial: target.physical_serial.clone(),
        transport_serial: target.transport_serial.clone(),
        user_id: target.user_id,
        device_model: plan.device_model().to_string(),
        snapshot_id: options.snapshot_id.clone(),
        status: JournalOperationStatus::Running,
        created_at: Timestamp::now().to_string(),
        finished_at: None,
    })?;

    let mut planned_rows: Vec<(i64, &'a ValidatedStep, Vec<String>)> =
        Vec::with_capacity(plan.steps().len());
    for (idx, step) in plan.steps().iter().enumerate() {
        let cmds = build_action_commands(
            step.effective_action,
            &step.package_id,
            target.user_id,
            plan.device_sdk(),
        );
        let item_id = store.append_operation_item(&NewJournalItem {
            op_id: &op_id,
            seq_no: i64::try_from(idx + 1).unwrap_or(i64::MAX),
            package_id: step.package_id.as_str(),
            action: step.effective_action.as_label(),
            before_state: install_state_label(step.expected_before_state),
            wanted_state: install_state_label(step.expected_after_state),
            adb_commands: &cmds,
        })?;
        planned_rows.push((item_id, step, cmds));
    }
    Ok((op_id, planned_rows))
}

async fn run_step_adb_commands<T: AdbTransport + ?Sized>(
    transport: &T,
    transport_serial: &str,
    cmds: &[String],
    per_command_timeout: Duration,
    step_cancel: CancellationToken,
) -> StepCommandRun {
    let mut combined_stdout = String::new();
    let mut cmd_error: Option<String> = None;
    let mut uncertain_transport_err: Option<String> = None;

    for (cmd_idx, cmd) in cmds.iter().enumerate() {
        match transport
            .shell(
                transport_serial,
                cmd,
                Some(per_command_timeout),
                step_cancel.clone(),
            )
            .await
        {
            Ok(out) => {
                if !combined_stdout.is_empty() {
                    combined_stdout.push('\n');
                }
                combined_stdout.push_str(out.stdout.trim());
                // Primary state-changing command is always cmds[0].
                if cmd_idx == 0
                    && let Some(err) =
                        classify_oem_command_error(&out.stdout, &out.stderr, out.exit_code)
                {
                    cmd_error = Some(err);
                    break;
                }
            }
            Err(adb_err) => {
                if is_uncertain_transport_error(&adb_err) {
                    // CRITICAL INVARIANT: Command may have executed on the device!
                    // NEVER retry! Mark Uncertain and halt the batch for live reconciliation.
                    uncertain_transport_err = Some(format!(
                        "ADB transport interrupted/timed out during '{cmd}' (outcome unknown, NOT retried): {adb_err}"
                    ));
                } else {
                    cmd_error = Some(format!("ADB command rejected for '{cmd}': {adb_err}"));
                }
                break;
            }
        }
    }

    StepCommandRun {
        combined_stdout,
        cmd_error,
        uncertain_transport_err,
    }
}

fn is_uncertain_transport_error(err: &AdbError) -> bool {
    matches!(
        err,
        AdbError::Io { .. }
            | AdbError::Timeout { .. }
            | AdbError::ServerUnreachable { .. }
            | AdbError::Cancelled { .. }
            | AdbError::Protocol { .. }
    )
}

fn mark_remaining_items(
    store: &mut AppDockStore,
    remaining: &[(i64, &ValidatedStep, Vec<String>)],
    records: &mut Vec<StepExecutionRecord>,
    outcome: StepExecutionOutcome,
    reason: &str,
) -> CoreResult<()> {
    for (item_id, step, _) in remaining {
        match outcome {
            StepExecutionOutcome::Interrupted => store.mark_item_interrupted(*item_id, reason)?,
            _ => store.mark_item_skipped(*item_id, reason)?,
        }
        records.push(StepExecutionRecord {
            item_id: *item_id,
            package_id: step.package_id.clone(),
            outcome,
            observed_after_state: None,
            detail: Some(reason.to_string()),
            cross_user_note: None,
        });
    }
    Ok(())
}

async fn capture_other_users_state<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    pkg: &PackageId,
    other_users: &[u32],
    sdk_int: u32,
    timeout: Duration,
    cancel: CancellationToken,
) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    for &uid in other_users {
        if let Ok(st) = verify_single_package_state(
            transport,
            serial,
            pkg,
            uid,
            sdk_int,
            timeout,
            cancel.clone(),
        )
        .await
        {
            out.push((uid, st.state_label().to_string()));
        }
    }
    out
}

async fn detect_cross_user_drift<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    pkg: &PackageId,
    before: &[(u32, String)],
    sdk_int: u32,
    timeout: Duration,
    cancel: CancellationToken,
) -> Option<String> {
    if before.is_empty() {
        return None;
    }
    let mut drifted = Vec::new();
    for (uid, before_lbl) in before {
        if let Ok(after) = verify_single_package_state(
            transport,
            serial,
            pkg,
            *uid,
            sdk_int,
            timeout,
            cancel.clone(),
        )
        .await
        {
            let after_lbl = after.state_label();
            if after_lbl != before_lbl {
                drifted.push(format!("user {uid}: {before_lbl} -> {after_lbl}"));
            }
        }
    }
    if drifted.is_empty() {
        None
    } else {
        Some(format!(
            "OEM cross-user drift detected: {}",
            drifted.join(", ")
        ))
    }
}

fn truncate_excerpt(s: &str, max_chars: usize) -> Option<String> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.chars().take(max_chars).collect())
}
