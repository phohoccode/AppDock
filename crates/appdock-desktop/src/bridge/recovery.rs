//! Package state snapshots, diffing, emergency recovery scripts, journal reconciliation, undo, and history.

use super::DesktopActor;
use super::execution::package_delta_dto;
use crate::dto::{
    ActiveTaskDto, HistoryLoadedDto, HistoryOperationDto, NoticeDto, SnapshotDiffDto, SnapshotDto,
    UndoProposalDto, notice_from_reconcile, notice_from_recovery_scripts,
};
use appdock_android::PackageId;
use appdock_core::{RecoveryEngine, SnapshotEngine, verify_single_package_state};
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
                &NoticeDto::error(
                    format!("Snapshot failed: {e}"),
                    format!("Lưu trạng thái thất bại: {e}"),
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
                &NoticeDto::error(
                    format!("Recovery script export failed: {e}"),
                    format!("Xuất script khôi phục thất bại: {e}"),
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
                &NoticeDto::error(
                    format!("Device sync failed: {e}"),
                    format!("Kiểm tra thiết bị thất bại: {e}"),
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
}
