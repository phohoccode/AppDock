//! Recovery Center & Operation History:
//! - Live-device journal reconciliation for crash/disconnect-interrupted batches
//! - 1-click Undo Proposal routed strictly through DryRunPlanner & SafetyEngine
//! - Snapshot Diff & Selective Restore (honestly separating Package State from App Data)
//! - Uninstalled System Apps Browser with 1-click Dry Run Restore Existing
//! - Offline Emergency Recovery Script export (.bat + .sh)

use crate::backend::{GuiController, UiCommand, single_action_request};
use crate::state::AppState;
use crate::theme::Palette;
use appdock_android::{PackageInstallState, PackageOrigin};
use appdock_core::SnapshotEngine;
use appdock_safety::PackageAction;
use egui::{Color32, RichText};

pub fn render_history_view(ui: &mut egui::Ui, state: &AppState, controller: &GuiController) {
    let pal = Palette::for_mode(state.theme);
    let lang = state.lang;

    ui.horizontal_wrapped(|ui| {
        ui.heading(lang.pick(
            "Recovery Center & Operation History",
            "Trung tâm Phục hồi & Lịch sử thao tác",
        ));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(lang.pick("Refresh", "Làm mới")).clicked() {
                controller.send(UiCommand::RefreshHistory);
            }
            if ui
                .button(lang.pick(
                    "Export Recovery Scripts (.bat/.sh)...",
                    "Xuất Script khôi phục (.bat/.sh)...",
                ))
                .clicked()
                && let Some(dir) = rfd::FileDialog::new().pick_folder()
            {
                controller.send(UiCommand::ExportRecoveryScripts { dest_dir: dir });
            }
            if ui
                .button(lang.pick(
                    "Reconcile Journal with Device",
                    "Đối chiếu Journal với thiết bị",
                ))
                .clicked()
            {
                controller.send(UiCommand::ReconcileJournal);
            }
        });
    });

    ui.label(
        RichText::new(lang.pick(
            "Package State Snapshots and Recovery Scripts restore enabled/installed package states ONLY. They are NOT full application data backups (/data/data).",
            "Package State Snapshot và Recovery Script CHỈ khôi phục trạng thái bật/gỡ gói. Đây KHÔNG phải bản sao lưu dữ liệu ứng dụng (/data/data).",
        ))
        .small()
        .color(pal.text_muted),
    );
    ui.add_space(8.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
        // 1. Active Undo Proposal card (routes directly into DryRunPlanner!)
        if let Some(ref prop) = state.active_undo_proposal {
            egui::Frame::new()
                .fill(pal.bg_card)
                .stroke(egui::Stroke::new(1.0, pal.accent))
                .corner_radius(6)
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} ({})",
                                lang.pick("Undo Proposal Ready", "Đề xuất Hoàn tác sẵn sàng"),
                                &prop.op_id[..8.min(prop.op_id.len())]
                            ))
                            .strong()
                            .color(pal.accent),
                        );
                        ui.add_enabled_ui(
                            !prop.reversible_requests.is_empty() && !state.batch_running,
                            |ui| {
                                if ui
                                    .button(lang.pick(
                                        "Dry Run Undo (Safety Engine)",
                                        "Chạy thử Hoàn tác (Safety Engine)",
                                    ))
                                    .clicked()
                                {
                                    controller.send(UiCommand::BuildDryRun {
                                        mode: state.safety_mode,
                                        downgrade_system_uninstall: state
                                            .downgrade_system_uninstall_in_safe,
                                        items: prop.reversible_requests.clone(),
                                    });
                                }
                            },
                        );
                    });
                    for req in &prop.reversible_requests {
                        ui.label(
                            RichText::new(format!(
                                "• {} -> {:?}",
                                req.package_id.as_str(),
                                req.action
                            ))
                            .small(),
                        );
                    }
                    for note in &prop.non_reversible_notes {
                        ui.label(
                            RichText::new(format!("! {note}"))
                                .small()
                                .color(pal.warning),
                        );
                    }
                });
            ui.add_space(8.0);
        }

        // 2. Active Snapshot Diff & Selective Restore card
        if let Some(ref diff) = state.active_snapshot_diff {
            egui::Frame::new()
                .fill(pal.bg_card)
                .stroke(egui::Stroke::new(1.0, pal.success))
                .corner_radius(6)
                .inner_margin(10)
                .show(ui, |ui| {
                    let restore_reqs = SnapshotEngine::build_restore_requests(diff);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{}: {} {} · {} {}",
                                lang.pick("Snapshot Diff", "So sánh Snapshot"),
                                diff.state_changes.len(),
                                lang.pick("changed", "thay đổi"),
                                diff.unchanged_count,
                                lang.pick("unchanged", "không đổi"),
                            ))
                            .strong()
                            .color(pal.success),
                        );
                        ui.add_enabled_ui(!restore_reqs.is_empty() && !state.batch_running, |ui| {
                            if ui
                                .button(lang.pick(
                                    "Dry Run Restore Diff",
                                    "Chạy thử Khôi phục Snapshot",
                                ))
                                .clicked()
                            {
                                controller.send(UiCommand::BuildDryRun {
                                    mode: state.safety_mode,
                                    downgrade_system_uninstall: state
                                        .downgrade_system_uninstall_in_safe,
                                    items: restore_reqs.clone(),
                                });
                            }
                        });
                    });
                    for ch in &diff.state_changes {
                        ui.label(
                            RichText::new(format!(
                                "• {} ({}): live {} -> snapshot {}",
                                ch.package_id, ch.origin, ch.live_state, ch.snapshot_state
                            ))
                            .small(),
                        );
                    }
                    if !diff.unrestorable_user_apps.is_empty() {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(lang.pick(
                                "Unrestorable User Apps (Package State Snapshot does NOT contain user APKs or app data):",
                                "Ứng dụng người dùng không thể khôi phục (Snapshot KHÔNG chứa file APK hay dữ liệu ứng dụng):",
                            ))
                            .small()
                            .strong()
                            .color(pal.warning),
                        );
                        for u in &diff.unrestorable_user_apps {
                            ui.label(
                                RichText::new(format!("  • {} — {}", u.package_id, u.reason))
                                    .small()
                                    .color(pal.warning),
                            );
                        }
                    }
                });
            ui.add_space(8.0);
        }

        // 3. Uninstalled System Apps Browser (1-click Dry Run Restore Existing)
        let uninstalled_sys: Vec<_> = state
            .rows
            .iter()
            .filter(|r| {
                r.package.state == PackageInstallState::UninstalledForUser
                    && r.package.origin != PackageOrigin::User
            })
            .collect();
        egui::Frame::new()
            .fill(pal.bg_card)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .corner_radius(6)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} ({})",
                            lang.pick(
                                "Uninstalled System Apps Browser",
                                "Trình duyệt ứng dụng hệ thống đã gỡ cho User"
                            ),
                            uninstalled_sys.len()
                        ))
                        .strong(),
                    );
                    if !uninstalled_sys.is_empty()
                        && ui
                            .small_button(lang.pick(
                                "Dry Run: Restore All",
                                "Chạy thử: Khôi phục tất cả",
                            ))
                            .clicked()
                    {
                        let items = uninstalled_sys
                            .iter()
                            .map(|r| {
                                single_action_request(
                                    r.package.package_id.clone(),
                                    PackageAction::RestoreExisting,
                                )
                            })
                            .collect();
                        controller.send(UiCommand::BuildDryRun {
                            mode: state.safety_mode,
                            downgrade_system_uninstall: state.downgrade_system_uninstall_in_safe,
                            items,
                        });
                    }
                });
                if uninstalled_sys.is_empty() {
                    ui.label(
                        RichText::new(lang.pick(
                            "No uninstalled-for-user system packages detected on this profile.",
                            "Không có ứng dụng hệ thống nào ở trạng thái đã gỡ trên user này.",
                        ))
                        .small()
                        .color(pal.text_muted),
                    );
                } else {
                    for row in uninstalled_sys.iter().take(40) {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(row.package.package_id.as_str())
                                    .small()
                                    .monospace(),
                            );
                            if ui
                                .small_button(lang.pick("Dry Run: Restore", "Chạy thử: Khôi phục"))
                                .clicked()
                            {
                                controller.send(UiCommand::BuildDryRun {
                                    mode: state.safety_mode,
                                    downgrade_system_uninstall: state
                                        .downgrade_system_uninstall_in_safe,
                                    items: vec![single_action_request(
                                        row.package.package_id.clone(),
                                        PackageAction::RestoreExisting,
                                    )],
                                });
                            }
                        });
                    }
                }
            });
        ui.add_space(10.0);

        // 4. Latest Batch / APK Install result summary
        if let Some(ref last) = state.last_batch_report {
            egui::Frame::new()
                .fill(pal.bg_card)
                .stroke(egui::Stroke::new(1.0, pal.accent))
                .corner_radius(6)
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!(
                            "{}: {} ({:?})",
                            lang.pick("Latest Operation Result", "Kết quả thao tác gần nhất"),
                            last.op_id,
                            last.status
                        ))
                        .strong(),
                    );
                    for rec in &last.records {
                        ui.label(
                            RichText::new(format!(
                                "• {} — {:?} (after: {:?}) {}",
                                rec.package_id,
                                rec.outcome,
                                rec.observed_after_state,
                                rec.detail.as_deref().unwrap_or("")
                            ))
                            .small(),
                        );
                    }
                });
            ui.add_space(8.0);
        }

        // 5. Transaction Journal Operations
        ui.label(
            RichText::new(format!(
                "{} ({})",
                lang.pick(
                    "Transaction Journal Operations",
                    "Nhật ký giao dịch (SQLite WAL)"
                ),
                state.history_operations.len()
            ))
            .strong(),
        );
        if state.history_operations.is_empty() {
            ui.label(
                RichText::new(lang.pick(
                    "No operations recorded yet.",
                    "Chưa có thao tác nào được ghi nhận.",
                ))
                .color(pal.text_muted),
            );
        }
        for entry in &state.history_operations {
            let op = &entry.operation;
            egui::Frame::new()
                .fill(pal.bg_card)
                .stroke(egui::Stroke::new(1.0, pal.border))
                .corner_radius(6)
                .inner_margin(8)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let status_col = if format!("{:?}", op.status) == "Completed" {
                            pal.success
                        } else {
                            pal.warning
                        };
                        ui.label(
                            RichText::new(format!(
                                "{} · User {} · {:?}",
                                op.created_at, op.user_id, op.status
                            ))
                            .strong()
                            .color(status_col),
                        );
                        if ui
                            .small_button(lang.pick("Propose Undo", "Đề xuất Hoàn tác"))
                            .clicked()
                        {
                            controller.send(UiCommand::BuildUndoForOperation {
                                op_id: op.op_id.clone(),
                            });
                        }
                    });
                    for item in &entry.items {
                        ui.label(
                            RichText::new(format!(
                                "  [{}] {} · {} ({} -> {:?})",
                                item.status.as_str(),
                                item.package_id,
                                item.action,
                                item.before_state,
                                item.after_state
                            ))
                            .small()
                            .color(pal.text_muted),
                        );
                    }
                });
            ui.add_space(4.0);
        }

        ui.add_space(10.0);

        // 6. Package State Snapshots
        ui.label(
            RichText::new(format!(
                "{} ({})",
                lang.pick("Package State Snapshots", "Ảnh chụp trạng thái gói"),
                state.snapshots.len()
            ))
            .strong(),
        );
        for snap in &state.snapshots {
            egui::Frame::new()
                .fill(Color32::TRANSPARENT)
                .inner_margin(egui::Margin::symmetric(0, 2))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "• {} — {} (User {}, {} packages)",
                                snap.created_at,
                                snap.label,
                                snap.user_id,
                                snap.packages.len()
                            ))
                            .small(),
                        );
                        if ui
                            .small_button(lang.pick("Diff & Restore", "So sánh & Khôi phục"))
                            .clicked()
                        {
                            controller.send(UiCommand::DiffSnapshot {
                                snapshot_id: snap.snapshot_id.clone(),
                            });
                        }
                    });
                });
        }
    });
}
