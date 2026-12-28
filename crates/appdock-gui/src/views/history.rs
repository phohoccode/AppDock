//! Recovery view: restore removed system apps, compare saved states,
//! undo recent changes, and export offline emergency recovery scripts.

use crate::backend::{GuiController, UiCommand, single_action_request};
use crate::state::AppState;
use crate::theme::{Palette, ThemeMode};
use crate::ui_kit::{
    CENTERED_PAGE_W, CONTROL_H, app_icon, card, centered_scroll_page, format_friendly_timestamp,
    friendly_action_label, friendly_action_str, friendly_snapshot_label, humanize_package_id,
    pill_badge, primary_icon_button, secondary_icon_button, semibold,
};
use appdock_android::{PackageInstallState, PackageOrigin};
use appdock_core::SnapshotEngine;
use appdock_safety::PackageAction;
use egui::{Align, CornerRadius, Label, Layout, Margin, RichText, Stroke, Vec2};
use lucide_icons::Icon;

const HISTORY_COLLAPSE_LIMIT: usize = 3;

pub fn render_history_view(ui: &mut egui::Ui, state: &mut AppState, controller: &GuiController) {
    let pal = Palette::for_mode(state.theme);
    let dark = state.theme == ThemeMode::Dark;
    let lang = state.lang;
    let has_dev = state.active_device.is_some();

    centered_scroll_page(ui, CENTERED_PAGE_W, |ui| {
        // Page Header (aligned to the exact same 840px centered column as the cards below)
        ui.horizontal_wrapped(|ui| {
            ui.label(semibold(
                lang.pick("Recovery", "Khôi phục"),
                22.0,
                pal.text_primary,
            ));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add_enabled_ui(has_dev, |ui| {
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

                    // Surface "Check Device" only when there are interrupted items needing reconciliation
                    if state.unresolved_journal_count > 0
                        && secondary_icon_button(
                            ui,
                            pal,
                            Some(Icon::ShieldCheck),
                            lang.pick("Check Device", "Kiểm tra máy"),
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
                    "Restore removed system apps or compare saved states. Saved states do not back up personal app data.",
                    "Khôi phục ứng dụng hệ thống đã gỡ hoặc so sánh các trạng thái đã lưu. Không sao lưu dữ liệu cá nhân bên trong app.",
                ))
                .size(13.5)
                .color(pal.text_muted),
            )
            .wrap(),
        );
        ui.add_space(16.0);

        // 1. Active Undo Proposal
        if let Some(ref prop) = state.active_undo_proposal {
            card(ui, pal, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(semibold(
                        lang.pick("Undo Ready", "Sẵn sàng hoàn tác"),
                        15.5,
                        pal.accent,
                    ));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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
                                    state.dry_run_loading = true;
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
                            friendly_action_label(req.action, lang)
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
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_enabled_ui(!restore_reqs.is_empty() && !state.batch_running, |ui| {
                            if primary_icon_button(
                                ui,
                                pal,
                                Some(Icon::RotateCcw),
                                lang.pick("Review Restore", "Xem lại khôi phục"),
                            )
                            .clicked()
                            {
                                state.dry_run_loading = true;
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
                if diff.state_changes.is_empty() && diff.unrestorable_user_apps.is_empty() {
                    ui.label(
                        RichText::new(lang.pick(
                            "Your phone matches this saved state — no differences found.",
                            "Điện thoại hiện đang khớp hoàn toàn với trạng thái đã lưu này.",
                        ))
                        .size(13.5)
                        .color(pal.text_muted),
                    );
                }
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
                            "Removed user apps cannot be restored from saved state:",
                            "Ứng dụng người dùng đã gỡ không thể khôi phục từ trạng thái đã lưu:",
                        ),
                        13.0,
                        pal.warning,
                    ));
                    for u in &diff.unrestorable_user_apps {
                        ui.add(
                            Label::new(
                                RichText::new(format!(
                                    "• {} ({})",
                                    humanize_package_id(&u.package_id),
                                    u.package_id
                                ))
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
            .cloned()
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
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary_icon_button(
                            ui,
                            pal,
                            Some(Icon::RotateCcw),
                            lang.pick("Restore All", "Khôi phục tất cả"),
                        )
                        .clicked()
                        {
                            state.dry_run_loading = true;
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
            ui.add_space(8.0);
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
                for (idx, row) in uninstalled_sys.iter().take(40).enumerate() {
                    if idx > 0 {
                        ui.separator();
                    }
                    let friendly = humanize_package_id(row.package.package_id.as_str());
                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), 44.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            app_icon(
                                ui,
                                pal,
                                dark,
                                state.icon_texture(&row.package.package_id),
                                row.package.package_id.as_str(),
                                &friendly,
                                Some(row.package.origin),
                                28.0,
                            );
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.label(semibold(&friendly, 14.0, pal.text_primary));
                                ui.label(
                                    RichText::new(row.package.package_id.as_str())
                                        .size(12.0)
                                        .color(pal.text_muted),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if secondary_icon_button(
                                    ui,
                                    pal,
                                    Some(Icon::RotateCcw),
                                    lang.pick("Restore", "Khôi phục"),
                                )
                                .clicked()
                                {
                                    state.dry_run_loading = true;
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
                        },
                    );
                }
            }
        });

        ui.add_space(14.0);

        // 4. Saved States (clean friendly titles, local time, vertically centered rows!)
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
            ui.add_space(8.0);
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
                for (idx, snap) in state.snapshots.iter().enumerate() {
                    if idx > 0 {
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);
                    }
                    let title = friendly_snapshot_label(&snap.label, lang);
                    let time_str = format_friendly_timestamp(&snap.created_at, lang);
                    let meta = format!(
                        "{time_str} · {} {}",
                        snap.packages.len(),
                        lang.pick("apps", "ứng dụng")
                    );
                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), 42.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(semibold(&title, 14.0, pal.text_primary));
                                ui.label(RichText::new(&meta).size(12.5).color(pal.text_muted));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if secondary_icon_button(
                                    ui,
                                    pal,
                                    Some(Icon::ArrowLeftRight),
                                    lang.pick("Compare", "So sánh"),
                                )
                                .clicked()
                                {
                                    controller.send(UiCommand::DiffSnapshot {
                                        snapshot_id: snap.snapshot_id.clone(),
                                    });
                                }
                            });
                        },
                    );
                }
            }
        });

        ui.add_space(14.0);

        // 5. Recent Activity (localized actions, local timestamps, compact expandable lists)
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
            ui.add_space(8.0);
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
                    let op_id = op.op_id.clone();
                    let completed = format!("{:?}", op.status) == "Completed";
                    let time_str = format_friendly_timestamp(&op.created_at, lang);
                    let total_items = entry.items.len();
                    let is_expanded = state.expanded_history_ops.contains(&op_id);

                    // Check if at least one item in this entry is potentially reversible
                    let has_reversible = entry.items.iter().any(|it| {
                        it.action == "Disable"
                            || it.action == "Enable"
                            || it.action == "RestoreExisting"
                            || it.before_state.contains("System")
                    });

                    egui::Frame::new()
                        .fill(pal.bg_surface)
                        .stroke(Stroke::new(1.0, pal.border))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.allocate_ui_with_layout(
                                Vec2::new(ui.available_width(), CONTROL_H),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    ui.label(semibold(&time_str, 13.5, pal.text_primary));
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
                                    pill_badge(
                                        ui,
                                        &format!(
                                            "{total_items} {}",
                                            lang.pick("apps", "ứng dụng")
                                        ),
                                        pal.text_muted,
                                        pal.bg_control,
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let btn = ui.add_enabled_ui(has_reversible, |ui| {
                                            secondary_icon_button(
                                                ui,
                                                pal,
                                                Some(Icon::RotateCcw),
                                                lang.pick("Undo", "Hoàn tác"),
                                            )
                                        });
                                        if btn.inner.clicked() {
                                            controller.send(UiCommand::BuildUndoForOperation {
                                                op_id: op_id.clone(),
                                            });
                                        } else if !has_reversible {
                                            btn.inner.on_disabled_hover_text(lang.pick(
                                                "Removed user apps cannot be restored automatically.",
                                                "Ứng dụng người dùng đã gỡ không thể tự động hoàn tác.",
                                            ));
                                        }
                                    });
                                },
                            );

                            ui.add_space(6.0);
                            let show_count = if is_expanded {
                                total_items
                            } else {
                                total_items.min(HISTORY_COLLAPSE_LIMIT)
                            };
                            for item in entry.items.iter().take(show_count) {
                                let name = humanize_package_id(&item.package_id);
                                let act = friendly_action_str(&item.action, lang);
                                ui.label(
                                    RichText::new(format!("• {name} — {act}"))
                                        .size(13.0)
                                        .color(pal.text_muted),
                                );
                            }

                            if total_items > HISTORY_COLLAPSE_LIMIT {
                                ui.add_space(4.0);
                                let toggle_lbl = if is_expanded {
                                    lang.pick("Show less", "Thu gọn").to_string()
                                } else {
                                    format!(
                                        "{} (+{} {})",
                                        lang.pick("Show all", "Xem tất cả"),
                                        total_items - HISTORY_COLLAPSE_LIMIT,
                                        lang.pick("more", "mục nữa")
                                    )
                                };
                                if ui
                                    .add(
                                        egui::Button::new(semibold(toggle_lbl, 12.5, pal.accent))
                                            .frame(false),
                                    )
                                    .clicked()
                                {
                                    if is_expanded {
                                        state.expanded_history_ops.remove(&op_id);
                                    } else {
                                        state.expanded_history_ops.insert(op_id);
                                    }
                                }
                            }
                        });
                    ui.add_space(8.0);
                }
            }
        });
    });
}
