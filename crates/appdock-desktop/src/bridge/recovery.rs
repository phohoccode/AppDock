//! Package state snapshots, diffing, emergency recovery scripts, journal reconciliation, undo, and history.

use super::DesktopActor;
use super::execution::package_delta_dto;
use crate::dto::{
    ActionItemInput, ActiveTaskDto, BisectViewDto, DryRunReportDto, HistoryLoadedDto,
    HistoryOperationDto, NoticeDto, PostOtaReapplyDryRunDto, PreOtaBackupDryRunDto,
    SnapshotDiffDto, SnapshotDto, UndoProposalDto, action_str, notice_from_reconcile,
    notice_from_recovery_scripts, parse_safety_mode,
};
use appdock_android::PackageId;
use appdock_core::{
    BisectSessionState, BisectVerdict, DryRunPlanner, PRE_OTA_SNAPSHOT_PREFIX, PreOtaRestoreMode,
    RecoveryEngine, SnapshotEngine, advance_bisect_session, build_post_ota_reapply_requests,
    build_pre_ota_restore_requests, cancel_bisect_session, continue_bisect_multi_culprit,
    list_bisect_sessions_for_device, resume_bisect_session, start_bisect_session,
    verify_single_package_state,
};
use appdock_safety::{OperationTarget, PlanRequest};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

impl DesktopActor {
    pub(super) async fn cmd_capture_snapshot(&mut self, label: String) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "savingState",
                subject: None,
                busy: true,
            },
        );
        let res = SnapshotEngine::capture_snapshot(
            self.transport.as_ref(),
            &mut self.store,
            &dev,
            uid,
            label,
            self.view_cancel.clone(),
        )
        .await;
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "savingState",
                subject: None,
                busy: false,
            },
        );
        match res {
            Ok(snap) => {
                let n = snap.packages.len();
                self.emit(
                    "appdock://notice",
                    &NoticeDto::success(
                        format!("Saved state for {n} apps (app data is not included)."),
                        format!("Đã lưu trạng thái của {n} ứng dụng (không gồm dữ liệu app)."),
                    ),
                );
                self.cmd_refresh_history();
            }
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error_for_action(
                    "Could not save device state",
                    "Không thể lưu trạng thái ứng dụng",
                    e,
                ),
            ),
        }
    }

    pub(super) fn cmd_diff_snapshot(&self, snapshot_id: &str) -> Result<SnapshotDiffDto, String> {
        let snap = self
            .store
            .load_snapshot(snapshot_id)
            .map_err(|e| format!("Snapshot load failed: {e}"))?
            .ok_or_else(|| format!("Snapshot '{snapshot_id}' not found."))?;
        let diff = SnapshotEngine::diff_snapshot(&snap, &self.last_packages);
        Ok(SnapshotDiffDto::from(&diff))
    }

    pub(super) fn cmd_export_recovery_scripts(&self, dest_dir: &Path) {
        let (Some(dev), Some(uid)) = (self.selected_device.as_ref(), self.selected_user_id) else {
            return;
        };
        match RecoveryEngine::write_recovery_scripts(dest_dir, dev, uid, &self.last_packages) {
            Ok(w) => self.emit("appdock://notice", &notice_from_recovery_scripts(&w)),
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error_for_action(
                    "Could not save recovery files",
                    "Không thể lưu tệp khôi phục",
                    e,
                ),
            ),
        }
    }

    pub(super) async fn cmd_reconcile_journal(&mut self) {
        let Some(dev) = self.selected_device.clone() else {
            return;
        };
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "syncingDevice",
                subject: None,
                busy: true,
            },
        );
        let res = RecoveryEngine::reconcile_device_journal(
            self.transport.as_ref(),
            &mut self.store,
            &dev,
            self.view_cancel.clone(),
        )
        .await;
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "syncingDevice",
                subject: None,
                busy: false,
            },
        );
        match res {
            Ok(rep) => {
                let view_gen = self.active_view_gen.load(Ordering::SeqCst);
                let active_uid = self.selected_user_id;
                let still_same_device = self
                    .selected_device
                    .as_ref()
                    .is_some_and(|d| d.physical_serial == dev.physical_serial);
                if still_same_device && let Some(uid) = active_uid {
                    for item in &rep.reconciled_items {
                        if item.user_id != uid {
                            continue;
                        }
                        if let Ok(pkg_id) = PackageId::parse(&item.package_id)
                            && let Ok(live_state) = verify_single_package_state(
                                self.transport.as_ref(),
                                &dev.transport_serial,
                                &pkg_id,
                                uid,
                                dev.sdk_int,
                                Duration::from_secs(8),
                                self.view_cancel.clone(),
                            )
                            .await
                        {
                            self.apply_verified_package_delta(&pkg_id, &live_state);
                            let delta = package_delta_dto(view_gen, &pkg_id, &live_state);
                            self.emit("appdock://package-delta", &delta);
                        }
                    }
                }
                let remaining = self
                    .store
                    .find_items_requiring_reconciliation(&dev.physical_serial)
                    .map_or(0, |v| v.len());
                self.emit(
                    "appdock://journal-reconciled",
                    &serde_json::json!({ "unresolvedCount": remaining }),
                );
                self.emit("appdock://notice", &notice_from_reconcile(&rep));
                self.cmd_refresh_history();
            }
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error_for_action(
                    "Could not check device state",
                    "Không thể kiểm tra trạng thái thiết bị",
                    e,
                ),
            ),
        }
    }

    pub(super) fn cmd_build_undo(&self, op_id: &str) -> Result<UndoProposalDto, String> {
        let prop = RecoveryEngine::build_undo_proposal(&self.store, op_id)
            .map_err(|e| format!("Undo proposal failed: {e}"))?;
        Ok(UndoProposalDto::from(&prop))
    }

    pub(super) fn cmd_refresh_history(&self) {
        let Some(dev) = self.selected_device.as_ref() else {
            return;
        };
        let snap_ids = self
            .store
            .list_snapshots_for_device(&dev.physical_serial, self.selected_user_id)
            .unwrap_or_default();
        let mut snapshots = Vec::new();
        for id in snap_ids.into_iter().take(20) {
            if let Ok(Some(s)) = self.store.load_snapshot(&id) {
                snapshots.push(SnapshotDto::from(&s));
            }
        }

        let mut operations = Vec::new();
        if let Ok(ops) = self.store.list_recent_operations(&dev.physical_serial, 30) {
            for op in ops {
                let items = self
                    .store
                    .list_operation_items(&op.op_id)
                    .unwrap_or_default();
                operations.push(HistoryOperationDto::from_records(&op, &items));
            }
        }

        self.emit(
            "appdock://history-loaded",
            &HistoryLoadedDto {
                operations,
                snapshots,
            },
        );
    }

    fn bisect_view_from_state(&self, session: BisectSessionState) -> BisectViewDto {
        let probe_restore_items = session
            .build_probe_restore_requests(&self.last_packages)
            .into_iter()
            .map(|r| ActionItemInput {
                package_id: r.package_id.as_str().to_string(),
                action: action_str(r.action).to_string(),
            })
            .collect();
        let reapply_innocent_items = session
            .build_confirm_reapply_innocent_requests(&self.last_packages)
            .into_iter()
            .map(|r| ActionItemInput {
                package_id: r.package_id.as_str().to_string(),
                action: action_str(r.action).to_string(),
            })
            .collect();
        BisectViewDto {
            session,
            probe_restore_items,
            reapply_innocent_items,
        }
    }

    pub(super) fn cmd_start_culprit_bisect(
        &mut self,
        op_id: &str,
    ) -> Result<BisectViewDto, String> {
        let (Some(dev), Some(uid)) = (self.selected_device.as_ref(), self.selected_user_id) else {
            return Err("Connect a device and profile first.".into());
        };
        let s = start_bisect_session(&mut self.store, &dev.physical_serial, uid, op_id)
            .map_err(|e| e.to_string())?;
        Ok(self.bisect_view_from_state(s))
    }

    pub(super) fn cmd_advance_culprit_bisect(
        &mut self,
        session_id: &str,
        verdict: &str,
        note: Option<String>,
    ) -> Result<BisectViewDto, String> {
        let parsed = match verdict.trim().to_ascii_lowercase().as_str() {
            "fixed" => BisectVerdict::Fixed,
            "stillbroken" | "still_broken" => BisectVerdict::StillBroken,
            "inconclusive" => BisectVerdict::Inconclusive,
            other => return Err(format!("Unsupported bisect verdict '{other}'")),
        };
        let s = advance_bisect_session(&mut self.store, session_id, parsed, note)
            .map_err(|e| e.to_string())?;
        Ok(self.bisect_view_from_state(s))
    }

    pub(super) fn cmd_continue_culprit_bisect_multi(
        &mut self,
        session_id: &str,
    ) -> Result<BisectViewDto, String> {
        let s = continue_bisect_multi_culprit(&mut self.store, session_id)
            .map_err(|e| e.to_string())?;
        Ok(self.bisect_view_from_state(s))
    }

    pub(super) fn cmd_cancel_culprit_bisect(
        &mut self,
        session_id: &str,
    ) -> Result<BisectViewDto, String> {
        let s = cancel_bisect_session(&mut self.store, session_id).map_err(|e| e.to_string())?;
        Ok(self.bisect_view_from_state(s))
    }

    pub(super) fn cmd_resume_culprit_bisect(
        &mut self,
        session_id: &str,
    ) -> Result<BisectViewDto, String> {
        let s = resume_bisect_session(&mut self.store, session_id).map_err(|e| e.to_string())?;
        Ok(self.bisect_view_from_state(s))
    }

    pub(super) fn cmd_list_culprit_bisect_sessions(&self) -> Result<Vec<BisectViewDto>, String> {
        let (Some(dev), Some(uid)) = (self.selected_device.as_ref(), self.selected_user_id) else {
            return Ok(Vec::new());
        };
        let list = list_bisect_sessions_for_device(&self.store, &dev.physical_serial, uid)
            .map_err(|e| e.to_string())?;
        Ok(list
            .into_iter()
            .map(|s| self.bisect_view_from_state(s))
            .collect())
    }

    pub(super) async fn cmd_prepare_pre_ota_restore(
        &mut self,
        restore_mode: &str,
        safety_mode: &str,
    ) -> Result<PreOtaBackupDryRunDto, String> {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return Err("Connect a device and profile first.".into());
        };
        let parsed_restore = match restore_mode.trim() {
            "otaCriticalOnly" => PreOtaRestoreMode::OtaCriticalOnly,
            "allDebloatedSystem" => PreOtaRestoreMode::AllDebloatedSystem,
            other => return Err(format!("Unsupported Pre-OTA mode '{other}'")),
        };
        let mode = parse_safety_mode(safety_mode)?;

        // Always capture Pre-OTA checkpoint with current build_fingerprint first.
        let label = format!("{PRE_OTA_SNAPSHOT_PREFIX} ({})", dev.build_display_id);
        let snap = SnapshotEngine::capture_snapshot(
            self.transport.as_ref(),
            &mut self.store,
            &dev,
            uid,
            label,
            self.view_cancel.clone(),
        )
        .await
        .map_err(|e| format!("Pre-OTA checkpoint failed: {e}"))?;
        self.cmd_refresh_history();

        let items = build_pre_ota_restore_requests(&self.last_packages, parsed_restore);
        if items.is_empty() {
            return Err("No disabled or removed system packages need restoring for OTA.".into());
        }

        let req = PlanRequest {
            target: OperationTarget {
                physical_serial: dev.physical_serial.clone(),
                transport_serial: dev.transport_serial.clone(),
                session_generation: self.session_gen.load(Ordering::SeqCst),
                user_id: uid,
            },
            mode,
            downgrade_system_uninstall_to_disable: true,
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
        .map_err(|e| format!("Pre-OTA Dry Run failed: {e}"))?;

        let dry_run = DryRunReportDto::from_with_labels(&out.report, &self.cached_labels);
        self.pending_plans
            .insert(out.plan.plan_id().to_string(), out.plan);
        Ok(PreOtaBackupDryRunDto {
            snapshot_id: snap.snapshot_id,
            dry_run,
        })
    }

    pub(super) async fn cmd_preview_post_ota_reapply(
        &mut self,
        snapshot_id: &str,
        safety_mode: &str,
        downgrade_system_uninstall: bool,
    ) -> Result<PostOtaReapplyDryRunDto, String> {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return Err("Connect a device and profile first.".into());
        };
        let mode = parse_safety_mode(safety_mode)?;
        let snap = self
            .store
            .load_snapshot(snapshot_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("Snapshot '{snapshot_id}' not found."))?;

        let prop = build_post_ota_reapply_requests(&snap, &dev, uid, &self.last_packages)
            .map_err(|e| e.to_string())?;
        if prop.reapply_requests.is_empty() {
            return Err("All packages from this Pre-OTA checkpoint are already in their target state or absent.".into());
        }

        // Mint a brand-new sealed ValidatedExecutionPlan checked against live ROM, user, and SafetyEngine.
        let req = PlanRequest {
            target: OperationTarget {
                physical_serial: dev.physical_serial.clone(),
                transport_serial: dev.transport_serial.clone(),
                session_generation: self.session_gen.load(Ordering::SeqCst),
                user_id: uid,
            },
            mode,
            downgrade_system_uninstall_to_disable: downgrade_system_uninstall,
            max_plan_age_secs: Some(300),
            items: prop.reapply_requests,
        };
        let out = DryRunPlanner::build_plan(
            self.transport.as_ref(),
            &dev,
            &req,
            self.view_cancel.clone(),
        )
        .await
        .map_err(|e| format!("Post-OTA Dry Run failed: {e}"))?;

        let dry_run = DryRunReportDto::from_with_labels(&out.report, &self.cached_labels);
        self.pending_plans
            .insert(out.plan.plan_id().to_string(), out.plan);
        Ok(PostOtaReapplyDryRunDto {
            snapshot_id: prop.snapshot_id,
            previous_build_fingerprint: prop.previous_build_fingerprint,
            current_build_fingerprint: prop.current_build_fingerprint,
            ota_fingerprint_changed: prop.ota_fingerprint_changed,
            skipped_already_applied_or_missing: prop.skipped_already_applied_or_missing,
            dry_run,
        })
    }

    pub(super) fn cmd_list_pre_ota_snapshots(&self) -> Result<Vec<SnapshotDto>, String> {
        let Some(dev) = self.selected_device.as_ref() else {
            return Ok(Vec::new());
        };
        let ids = self
            .store
            .list_snapshots_for_device(&dev.physical_serial, self.selected_user_id)
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for id in ids {
            if let Ok(Some(s)) = self.store.load_snapshot(&id)
                && s.label.starts_with(PRE_OTA_SNAPSHOT_PREFIX)
            {
                out.push(SnapshotDto::from(&s));
            }
        }
        Ok(out)
    }
}
