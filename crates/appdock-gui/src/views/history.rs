//! Recovery view: restore removed system apps, compare saved states,
//! undo recent changes, and export offline emergency recovery scripts.

use crate::backend::{GuiController, UiCommand, single_action_request};
use crate::state::AppState;
use crate::theme::{Palette, ThemeMode};
use crate::ui_kit::{
    app_icon, card, humanize_package_id, pill_badge, primary_icon_button, secondary_icon_button,
    semibold,
};
use appdock_android::{PackageInstallState, PackageOrigin};
use appdock_core::SnapshotEngine;
use appdock_safety::PackageAction;
use egui::{CornerRadius, Label, Margin, RichText, Stroke};
use lucide_icons::Icon;

pub fn render_history_view(ui: &mut egui::Ui, state: &AppState, controller: &GuiController) {
    let pal = Palette::for_mode(state.theme);
    let dark = state.theme == ThemeMode::Dark;
    let lang = state.lang;
    let has_dev = state.active_device.is_some();

    // Header
    ui.horizontal_wrapped(|ui| {
        ui.label(semibold(
            lang.pick("Recovery", "Khôi phục"),
            22.0,
            pal.text_primary,
        ));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_enabled_ui(has_dev, |ui| {
                if secondary_icon_button(
                    ui,
                    pal,
                    Some(Icon::RefreshCw),
                    lang.pick("Refresh", "Làm mới"),
                )
                .clicked()
                {
                    controller.send(UiCommand::RefreshHistory);
                }
                if secondary_icon_button(
                    ui,
                    pal,
                    Some(Icon::Download),
                    lang.pick("Export Script...", "Xuất Script..."),
                )
                .on_hover_text(lang.pick(
                    "Export offline .bat and .sh recovery scripts for this device.",
                    "Xuất script khôi phục ngoại tuyến (.bat và .sh) cho thiết bị này.",
                ))
                .clicked()
                    && let Some(dir) = rfd::FileDialog::new().pick_folder()
                {
                    controller.send(UiCommand::ExportRecoveryScripts { dest_dir: dir });
                }
                if secondary_icon_button(
                    ui,
                    pal,
                    Some(Icon::ShieldCheck),
                    lang.pick("Sync Device", "Kiểm tra máy"),
                )
                .clicked()
                {
                    controller.send(UiCommand::ReconcileJournal);
                }
            });
        });
    });

    ui.add_space(4.0);
    ui.add(
        Label::new(
            RichText::new(lang.pick(
                "Restore removed system apps or revert saved states. Saved states do not back up personal app data.",
                "Khôi phục ứng dụng hệ thống đã gỡ hoặc quay lại trạng thái đã lưu. Không sao lưu dữ liệu cá nhân bên trong app.",
            ))
            .size(13.5)
            .color(pal.text_muted),
        )
        .wrap(),
    );
    ui.add_space(14.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
        let max_w = (ui.available_width() - 12.0).min(920.0);
        ui.set_max_width(max_w);

        // 1. Active Undo Proposal
        if let Some(ref prop) = state.active_undo_proposal {
            card(ui, pal, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(semibold(
                        lang.pick("Undo Ready", "Sẵn sàng hoàn tác"),
                        15.5,
                        pal.accent,
                    ));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_enabled_ui(
                            !prop.reversible_requests.is_empty() && !state.batch_running,
                            |ui| {
                                if primary_icon_button(
                                    ui,
                                    pal,
                                    Some(Icon::RotateCcw),
                                    lang.pick("Review Undo", "Xem lại hoàn tác"),
                                )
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
                });
                ui.add_space(6.0);
                for req in &prop.reversible_requests {
                    ui.label(
                        RichText::new(format!(
                            "• {} → {}",
                            humanize_package_id(req.package_id.as_str()),
                            req.action.as_label()
                        ))
                        .size(13.5),
                    );
                }
                for note in &prop.non_reversible_notes {
                    ui.add(
                        Label::new(
                            RichText::new(format!("• {note}"))
                                .size(13.0)
                                .color(pal.warning),
                        )
                        .wrap(),
                    );
                }
            });
            ui.add_space(12.0);
        }

        // 2. Active Snapshot Diff
        if let Some(ref diff) = state.active_snapshot_diff {
            card(ui, pal, |ui| {
                let restore_reqs = SnapshotEngine::build_restore_requests(diff);
                ui.horizontal_wrapped(|ui| {
                    ui.label(semibold(
                        format!(
                            "{} ({} {})",
                            lang.pick("State Comparison", "So sánh trạng thái"),
                            diff.state_changes.len(),
                            lang.pick("changed", "thay đổi")
                        ),
                        15.5,
                        pal.success,
                    ));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_enabled_ui(!restore_reqs.is_empty() && !state.batch_running, |ui| {
                            if primary_icon_button(
                                ui,
                                pal,
                                Some(Icon::RotateCcw),
                                lang.pick("Review Restore", "Xem lại khôi phục"),
                            )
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
                });
                ui.add_space(6.0);
                for ch in &diff.state_changes {
                    ui.label(
                        RichText::new(format!(
                            "• {} — {} → {}",
                            humanize_package_id(&ch.package_id),
                            ch.live_state,
                            ch.snapshot_state
                        ))
                        .size(13.5),
                    );
                }
                if !diff.unrestorable_user_apps.is_empty() {
                    ui.add_space(6.0);
                    ui.label(semibold(
                        lang.pick(
                            "User apps cannot be restored from saved state:",
                            "Ứng dụng người dùng không thể khôi phục từ trạng thái đã lưu:",
                        ),
                        13.0,
                        pal.warning,
                    ));
                    for u in &diff.unrestorable_user_apps {
                        ui.add(
                            Label::new(
                                RichText::new(format!("• {} — {}", u.package_id, u.reason))
                                    .size(12.5)
                                    .color(pal.warning),
                            )
                            .wrap(),
                        );
                    }
                }
            });
            ui.add_space(12.0);
        }

        // 3. Removed System Apps
        let uninstalled_sys: Vec<_> = state
            .rows
            .iter()
            .filter(|r| {
                r.package.state == PackageInstallState::UninstalledForUser
                    && r.package.origin != PackageOrigin::User
            })
            .collect();
        card(ui, pal, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(semibold(
                    format!(
                        "{} ({})",
                        lang.pick("Removed System Apps", "Ứng dụng hệ thống đã gỡ"),
                        uninstalled_sys.len()
                    ),
                    15.5,
                    pal.text_primary,
                ));
                if !uninstalled_sys.is_empty() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary_icon_button(
                            ui,
                            pal,
                            Some(Icon::RotateCcw),
                            lang.pick("Restore All", "Khôi phục tất cả"),
                        )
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
                                downgrade_system_uninstall: state
                                    .downgrade_system_uninstall_in_safe,
                                items,
                            });
                        }
                    });
                }
            });
            ui.add_space(6.0);
            if uninstalled_sys.is_empty() {
                ui.label(
                    RichText::new(lang.pick(
                        "No removed system apps found for this profile.",
                        "Không có ứng dụng hệ thống nào đang bị gỡ trên hồ sơ này.",
                    ))
                    .size(13.5)
                    .color(pal.text_muted),
                );
            } else {
                for row in uninstalled_sys.iter().take(40) {
                    let friendly = humanize_package_id(row.package.package_id.as_str());
                    ui.horizontal(|ui| {
                        app_icon(
                            ui,
                            pal,
                            dark,
                            state.icon_texture(&row.package.package_id),
                            row.package.package_id.as_str(),
                            &friendly,
                            Some(row.package.origin),
                            24.0,
                        );
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(semibold(friendly, 14.0, pal.text_primary));
                            ui.label(
                                RichText::new(row.package.package_id.as_str())
                                    .size(12.0)
                                    .color(pal.text_muted),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if secondary_icon_button(
                                ui,
                                pal,
                                Some(Icon::RotateCcw),
                                lang.pick("Restore", "Khôi phục"),
                            )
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
                    });
                    ui.separator();
                }
            }
        });

        ui.add_space(12.0);

        // 4. Saved States
        card(ui, pal, |ui| {
            ui.label(semibold(
                format!(
                    "{} ({})",
                    lang.pick("Saved States", "Trạng thái đã lưu"),
                    state.snapshots.len()
                ),
                15.5,
                pal.text_primary,
            ));
            ui.add_space(6.0);
            if state.snapshots.is_empty() {
                ui.label(
                    RichText::new(lang.pick(
                        "No saved states yet. Click \"Save State\" on the Apps screen anytime.",
                        "Chưa có trạng thái nào được lưu. Bấm \"Lưu trạng thái\" ở màn hình Ứng dụng.",
                    ))
                    .size(13.5)
                    .color(pal.text_muted),
                );
            } else {
                for snap in &state.snapshots {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(semibold(&snap.label, 14.0, pal.text_primary));
                        ui.label(
                            RichText::new(format!(
                                "{} · User {} · {} {}",
                                snap.created_at,
                                snap.user_id,
                                snap.packages.len(),
                                lang.pick("apps", "ứng dụng")
                            ))
                            .size(13.0)
                            .color(pal.text_muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if secondary_icon_button(
                                ui,
                                pal,
                                Some(Icon::RotateCcw),
                                lang.pick("Compare", "So sánh"),
                            )
                            .clicked()
                            {
                                controller.send(UiCommand::DiffSnapshot {
                                    snapshot_id: snap.snapshot_id.clone(),
                                });
                            }
                        });
                    });
                }
            }
        });

        ui.add_space(12.0);

        // 5. Recent Activity
        card(ui, pal, |ui| {
            ui.label(semibold(
                format!(
                    "{} ({})",
                    lang.pick("Recent Activity", "Hoạt động gần đây"),
                    state.history_operations.len()
                ),
                15.5,
                pal.text_primary,
            ));
            ui.add_space(6.0);
            if state.history_operations.is_empty() {
                ui.label(
                    RichText::new(lang.pick(
                        "No changes recorded yet.",
                        "Chưa có thay đổi nào được ghi nhận.",
                    ))
                    .size(13.5)
                    .color(pal.text_muted),
                );
            } else {
                for entry in &state.history_operations {
                    let op = &entry.operation;
                    let completed = format!("{:?}", op.status) == "Completed";
                    egui::Frame::new()
                        .fill(pal.bg_surface)
                        .stroke(Stroke::new(1.0, pal.border))
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                ui.label(semibold(
                                    format!("{} · User {}", op.created_at, op.user_id),
                                    13.5,
                                    pal.text_primary,
                                ));
                                pill_badge(
                                    ui,
                                    if completed {
                                        lang.pick("Completed", "Hoàn tất")
                                    } else {
                                        lang.pick("Needs Check", "Cần kiểm tra")
                                    },
                                    if completed { pal.success } else { pal.warning },
                                    if completed {
                                        pal.success_soft
                                    } else {
                                        pal.warning_soft
                                    },
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if secondary_icon_button(
                                            ui,
                                            pal,
                                            Some(Icon::RotateCcw),
                                            lang.pick("Undo", "Hoàn tác"),
                                        )
                                        .clicked()
                                        {
                                            controller.send(UiCommand::BuildUndoForOperation {
                                                op_id: op.op_id.clone(),
                                            });
                                        }
                                    },
                                );
                            });
                            for item in &entry.items {
                                ui.label(
                                    RichText::new(format!(
                                        "• {} · {}",
                                        humanize_package_id(&item.package_id),
                                        item.action
                                    ))
                                    .size(12.5)
                                    .color(pal.text_muted),
                                );
                            }
                        });
                    ui.add_space(6.0);
                }
            }
        });
    });
}
