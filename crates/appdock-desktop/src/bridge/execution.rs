//! Sealed Dry-Run planning, BatchExecutor orchestration, runtime Control plans, and background restriction.

use super::DesktopActor;
use crate::dto::{
    BatchFinishedDto, BatchProgressDto, BatchRestrictErrorDto, BatchRestrictInput,
    BatchRestrictReportDto, ControlPlanRequestInput, DryRunReportDto, DryRunRequestInput,
    ExecuteControlPlanInput, ExecutePlanInput, NoticeDto, PackageDeltaDto, TameBatchReportDto,
    TamePackagesInput, TamePreviewDto, UntameBatchReportDto, UntamePackagesInput, action_str,
    origin_str, parse_package_action, parse_safety_mode, state_str,
};
use appdock_android::{PackageId, ScannedPackage, StandbyBucket, inspect_package_details};
use appdock_classify::ClassificationSource;
use appdock_core::{
    BatchExecutor, CatalogDependencyHint, DryRunPlanner, ExecutionOptions, SinglePackageLiveState,
    SnapshotEngine, StepExecutionOutcome, apply_tame_for_package, build_control_preview,
    enrich_plan_requests_with_dependencies, execute_control_plan, recommended_control_timeout,
    untame_package, verify_single_package_state,
};
use appdock_safety::{
    AppOpMode, ControlAcknowledgments, ControlAction, ControlPlanPreview, ManagedAppOp,
    OperationTarget, PlanItemRequest, PlanRequest, TameLevel, build_tame_action_sequence,
    inspect_tame_capabilities, probe_dynamic_protections, probe_dynamic_protections_for_device,
    validate_control_plan,
};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio_util::sync::CancellationToken;
use tracing::warn;

impl DesktopActor {
    pub(super) async fn cmd_batch_restrict_background(
        &mut self,
        input: BatchRestrictInput,
    ) -> Result<BatchRestrictReportDto, String> {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return Err("Connect a device and profile first.".into());
        };
        if input.package_ids.is_empty() {
            return Err("Select at least one app first.".into());
        }
        let mode = parse_safety_mode(&input.mode)?;
        let dynamic = match probe_dynamic_protections(
            self.transport.as_ref(),
            &dev.transport_serial,
            uid,
            dev.sdk_int,
            self.view_cancel.clone(),
        )
        .await
        {
            Ok(d) if d.health.all_mandatory_verified() => {
                self.last_dynamic = Some(d.clone());
                d
            }
            Ok(d) => {
                if let Some(cached) = self
                    .last_dynamic
                    .as_ref()
                    .filter(|c| c.user_id == uid && c.health.all_mandatory_verified())
                {
                    warn!(
                        unverified = ?d.health.unverified_domains(),
                        "Fresh dynamic probe was partial during batch_restrict_background; reusing verified snapshot for active user"
                    );
                    cached.clone()
                } else {
                    d
                }
            }
            Err(e) => {
                if let Some(cached) = self
                    .last_dynamic
                    .as_ref()
                    .filter(|c| c.user_id == uid && c.health.all_mandatory_verified())
                {
                    warn!(
                        error = %e,
                        "Fresh dynamic probe errored during batch_restrict_background; reusing verified snapshot for active user"
                    );
                    cached.clone()
                } else {
                    return Err(format!("Dynamic safety check failed: {e}"));
                }
            }
        };

        let cur_sess = self.session_gen.load(Ordering::SeqCst);
        let mut succeeded = Vec::new();
        let mut standby_only_count = 0usize;
        let mut blocked = Vec::new();
        let mut failed = Vec::new();
        let pkg_index: HashMap<&PackageId, &ScannedPackage> = self
            .last_packages
            .iter()
            .map(|p| (&p.package_id, p))
            .collect();

        for raw_pid in input.package_ids.into_iter().take(60) {
            let Ok(pid) = PackageId::parse(&raw_pid) else {
                blocked.push(BatchRestrictErrorDto {
                    package_id: raw_pid,
                    reason: "Invalid package ID".into(),
                });
                continue;
            };
            let Some(live_pkg) = pkg_index.get(&pid).copied().cloned() else {
                blocked.push(BatchRestrictErrorDto {
                    package_id: raw_pid,
                    reason: "Not found on active profile".into(),
                });
                continue;
            };
            let target = OperationTarget {
                physical_serial: dev.physical_serial.clone(),
                transport_serial: dev.transport_serial.clone(),
                session_generation: cur_sess,
                user_id: uid,
            };
            // Step 1: RUN_ANY_IN_BACKGROUND = ignore (strictly safety-gated!)
            let op_plan = match validate_control_plan(
                &target,
                mode,
                &dev,
                &live_pkg,
                None,
                &dynamic,
                ControlAction::SetAppOp {
                    op: ManagedAppOp::RunAnyInBackground,
                    mode: AppOpMode::Ignore,
                },
                jiff::Timestamp::now(),
            ) {
                Ok(p) => p,
                Err(e) => {
                    warn!(pkg = %raw_pid, reason = %e, "batch_restrict_background blocked by safety engine");
                    blocked.push(BatchRestrictErrorDto {
                        package_id: raw_pid,
                        reason: e.to_string(),
                    });
                    continue;
                }
            };
            let ack = ControlAcknowledgments {
                data_loss_acknowledged: false,
                expert_acknowledged: true,
            };
            let appops_res = execute_control_plan(
                self.transport.as_ref(),
                &mut self.store,
                &self.locks,
                &op_plan,
                &ack,
                cur_sess,
                Duration::from_secs(12),
            )
            .await;

            // Step 2: Standby Bucket = Restricted (Android 9+, strictly safety-gated).
            // Runs even when OEM blocks `appops set` (e.g. ColorOS MANAGE_APP_OPS_MODES),
            // so background execution is still throttled via Standby Bucket when permitted.
            let standby_res = if dev.sdk_int == 0 || dev.sdk_int >= 28 {
                match validate_control_plan(
                    &target,
                    mode,
                    &dev,
                    &live_pkg,
                    None,
                    &dynamic,
                    ControlAction::SetStandbyBucket {
                        bucket: StandbyBucket::Restricted,
                    },
                    jiff::Timestamp::now(),
                ) {
                    Ok(sb_plan) => Some(
                        execute_control_plan(
                            self.transport.as_ref(),
                            &mut self.store,
                            &self.locks,
                            &sb_plan,
                            &ack,
                            cur_sess,
                            Duration::from_secs(12),
                        )
                        .await,
                    ),
                    Err(e) => {
                        warn!(pkg = %raw_pid, reason = %e, "standby bucket restriction skipped by safety engine");
                        None
                    }
                }
            } else {
                None
            };

            match (appops_res, standby_res) {
                (Ok(_), _) => {
                    succeeded.push(raw_pid);
                }
                (Err(op_err), Some(Ok(_))) => {
                    warn!(
                        pkg = %raw_pid,
                        appops_error = %op_err,
                        "appops blocked by OEM; verified Standby Bucket Restricted fallback succeeded"
                    );
                    standby_only_count += 1;
                    succeeded.push(raw_pid);
                }
                (Err(op_err), Some(Err(sb_err))) => {
                    let op_s = op_err.to_string();
                    let sb_s = sb_err.to_string();
                    warn!(
                        pkg = %raw_pid,
                        appops_error = %op_s,
                        standby_error = %sb_s,
                        "batch_restrict_background failed both AppOps and Standby Bucket"
                    );
                    let combined_reason = if op_s.contains("MANAGE_APP_OPS_MODES")
                        && sb_s.contains("STANDBY_EXEMPTED")
                    {
                        "MANAGE_APP_OPS_MODES|STANDBY_EXEMPTED".to_string()
                    } else if op_s.contains("MANAGE_APP_OPS_MODES") {
                        format!("MANAGE_APP_OPS_MODES|{sb_s}")
                    } else {
                        sb_s
                    };
                    failed.push(BatchRestrictErrorDto {
                        package_id: raw_pid,
                        reason: combined_reason,
                    });
                }
                (Err(op_err), None) => {
                    warn!(pkg = %raw_pid, error = %op_err, "batch_restrict_background execution failed");
                    failed.push(BatchRestrictErrorDto {
                        package_id: raw_pid,
                        reason: op_err.to_string(),
                    });
                }
            }
        }

        let display_name_for = |pid: &str| -> String {
            self.cached_labels
                .get(pid)
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map_or_else(|| crate::dto::humanize_package_id(pid), ToString::to_string)
        };

        let ok_n = succeeded.len();
        let blk_n = blocked.len();
        let err_n = failed.len();

        let format_fail_en = |f: &BatchRestrictErrorDto| -> String {
            let name = display_name_for(&f.package_id);
            if f.reason == "MANAGE_APP_OPS_MODES|STANDBY_EXEMPTED" {
                format!(
                    "{name}: Your phone blocked background limits (enable \"Disable permission monitoring\" in Developer Options), and Android gives this app system priority."
                )
            } else if f.reason.starts_with("MANAGE_APP_OPS_MODES") {
                format!(
                    "{name}: Your phone blocked background limits. Open Developer Options and enable \"Disable permission monitoring\"."
                )
            } else if f.reason.contains("STANDBY_EXEMPTED") {
                format!(
                    "{name}: Android gives this app system priority and won't limit its background activity."
                )
            } else {
                let (cause_en, _) = crate::dto::humanize_error_cause_bilingual(&f.reason)
                    .unwrap_or_else(|| {
                        (
                            "Your phone did not allow this change.".to_string(),
                            "Điện thoại không cho phép thay đổi này.".to_string(),
                        )
                    });
                format!("{name}: {cause_en}")
            }
        };

        let format_fail_vi = |f: &BatchRestrictErrorDto| -> String {
            let name = display_name_for(&f.package_id);
            if f.reason == "MANAGE_APP_OPS_MODES|STANDBY_EXEMPTED" {
                format!(
                    "{name}: Điện thoại đang chặn quyền hạn chế chạy nền (hãy bật \"Tắt giám sát quyền\" trong Tùy chọn nhà phát triển), đồng thời ứng dụng này được Android ưu tiên miễn trừ."
                )
            } else if f.reason.starts_with("MANAGE_APP_OPS_MODES") {
                format!(
                    "{name}: Điện thoại đang chặn quyền hạn chế chạy nền. Hãy mở Tùy chọn nhà phát triển → bật \"Tắt giám sát quyền\" rồi thử lại."
                )
            } else if f.reason.contains("STANDBY_EXEMPTED") {
                format!(
                    "{name}: Ứng dụng này được Android ưu tiên hệ thống nên không thể hạn chế chạy nền."
                )
            } else {
                let (_, cause_vi) = crate::dto::humanize_error_cause_bilingual(&f.reason)
                    .unwrap_or_else(|| {
                        (
                            "Your phone did not allow this change.".to_string(),
                            "Điện thoại không cho phép thay đổi này.".to_string(),
                        )
                    });
                format!("{name}: {cause_vi}")
            }
        };

        let notice = if ok_n == 0 && err_n > 0 {
            let en_detail = failed.first().map(format_fail_en).unwrap_or_default();
            let vi_detail = failed.first().map(format_fail_vi).unwrap_or_default();
            if err_n == 1 {
                NoticeDto::error(
                    format!("Could not restrict {en_detail}"),
                    format!("Không thể chặn chạy ngầm {vi_detail}"),
                )
            } else {
                NoticeDto::error(
                    format!("Could not restrict {err_n} app(s). First issue: {en_detail}"),
                    format!(
                        "Không thể chặn chạy ngầm {err_n} ứng dụng. Lý do đầu tiên: {vi_detail}"
                    ),
                )
            }
        } else if ok_n == 0 && blk_n > 0 {
            let first = blocked.first();
            let (en_detail, vi_detail) = first.map_or_else(
                || (String::new(), String::new()),
                |b| {
                    let name = display_name_for(&b.package_id);
                    let (cause_en, cause_vi) = crate::dto::humanize_error_cause_bilingual(
                        &b.reason,
                    )
                    .unwrap_or_else(|| {
                        (
                            "Protected essential system app.".to_string(),
                            "Ứng dụng hệ thống cốt lõi được bảo vệ.".to_string(),
                        )
                    });
                    (format!("{name}: {cause_en}"), format!("{name}: {cause_vi}"))
                },
            );
            NoticeDto::info(
                format!("Protected/skipped: {en_detail}"),
                format!("Không thể chặn chạy ngầm (được bảo vệ): {vi_detail}"),
            )
        } else if standby_only_count > 0 {
            let names_en = if ok_n == 1 {
                display_name_for(&succeeded[0])
            } else {
                format!("{ok_n} app(s)")
            };
            let names_vi = if ok_n == 1 {
                display_name_for(&succeeded[0])
            } else {
                format!("{ok_n} ứng dụng")
            };
            let extra_en = if err_n > 0 || blk_n > 0 {
                format!(" ({blk_n} protected, {err_n} could not be restricted)")
            } else {
                String::new()
            };
            let extra_vi = if err_n > 0 || blk_n > 0 {
                format!(" ({blk_n} được bảo vệ, {err_n} không chặn được)")
            } else {
                String::new()
            };
            NoticeDto::success(
                format!(
                    "Moved {names_en} to Restricted Standby{extra_en}. Enable \"Disable permission monitoring\" in Developer Options for deeper background limits."
                ),
                format!(
                    "Đã đưa {names_vi} về mức chờ Hạn chế{extra_vi}. Bật \"Tắt giám sát quyền\" trong Tùy chọn nhà phát triển để chặn chạy ngầm sâu hơn."
                ),
            )
        } else if blk_n == 0 && err_n == 0 {
            if ok_n == 1 {
                let name = display_name_for(&succeeded[0]);
                NoticeDto::success(
                    format!("Restricted background activity for {name}."),
                    format!("Đã chặn chạy ngầm thành công cho {name}."),
                )
            } else {
                NoticeDto::success(
                    format!("Restricted background activity for {ok_n} app(s)."),
                    format!("Đã chặn chạy ngầm thành công cho {ok_n} ứng dụng."),
                )
            }
        } else {
            let fail_hint_en = failed
                .first()
                .map(|f| format!(" · Failed: {}", format_fail_en(f)))
                .unwrap_or_default();
            let fail_hint_vi = failed
                .first()
                .map(|f| format!(" · Không chặn được: {}", format_fail_vi(f)))
                .unwrap_or_default();
            NoticeDto::success(
                format!(
                    "Restricted {ok_n} app(s) ({blk_n} protected, {err_n} failed){fail_hint_en}"
                ),
                format!(
                    "Đã chặn chạy ngầm {ok_n} ứng dụng ({blk_n} được bảo vệ, {err_n} không chặn được){fail_hint_vi}"
                ),
            )
        };
        self.emit("appdock://notice", &notice);
        self.cmd_refresh_history();
        Ok(BatchRestrictReportDto {
            succeeded,
            blocked,
            failed,
        })
    }

    pub(super) async fn cmd_build_control_plan(
        &mut self,
        input: ControlPlanRequestInput,
    ) -> Result<ControlPlanPreview, String> {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return Err("Select a device and profile first.".into());
        };
        let mode = parse_safety_mode(&input.mode)?;
        let pid =
            PackageId::parse(&input.package_id).map_err(|e| format!("Invalid package ID: {e}"))?;
        let live_pkg = self
            .last_packages
            .iter()
            .find(|p| p.package_id == pid)
            .cloned()
            .ok_or_else(|| format!("Package '{}' not found on active profile.", pid.as_str()))?;
        let dynamic = probe_dynamic_protections(
            self.transport.as_ref(),
            &dev.transport_serial,
            uid,
            dev.sdk_int,
            self.view_cancel.clone(),
        )
        .await
        .map_err(|e| format!("Dynamic safety check failed: {e}"))?;
        let mut details = inspect_package_details(
            self.transport.as_ref(),
            &dev.transport_serial,
            &pid,
            uid,
            dev.sdk_int,
            self.view_cancel.clone(),
        )
        .await
        .ok();
        if let Some(ref mut d) = details
            && let Some(ref ov) = self.cached_storage
        {
            d.storage_bytes = ov.packages.get(pid.as_str()).copied();
        }
        let target = OperationTarget {
            physical_serial: dev.physical_serial.clone(),
            transport_serial: dev.transport_serial.clone(),
            session_generation: self.session_gen.load(Ordering::SeqCst),
            user_id: uid,
        };
        let plan = validate_control_plan(
            &target,
            mode,
            &dev,
            &live_pkg,
            details.as_ref(),
            &dynamic,
            input.action,
            jiff::Timestamp::now(),
        )
        .map_err(|e| e.to_string())?;
        let preview = build_control_preview(&plan);
        self.pending_control_plans
            .insert(preview.plan_id.clone(), plan);
        Ok(preview)
    }

    pub(super) async fn cmd_execute_control_plan(
        &mut self,
        input: ExecuteControlPlanInput,
    ) -> Result<String, String> {
        let Some(plan) = self.pending_control_plans.remove(&input.plan_id) else {
            return Err("Control preview expired or already used. Please review again.".into());
        };
        let ack = ControlAcknowledgments {
            data_loss_acknowledged: input.data_loss_acknowledged,
            expert_acknowledged: input.expert_acknowledged,
        };
        let sess = self.session_gen.load(Ordering::SeqCst);
        let pid = plan.package_id().clone();
        let display = self.resolve_display_name(pid.as_str());
        let (done_en, done_vi) = match plan.action() {
            ControlAction::ClearCache => (
                format!("Cleared cache for {display}."),
                format!("Đã xóa bộ nhớ tạm của {display}."),
            ),
            ControlAction::ClearData => (
                format!("Cleared all data for {display}."),
                format!("Đã xóa toàn bộ dữ liệu của {display}."),
            ),
            ControlAction::GrantRuntimePermission { .. } => (
                format!("Allowed permission for {display}."),
                format!("Đã cấp quyền cho {display}."),
            ),
            ControlAction::RevokeRuntimePermission { .. } => (
                format!("Turned off permission for {display}."),
                format!("Đã tắt quyền của {display}."),
            ),
            ControlAction::AllowRestrictedSettings => (
                format!("Unlocked Restricted Settings toggle for {display}."),
                format!("Đã mở khóa Cài đặt bị hạn chế cho {display}."),
            ),
            _ => (
                format!("Updated {display}."),
                format!("Đã cập nhật {display} thành công."),
            ),
        };
        let timeout = recommended_control_timeout(plan.action());
        let res = match execute_control_plan(
            self.transport.as_ref(),
            &mut self.store,
            &self.locks,
            &plan,
            &ack,
            sess,
            timeout,
        )
        .await
        {
            Ok(v) => v,
            Err(e) => {
                let msg = e.to_string();
                if self.recent_error_notes.len() >= 10 {
                    self.recent_error_notes.remove(0);
                }
                self.recent_error_notes.push(msg.clone());
                self.cmd_inspect_package(pid);
                self.cmd_refresh_history();
                return Err(msg);
            }
        };
        self.emit("appdock://notice", &NoticeDto::success(done_en, done_vi));
        self.cmd_inspect_package(pid);
        self.cmd_refresh_history();
        Ok(res)
    }

    pub(super) async fn cmd_build_dry_run(
        &mut self,
        input: DryRunRequestInput,
    ) -> Result<DryRunReportDto, String> {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return Err("Select an Android device and profile first.".into());
        };
        let mode = parse_safety_mode(&input.mode)?;
        if input.items.is_empty() {
            return Err("No apps selected for Dry Run.".into());
        }

        let mut items = Vec::with_capacity(input.items.len());
        let mut catalog_hints = HashMap::new();
        for raw in &input.items {
            let package_id = PackageId::parse(&raw.package_id)
                .map_err(|e| format!("Invalid package ID '{}': {e}", raw.package_id))?;
            let action = parse_package_action(&raw.action)?;
            let cls = self
                .classify
                .classify(&package_id, &dev, self.last_dynamic.as_ref());
            catalog_hints.insert(
                package_id.as_str().to_string(),
                CatalogDependencyHint {
                    needed_by: cls.needed_by.clone(),
                    verified_source: matches!(
                        cls.source,
                        ClassificationSource::AppDockCatalog { .. }
                            | ClassificationSource::HardBlocklist
                            | ClassificationSource::DynamicProtection
                    ),
                },
            );
            items.push(PlanItemRequest {
                package_id,
                action,
                known_needed_by: cls.needed_by,
            });
        }
        enrich_plan_requests_with_dependencies(
            &mut items,
            &self.cached_details,
            &self.last_packages,
            self.last_dynamic.as_ref(),
            &catalog_hints,
        );

        let req = PlanRequest {
            target: OperationTarget {
                physical_serial: dev.physical_serial.clone(),
                transport_serial: dev.transport_serial.clone(),
                session_generation: self.session_gen.load(Ordering::SeqCst),
                user_id: uid,
            },
            mode,
            downgrade_system_uninstall_to_disable: input.downgrade_system_uninstall,
            max_plan_age_secs: Some(300),
            items,
        };

        let out = DryRunPlanner::build_plan(
            self.transport.as_ref(),
            &dev,
            &req,
            self.view_cancel.clone(),
        )
        .await
        .map_err(|e| format!("Dry Run failed: {e}"))?;

        let dto = DryRunReportDto::from_with_labels(&out.report, &self.cached_labels);
        // Keep the sealed ValidatedExecutionPlan strictly inside Rust!
        self.pending_plans
            .insert(out.plan.plan_id().to_string(), out.plan);
        Ok(dto)
    }

    pub(super) async fn cmd_execute_plan(&mut self, input: ExecutePlanInput) -> Result<(), String> {
        // Atomic take enforces single-use anti-replay protection!
        let Some(plan) = self.pending_plans.remove(&input.plan_id) else {
            return Err(
                "Execution rejected: Dry Run plan is missing, already used, or expired. Review changes again."
                    .into(),
            );
        };

        let Some(dev) = self.selected_device.clone() else {
            return Err("No active device selected.".into());
        };

        let ack = input.to_acks();
        // Fast fail-early validation before capturing snapshot or running batch
        plan.check_freshness(jiff::Timestamp::now())
            .map_err(|e| format!("Plan expired: {e}"))?;
        plan.check_acknowledgments(&ack)
            .map_err(|e| format!("Safety acknowledgment required: {e}"))?;

        let total_steps = plan.steps().len();
        self.emit(
            "appdock://batch-progress",
            &BatchProgressDto::preparing(total_steps, input.capture_snapshot_first),
        );

        let snapshot_id = if input.capture_snapshot_first {
            match SnapshotEngine::capture_snapshot(
                self.transport.as_ref(),
                &mut self.store,
                &dev,
                plan.target().user_id,
                format!("Auto pre-operation ({})", plan.plan_id()),
                CancellationToken::new(),
            )
            .await
            {
                Ok(snap) => Some(snap.snapshot_id),
                Err(e) => {
                    let unresolved = self
                        .store
                        .find_items_requiring_reconciliation(&dev.physical_serial)
                        .map_or(0, |v| v.len());
                    self.emit(
                        "appdock://batch-finished",
                        &BatchFinishedDto {
                            op_id: plan.plan_id().to_string(),
                            status: "interrupted",
                            total: total_steps,
                            succeeded: 0,
                            failed: total_steps,
                            unresolved_journal_count: unresolved,
                            completed_items: Vec::new(),
                            failures: Vec::new(),
                        },
                    );
                    return Err(format!(
                        "Pre-operation snapshot failed; aborting for safety: {e}"
                    ));
                }
            }
        } else {
            None
        };

        let batch_cancel = CancellationToken::new();
        self.set_active_batch_cancel(Some(batch_cancel.clone()));

        let pre_view_gen = self.active_view_gen.load(Ordering::SeqCst);
        let pre_session_gen = self.session_gen.load(Ordering::SeqCst);
        let sess_gen = Arc::clone(&self.session_gen);
        let prog_sink = Arc::clone(&self.sink);
        let progress_labels = self.cached_labels.clone();
        let actions_by_pkg: HashMap<String, &'static str> = plan
            .steps()
            .iter()
            .map(|s| {
                (
                    s.package_id.as_str().to_string(),
                    action_str(s.effective_action),
                )
            })
            .collect();
        let exec_res = BatchExecutor::execute_with_progress(
            self.transport.as_ref(),
            &mut self.store,
            &self.locks,
            &plan,
            ack,
            ExecutionOptions {
                snapshot_id,
                ..ExecutionOptions::default()
            },
            move || sess_gen.load(Ordering::SeqCst),
            batch_cancel,
            move |upd| {
                if let Ok(val) = serde_json::to_value(BatchProgressDto::from_update_with_labels(
                    &upd,
                    &progress_labels,
                )) {
                    prog_sink.emit_json("appdock://batch-progress", val);
                }
            },
        )
        .await;
        self.set_active_batch_cancel(None);

        let unresolved = self
            .store
            .find_items_requiring_reconciliation(&dev.physical_serial)
            .map_or(0, |v| v.len());

        match exec_res {
            Ok(report) => {
                let view_gen = self.active_view_gen.load(Ordering::SeqCst);
                let target_still_active = view_gen == pre_view_gen
                    && self.session_gen.load(Ordering::SeqCst) == pre_session_gen
                    && self
                        .selected_device
                        .as_ref()
                        .is_some_and(|d| d.physical_serial == plan.target().physical_serial)
                    && self.selected_user_id == Some(plan.target().user_id);

                // Authoritative state sync: ONLY mutate `self.last_packages` from live-verified
                // device state (never synthesize state on disconnect/timeout/uncertain), and
                // ALWAYS update `self.last_packages` BEFORE emitting `appdock://package-delta`.
                if target_still_active {
                    for rec in &report.records {
                        if rec.outcome == StepExecutionOutcome::Skipped {
                            continue;
                        }
                        if let Ok(live_state) = verify_single_package_state(
                            self.transport.as_ref(),
                            &plan.target().transport_serial,
                            &rec.package_id,
                            plan.target().user_id,
                            plan.device_sdk(),
                            Duration::from_secs(8),
                            CancellationToken::new(),
                        )
                        .await
                        {
                            self.apply_verified_package_delta(&rec.package_id, &live_state);
                            let delta = package_delta_dto(view_gen, &rec.package_id, &live_state);
                            self.emit("appdock://package-delta", &delta);
                        }
                    }
                }
                let finished = BatchFinishedDto::from_report_with_actions(
                    &report,
                    unresolved,
                    &self.cached_labels,
                    &actions_by_pkg,
                );
                self.emit("appdock://batch-finished", &finished);
                self.cmd_refresh_history();
                Ok(())
            }
            Err(e) => {
                self.emit(
                    "appdock://batch-finished",
                    &BatchFinishedDto {
                        op_id: plan.plan_id().to_string(),
                        status: "interrupted",
                        total: total_steps,
                        succeeded: 0,
                        failed: total_steps,
                        unresolved_journal_count: unresolved,
                        completed_items: Vec::new(),
                        failures: Vec::new(),
                    },
                );
                Err(format!("Execution blocked/failed: {e}"))
            }
        }
    }

    /// Synchronizes authoritative `self.last_packages` strictly from a live-verified
    /// [`SinglePackageLiveState`] (never fabricates unverified state).
    pub(super) fn apply_verified_package_delta(
        &mut self,
        package_id: &PackageId,
        live_state: &SinglePackageLiveState,
    ) {
        match live_state {
            SinglePackageLiveState::Absent => {
                self.last_packages.retain(|p| p.package_id != *package_id);
            }
            SinglePackageLiveState::Present {
                origin,
                state,
                base_apk_path,
            } => {
                if let Some(existing) = self
                    .last_packages
                    .iter_mut()
                    .find(|p| p.package_id == *package_id)
                {
                    existing.origin = *origin;
                    existing.state = *state;
                    if !base_apk_path.is_empty() {
                        existing.base_apk_path.clone_from(base_apk_path);
                    }
                } else {
                    self.last_packages.push(ScannedPackage {
                        package_id: package_id.clone(),
                        origin: *origin,
                        state: *state,
                        base_apk_path: base_apk_path.clone(),
                        apk_size_bytes: None,
                        has_launcher: false,
                        has_leanback_launcher: false,
                    });
                }
            }
        }
    }

    pub(super) fn cmd_preview_tame_packages(
        &self,
        input: TamePackagesInput,
    ) -> Result<TamePreviewDto, String> {
        let Some(dev) = self.selected_device.as_ref() else {
            return Err("Connect a device first.".into());
        };
        let level = TameLevel::parse(&input.level)
            .ok_or_else(|| format!("Unsupported Tame level '{}'", input.level))?;
        let Some(dynamic) = self.last_dynamic.as_ref() else {
            return Err("Device protection probes are not loaded yet.".into());
        };
        let pkg_index: HashMap<&str, &ScannedPackage> = self
            .last_packages
            .iter()
            .map(|p| (p.package_id.as_str(), p))
            .collect();

        let mut eligible_packages = Vec::new();
        let mut blocked = Vec::new();
        let mut requires_aggressive_ack = false;
        let mut warnings_en = Vec::new();
        let mut warnings_vi = Vec::new();
        let mut planned_actions = Vec::new();
        let caps = inspect_tame_capabilities(dev, None);

        for raw_pid in input.package_ids.into_iter().take(60) {
            let Some(&pkg) = pkg_index.get(raw_pid.as_str()) else {
                blocked.push(BatchRestrictErrorDto {
                    package_id: raw_pid,
                    reason: "Not found on active profile".into(),
                });
                continue;
            };
            let det = self.cached_details.get(raw_pid.as_str());
            match build_tame_action_sequence(level, dev, pkg, det, dynamic) {
                Ok(prop) => {
                    eligible_packages.push(raw_pid);
                    if prop.requires_aggressive_ack {
                        requires_aggressive_ack = true;
                    }
                    for w in prop.warnings_en {
                        if !warnings_en.contains(&w) {
                            warnings_en.push(w);
                        }
                    }
                    for w in prop.warnings_vi {
                        if !warnings_vi.contains(&w) {
                            warnings_vi.push(w);
                        }
                    }
                    for a in prop.actions {
                        let lbl = a.as_journal_label();
                        if !planned_actions.contains(&lbl) {
                            planned_actions.push(lbl);
                        }
                    }
                }
                Err(e) => blocked.push(BatchRestrictErrorDto {
                    package_id: raw_pid,
                    reason: e.to_string(),
                }),
            }
        }

        Ok(TamePreviewDto {
            level: level.as_str().to_string(),
            eligible_packages,
            blocked,
            requires_aggressive_ack,
            capabilities_notes: caps.notes,
            warnings_en,
            warnings_vi,
            planned_actions,
        })
    }

    pub(super) async fn cmd_apply_tame_packages(
        &mut self,
        input: TamePackagesInput,
    ) -> Result<TameBatchReportDto, String> {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return Err("Connect a device and profile first.".into());
        };
        if input.package_ids.is_empty() {
            return Err("Select at least one app first.".into());
        }
        let level = TameLevel::parse(&input.level)
            .ok_or_else(|| format!("Unsupported Tame level '{}'", input.level))?;
        let mode = parse_safety_mode(&input.mode)?;
        if level == TameLevel::Aggressive && !input.aggressive_acknowledged {
            return Err("Aggressive Tamed Mode requires explicit confirmation.".into());
        }

        let dynamic = probe_dynamic_protections_for_device(
            self.transport.as_ref(),
            &dev.transport_serial,
            uid,
            dev.sdk_int,
            dev.is_tv_environment(),
            self.view_cancel.clone(),
        )
        .await
        .map_err(|e| format!("Dynamic safety check failed: {e}"))?;
        self.last_dynamic = Some(dynamic.clone());

        let cur_sess = self.session_gen.load(Ordering::SeqCst);
        let pkg_index: HashMap<String, ScannedPackage> = self
            .last_packages
            .iter()
            .map(|p| (p.package_id.as_str().to_string(), p.clone()))
            .collect();

        let ack = ControlAcknowledgments {
            data_loss_acknowledged: false,
            expert_acknowledged: input.aggressive_acknowledged
                || mode == appdock_safety::SafetyMode::Expert,
        };
        let mut succeeded = Vec::new();
        let mut blocked = Vec::new();
        let mut failed = Vec::new();

        for raw_pid in input.package_ids.into_iter().take(60) {
            let Some(live_pkg) = pkg_index.get(&raw_pid) else {
                blocked.push(BatchRestrictErrorDto {
                    package_id: raw_pid,
                    reason: "Not found on active profile".into(),
                });
                continue;
            };
            let target = OperationTarget {
                physical_serial: dev.physical_serial.clone(),
                transport_serial: dev.transport_serial.clone(),
                session_generation: cur_sess,
                user_id: uid,
            };
            match apply_tame_for_package(
                self.transport.as_ref(),
                &mut self.store,
                &self.locks,
                &target,
                mode,
                &dev,
                live_pkg,
                &dynamic,
                level,
                &ack,
                cur_sess,
                Duration::from_secs(15),
            )
            .await
            {
                Ok(rep) => {
                    if let Ok(pid) = PackageId::parse(&raw_pid) {
                        self.cmd_inspect_package(pid);
                    }
                    succeeded.push(rep);
                }
                Err(e) => {
                    let msg = e.to_string();
                    if msg.contains("Protected")
                        || msg.contains("Hard-blocked")
                        || msg.contains("cannot be tamed")
                        || msg.contains("Fail-closed")
                    {
                        blocked.push(BatchRestrictErrorDto {
                            package_id: raw_pid,
                            reason: msg,
                        });
                    } else {
                        if self.recent_error_notes.len() >= 10 {
                            self.recent_error_notes.remove(0);
                        }
                        self.recent_error_notes.push(msg.clone());
                        failed.push(BatchRestrictErrorDto {
                            package_id: raw_pid,
                            reason: msg,
                        });
                    }
                }
            }
        }

        let ok_n = succeeded.len();
        let err_n = failed.len();
        let blk_n = blocked.len();
        let (lvl_en, lvl_vi) = match level {
            TameLevel::Gentle => ("Gentle", "Nhẹ"),
            TameLevel::Balanced => ("Balanced", "Vừa"),
            TameLevel::Aggressive => ("Max", "Tối đa"),
        };
        if ok_n > 0 {
            let (target_en, target_vi) = if ok_n == 1 {
                let name = self.resolve_display_name(&succeeded[0].package_id);
                (name.clone(), name)
            } else {
                (format!("{ok_n} apps"), format!("{ok_n} ứng dụng"))
            };
            self.emit(
                "appdock://notice",
                &NoticeDto::success(
                    format!("Set activity limit ({lvl_en}) for {target_en}."),
                    format!("Đã bật giới hạn hoạt động ({lvl_vi}) cho {target_vi}."),
                ),
            );
        } else if err_n > 0 || blk_n > 0 {
            let reason = failed
                .first()
                .or_else(|| blocked.first())
                .map(|e| e.reason.clone())
                .unwrap_or_default();
            self.emit(
                "appdock://notice",
                &NoticeDto::error_for_action(
                    "Could not apply activity limit",
                    "Không thể đặt giới hạn hoạt động",
                    reason,
                ),
            );
        }
        self.cmd_refresh_history();
        Ok(TameBatchReportDto {
            level: level.as_str().to_string(),
            succeeded,
            blocked,
            failed,
        })
    }

    pub(super) async fn cmd_untame_packages(
        &mut self,
        input: UntamePackagesInput,
    ) -> Result<UntameBatchReportDto, String> {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return Err("Connect a device and profile first.".into());
        };
        if input.package_ids.is_empty() {
            return Err("Select at least one app first.".into());
        }
        let mode = parse_safety_mode(&input.mode)?;
        let dynamic = probe_dynamic_protections_for_device(
            self.transport.as_ref(),
            &dev.transport_serial,
            uid,
            dev.sdk_int,
            dev.is_tv_environment(),
            self.view_cancel.clone(),
        )
        .await
        .map_err(|e| format!("Dynamic safety check failed: {e}"))?;
        self.last_dynamic = Some(dynamic.clone());

        let cur_sess = self.session_gen.load(Ordering::SeqCst);
        let pkg_index: HashMap<String, ScannedPackage> = self
            .last_packages
            .iter()
            .map(|p| (p.package_id.as_str().to_string(), p.clone()))
            .collect();

        let mut reports = Vec::new();
        let mut failed = Vec::new();

        for raw_pid in input.package_ids.into_iter().take(60) {
            let Some(live_pkg) = pkg_index.get(&raw_pid) else {
                failed.push(BatchRestrictErrorDto {
                    package_id: raw_pid,
                    reason: "Not found on active profile".into(),
                });
                continue;
            };
            let target = OperationTarget {
                physical_serial: dev.physical_serial.clone(),
                transport_serial: dev.transport_serial.clone(),
                session_generation: cur_sess,
                user_id: uid,
            };
            match untame_package(
                self.transport.as_ref(),
                &mut self.store,
                &self.locks,
                &target,
                mode,
                &dev,
                live_pkg,
                &dynamic,
                input.overwrite_external_drift,
                cur_sess,
                Duration::from_secs(15),
            )
            .await
            {
                Ok(rep) => {
                    if let Ok(pid) = PackageId::parse(&raw_pid) {
                        self.cmd_inspect_package(pid);
                    }
                    reports.push(rep);
                }
                Err(e) => failed.push(BatchRestrictErrorDto {
                    package_id: raw_pid,
                    reason: e.to_string(),
                }),
            }
        }

        let ok_n = reports.iter().filter(|r| r.failed_items.is_empty()).count();
        let drift_n: usize = reports.iter().map(|r| r.external_drift_items.len()).sum();
        if ok_n > 0 {
            let (target_en, target_vi) = if ok_n == 1 {
                let name = reports
                    .iter()
                    .find(|r| r.failed_items.is_empty())
                    .map_or_else(
                        || "1 app".to_string(),
                        |r| self.resolve_display_name(&r.package_id),
                    );
                (name.clone(), name)
            } else {
                (format!("{ok_n} apps"), format!("{ok_n} ứng dụng"))
            };
            let (en, vi) = if drift_n > 0 {
                (
                    format!(
                        "Restored normal activity for {target_en} ({drift_n} manual change(s) kept)."
                    ),
                    format!(
                        "Đã khôi phục hoạt động bình thường cho {target_vi} (giữ nguyên {drift_n} thiết lập đã chỉnh tay)."
                    ),
                )
            } else {
                (
                    format!("Restored normal activity for {target_en}."),
                    format!("Đã khôi phục hoạt động bình thường cho {target_vi}."),
                )
            };
            self.emit("appdock://notice", &NoticeDto::success(en, vi));
        } else if let Some(first) = failed.first() {
            self.emit(
                "appdock://notice",
                &NoticeDto::error_for_action(
                    "Could not restore normal activity",
                    "Không thể khôi phục hoạt động bình thường",
                    &first.reason,
                ),
            );
        }
        self.cmd_refresh_history();
        Ok(UntameBatchReportDto { reports, failed })
    }
}

pub(super) fn package_delta_dto(
    view_gen: u64,
    package_id: &PackageId,
    live_state: &SinglePackageLiveState,
) -> PackageDeltaDto {
    match live_state {
        SinglePackageLiveState::Absent => PackageDeltaDto {
            view_gen,
            package_id: package_id.as_str().to_string(),
            present: false,
            origin: None,
            state: None,
        },
        SinglePackageLiveState::Present { origin, state, .. } => PackageDeltaDto {
            view_gen,
            package_id: package_id.as_str().to_string(),
            present: true,
            origin: Some(origin_str(*origin)),
            state: Some(state_str(*state)),
        },
    }
}
