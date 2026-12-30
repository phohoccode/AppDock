//! Safety-gated command builder & WAL-journaled executor for runtime permissions,
//! allowlisted AppOps, App Standby Buckets, Clear Cache (SDK 33+), Clear Data, and Open App Info.

use crate::commands::{classify_oem_command_error, verify_device_physical_serial};
use crate::error::{CoreError, CoreResult};
use crate::executor::DeviceLockRegistry;
use appdock_adb::AdbTransport;
use appdock_android::{PackageId, inspect_package_details};
use appdock_safety::{
    ControlAcknowledgments, ControlAction, ControlPlanPreview, TweakPlanPreview,
    ValidatedControlPlan, ValidatedTweakPlan, build_tweak_commands,
};
use appdock_store::{AppDockStore, JournalOperationRecord, JournalOperationStatus, NewJournalItem};
use jiff::Timestamp;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// Recommended ADB shell timeout for each [`ControlAction`].
///
/// `pm clear` (and `--cache-only`) synchronously traverses and unlinks app data/cache
/// directories inside Android's `installd`, which routinely exceeds 20 seconds on large
/// apps (e.g. TikTok, Facebook, games with multi-GB caches).
pub const fn recommended_control_timeout(action: &ControlAction) -> Duration {
    match action {
        ControlAction::ClearData | ControlAction::ClearCache => Duration::from_secs(120),
        _ => Duration::from_secs(20),
    }
}

/// Builds exact, shell-safe ADB commands for a sealed [`ValidatedControlPlan`].
pub fn build_control_commands(plan: &ValidatedControlPlan) -> Vec<String> {
    let pkg = plan.package_id().as_str();
    let uid = plan.target().user_id;
    let user_flag = if plan.device_sdk() == 0 || plan.device_sdk() >= 21 {
        format!(" --user {uid}")
    } else {
        String::new()
    };

    match plan.action() {
        ControlAction::GrantRuntimePermission { permission } => {
            vec![format!("pm grant{user_flag} {pkg} {permission}")]
        }
        ControlAction::RevokeRuntimePermission { permission } => {
            vec![format!("pm revoke{user_flag} {pkg} {permission}")]
        }
        ControlAction::SetAppOp { op, mode } => {
            vec![format!(
                "appops set{user_flag} {pkg} {} {}",
                op.as_cli_name(),
                mode.as_cli_name()
            )]
        }
        ControlAction::SetStandbyBucket { bucket } => {
            vec![format!(
                "am set-standby-bucket{user_flag} {pkg} {}",
                bucket.as_cli_name()
            )]
        }
        ControlAction::ClearCache => {
            // STRICTLY cache-only! Never emits plain `pm clear`!
            vec![format!("pm clear{user_flag} --cache-only {pkg}")]
        }
        ControlAction::ClearData => {
            vec![format!("pm clear{user_flag} {pkg}")]
        }
        ControlAction::AllowRestrictedSettings => {
            vec![format!(
                "appops set{user_flag} {pkg} ACCESS_RESTRICTED_SETTINGS allow"
            )]
        }
    }
}

pub fn build_control_preview(plan: &ValidatedControlPlan) -> ControlPlanPreview {
    ControlPlanPreview {
        plan_id: plan.plan_id().to_string(),
        package_id: plan.package_id().as_str().to_string(),
        user_id: plan.target().user_id,
        device_model: plan.device_model().to_string(),
        action_label: plan.action().as_journal_label(),
        previous_state: plan.previous_state().map(ToString::to_string),
        irreversible: plan.action().is_irreversible(),
        requires_data_loss_ack: plan.requires_data_loss_ack(),
        requires_expert_ack: plan.requires_expert_ack(),
        warning_en: plan.warning_en().map(ToString::to_string),
        warning_vi: plan.warning_vi().map(ToString::to_string),
        adb_commands: build_control_commands(plan),
    }
}

/// Opens Android's native App Info settings screen for a validated `package_id` on device.
pub async fn open_app_info_settings<T: AdbTransport + ?Sized>(
    transport: &T,
    transport_serial: &str,
    package_id: &PackageId,
    user_id: u32,
    sdk_int: u32,
    cancel: CancellationToken,
) -> CoreResult<()> {
    let pkg = package_id.as_str();
    let user_flag = if sdk_int == 0 || sdk_int >= 21 {
        format!(" --user {user_id}")
    } else {
        String::new()
    };
    let cmd = format!(
        "am start{user_flag} -a android.settings.APPLICATION_DETAILS_SETTINGS -d package:{pkg}"
    );
    let out = transport
        .shell(
            transport_serial,
            &cmd,
            Some(Duration::from_secs(10)),
            cancel,
        )
        .await?;
    if let Some(err) = classify_oem_command_error(&out.stdout, &out.stderr, out.exit_code) {
        return Err(CoreError::InvalidState(err));
    }
    Ok(())
}

/// Executes a sealed [`ValidatedControlPlan`] with:
/// - Freshness, ack, replay, and physical serial checks
/// - Write-ahead SQLite WAL journal
/// - Single execution attempt (NO blind retry on disconnect/timeout)
/// - Live post-condition re-inspection
pub async fn execute_control_plan<T: AdbTransport + ?Sized>(
    transport: &T,
    store: &mut AppDockStore,
    locks: &DeviceLockRegistry,
    plan: &ValidatedControlPlan,
    ack: &ControlAcknowledgments,
    current_session_generation: u64,
    timeout: Duration,
) -> CoreResult<String> {
    let target = plan.target();
    plan.check_freshness(Timestamp::now())?;
    plan.check_acknowledgments(ack)?;

    if target.session_generation != current_session_generation {
        return Err(CoreError::SessionGenerationMismatch {
            expected: target.session_generation,
            actual: current_session_generation,
        });
    }
    if store.operation_exists(plan.plan_id())? {
        return Err(CoreError::DuplicateOperation {
            op_id: plan.plan_id().to_string(),
        });
    }

    let sem = locks.global_semaphore();
    let _global = sem
        .acquire()
        .await
        .map_err(|_| CoreError::InvalidState("Device lock closed".into()))?;
    let dev_mutex = locks.device_mutex(&target.physical_serial);
    let _dev_guard = dev_mutex.lock().await;

    let live_serial = verify_device_physical_serial(
        transport,
        &target.transport_serial,
        timeout.min(Duration::from_secs(15)),
        CancellationToken::new(),
    )
    .await?;
    if live_serial != target.physical_serial {
        return Err(CoreError::DeviceIdentityMismatch {
            transport: target.transport_serial.clone(),
            expected: target.physical_serial.clone(),
            actual: live_serial,
        });
    }

    let now_str = Timestamp::now().to_string();
    let op_id = plan.plan_id().to_string();
    let op_rec = JournalOperationRecord {
        op_id: op_id.clone(),
        physical_serial: target.physical_serial.clone(),
        transport_serial: target.transport_serial.clone(),
        user_id: target.user_id,
        device_model: plan.device_model().to_string(),
        snapshot_id: None,
        status: JournalOperationStatus::Running,
        created_at: now_str,
        finished_at: None,
    };
    store.create_operation(&op_rec)?;

    let action_label = plan.action().as_journal_label();
    let cmds = build_control_commands(plan);
    let item_id = store.append_operation_item(&NewJournalItem {
        op_id: &op_id,
        seq_no: 0,
        package_id: plan.package_id().as_str(),
        action: &action_label,
        before_state: plan.previous_state().unwrap_or("Unknown"),
        wanted_state: "ControlApplied",
        adb_commands: &cmds,
    })?;
    store.mark_item_executing(item_id)?;

    let cmd = &cmds[0];
    let out = match transport
        .shell(
            &target.transport_serial,
            cmd,
            Some(timeout),
            CancellationToken::new(),
        )
        .await
    {
        Ok(o) => o,
        Err(e) => {
            let msg = format!("Transport error during '{cmd}' (NOT retried): {e}");
            store.mark_item_uncertain(item_id, &msg)?;
            store.update_operation_status(&op_id, JournalOperationStatus::Interrupted, true)?;
            return Err(CoreError::InvalidState(msg));
        }
    };

    if let Some(err) = classify_oem_command_error(&out.stdout, &out.stderr, out.exit_code) {
        store.mark_item_failed(item_id, None, Some(out.stdout.trim()), &err)?;
        store.update_operation_status(&op_id, JournalOperationStatus::PartialFailure, true)?;
        return Err(CoreError::InvalidState(err));
    }

    // Best-effort post-condition re-read for verifiable control changes.
    let mut after_summary = "applied".to_string();
    if let Ok(det) = inspect_package_details(
        transport,
        &target.transport_serial,
        plan.package_id(),
        target.user_id,
        plan.device_sdk(),
        CancellationToken::new(),
    )
    .await
    {
        match plan.action() {
            ControlAction::GrantRuntimePermission { permission } => {
                if let Some(rt) = det
                    .runtime_permissions
                    .iter()
                    .find(|r| r.name == *permission)
                {
                    after_summary = if rt.granted { "granted" } else { "denied" }.into();
                }
            }
            ControlAction::RevokeRuntimePermission { permission } => {
                if let Some(rt) = det
                    .runtime_permissions
                    .iter()
                    .find(|r| r.name == *permission)
                {
                    after_summary = if rt.granted { "granted" } else { "denied" }.into();
                }
            }
            ControlAction::SetAppOp { op, mode } => {
                if let Some(entry) = det.app_ops.iter().find(|o| o.op == op.as_cli_name()) {
                    after_summary.clone_from(&entry.effective_mode);
                    if !entry
                        .effective_mode
                        .eq_ignore_ascii_case(mode.as_cli_name())
                    {
                        let msg = format!(
                            "APPOPS_IGNORED: Device kept {} at '{}' instead of '{}'.",
                            op.as_cli_name(),
                            entry.effective_mode,
                            mode.as_cli_name()
                        );
                        store.mark_item_failed(
                            item_id,
                            Some(&after_summary),
                            Some(out.stdout.trim()),
                            &msg,
                        )?;
                        store.update_operation_status(
                            &op_id,
                            JournalOperationStatus::PartialFailure,
                            true,
                        )?;
                        return Err(CoreError::InvalidState(msg));
                    }
                }
            }
            ControlAction::SetStandbyBucket { bucket } => {
                if let Some(live_bucket) = det.standby_bucket {
                    after_summary = live_bucket.as_cli_name().into();
                    if live_bucket != *bucket {
                        let msg = if live_bucket == appdock_android::StandbyBucket::Exempted {
                            "STANDBY_EXEMPTED: App is system-exempted (Exempted / bucket 5); Android refused to move it to Restricted.".to_string()
                        } else {
                            format!(
                                "STANDBY_IGNORED: Device kept Standby Bucket at '{}' instead of '{}'.",
                                live_bucket.as_cli_name(),
                                bucket.as_cli_name()
                            )
                        };
                        store.mark_item_failed(
                            item_id,
                            Some(&after_summary),
                            Some(out.stdout.trim()),
                            &msg,
                        )?;
                        store.update_operation_status(
                            &op_id,
                            JournalOperationStatus::PartialFailure,
                            true,
                        )?;
                        return Err(CoreError::InvalidState(msg));
                    }
                }
            }
            ControlAction::ClearCache | ControlAction::ClearData => {
                after_summary = "cleared".into();
            }
            ControlAction::AllowRestrictedSettings => {
                if let Some(entry) = det
                    .app_ops
                    .iter()
                    .find(|o| o.op == "ACCESS_RESTRICTED_SETTINGS")
                {
                    after_summary.clone_from(&entry.effective_mode);
                    if !entry.effective_mode.eq_ignore_ascii_case("allow") {
                        let msg = format!(
                            "APPOPS_IGNORED: Device kept ACCESS_RESTRICTED_SETTINGS at '{}' instead of 'allow'.",
                            entry.effective_mode
                        );
                        store.mark_item_failed(
                            item_id,
                            Some(&after_summary),
                            Some(out.stdout.trim()),
                            &msg,
                        )?;
                        store.update_operation_status(
                            &op_id,
                            JournalOperationStatus::PartialFailure,
                            true,
                        )?;
                        return Err(CoreError::InvalidState(msg));
                    }
                } else {
                    after_summary = "allow".into();
                }
            }
        }
    }

    store.mark_item_committed(item_id, &after_summary, Some(out.stdout.trim()), None)?;
    store.update_operation_status(&op_id, JournalOperationStatus::Completed, true)?;
    Ok(after_summary)
}

/// Builds a serializable preview for a sealed [`ValidatedTweakPlan`].
pub fn build_tweak_preview(plan: &ValidatedTweakPlan, device_model: &str) -> TweakPlanPreview {
    TweakPlanPreview {
        plan_id: plan.plan_id().to_string(),
        device_model: device_model.to_string(),
        action_label: plan.action().as_journal_label(),
        previous_state: plan.previous_state().map(ToString::to_string),
        warning_en: plan.warning_en().map(ToString::to_string),
        warning_vi: plan.warning_vi().map(ToString::to_string),
        adb_commands: build_tweak_commands(plan.action()),
    }
}

/// Executes a sealed [`ValidatedTweakPlan`] with serial verification, WAL journaling,
/// freshness/replay guards, and zero blind retries.
pub async fn execute_tweak_plan<T: AdbTransport + ?Sized>(
    transport: &T,
    store: &mut AppDockStore,
    locks: &DeviceLockRegistry,
    plan: &ValidatedTweakPlan,
    device_model: &str,
    current_session_generation: u64,
    timeout: Duration,
) -> CoreResult<()> {
    let target = plan.target();
    if plan.is_stale(Timestamp::now()) {
        return Err(CoreError::InvalidState(
            "Tweak plan expired. Please preview and confirm again.".into(),
        ));
    }
    if target.session_generation != current_session_generation {
        return Err(CoreError::SessionGenerationMismatch {
            expected: target.session_generation,
            actual: current_session_generation,
        });
    }
    if store.operation_exists(plan.plan_id())? {
        return Err(CoreError::DuplicateOperation {
            op_id: plan.plan_id().to_string(),
        });
    }

    let sem = locks.global_semaphore();
    let _global = sem
        .acquire()
        .await
        .map_err(|_| CoreError::InvalidState("Device lock closed".into()))?;
    let dev_mutex = locks.device_mutex(&target.physical_serial);
    let _dev_guard = dev_mutex.lock().await;

    let live_serial = verify_device_physical_serial(
        transport,
        &target.transport_serial,
        timeout.min(Duration::from_secs(15)),
        CancellationToken::new(),
    )
    .await?;
    if live_serial != target.physical_serial {
        return Err(CoreError::DeviceIdentityMismatch {
            transport: target.transport_serial.clone(),
            expected: target.physical_serial.clone(),
            actual: live_serial,
        });
    }

    let op_id = plan.plan_id().to_string();
    let op_rec = JournalOperationRecord {
        op_id: op_id.clone(),
        physical_serial: target.physical_serial.clone(),
        transport_serial: target.transport_serial.clone(),
        user_id: target.user_id,
        device_model: device_model.to_string(),
        snapshot_id: None,
        status: JournalOperationStatus::Running,
        created_at: Timestamp::now().to_string(),
        finished_at: None,
    };
    store.create_operation(&op_rec)?;

    let action_label = plan.action().as_journal_label();
    let cmds = build_tweak_commands(plan.action());
    let item_id = store.append_operation_item(&NewJournalItem {
        op_id: &op_id,
        seq_no: 0,
        package_id: "device.system",
        action: &action_label,
        before_state: plan.previous_state().unwrap_or("Unknown"),
        wanted_state: "TweakApplied",
        adb_commands: &cmds,
    })?;
    store.mark_item_executing(item_id)?;

    let is_reboot = matches!(
        plan.action(),
        appdock_safety::SystemTweakAction::SafeReboot { .. }
    );
    for cmd in &cmds {
        match transport
            .shell(
                &target.transport_serial,
                cmd,
                Some(timeout),
                CancellationToken::new(),
            )
            .await
        {
            Ok(out) => {
                if !is_reboot
                    && let Some(err) =
                        classify_oem_command_error(&out.stdout, &out.stderr, out.exit_code)
                {
                    store.mark_item_failed(item_id, None, Some(out.stdout.trim()), &err)?;
                    store.update_operation_status(
                        &op_id,
                        JournalOperationStatus::PartialFailure,
                        true,
                    )?;
                    return Err(CoreError::InvalidState(err));
                }
            }
            Err(e) => {
                if is_reboot {
                    // Expected: device disconnects immediately when rebooting.
                    break;
                }
                let msg = format!("Transport error during '{cmd}' (NOT retried): {e}");
                store.mark_item_uncertain(item_id, &msg)?;
                store.update_operation_status(&op_id, JournalOperationStatus::Interrupted, true)?;
                return Err(CoreError::InvalidState(msg));
            }
        }
    }

    store.mark_item_committed(item_id, "applied", None, None)?;
    store.update_operation_status(&op_id, JournalOperationStatus::Completed, true)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::recommended_control_timeout;
    use appdock_android::StandbyBucket;
    use appdock_safety::{AppOpMode, ControlAction, ManagedAppOp};
    use std::time::Duration;

    #[test]
    fn clear_data_and_cache_use_extended_timeout() {
        assert_eq!(
            recommended_control_timeout(&ControlAction::ClearData),
            Duration::from_secs(120)
        );
        assert_eq!(
            recommended_control_timeout(&ControlAction::ClearCache),
            Duration::from_secs(120)
        );
        assert_eq!(
            recommended_control_timeout(&ControlAction::SetStandbyBucket {
                bucket: StandbyBucket::Restricted,
            }),
            Duration::from_secs(20)
        );
        assert_eq!(
            recommended_control_timeout(&ControlAction::SetAppOp {
                op: ManagedAppOp::RunAnyInBackground,
                mode: AppOpMode::Ignore,
            }),
            Duration::from_secs(20)
        );
    }
}
