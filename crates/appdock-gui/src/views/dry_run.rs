//! Review Changes confirmation sheet (internally powered by `DryRunPlanner`
//! and sealed `ValidatedExecutionPlan` — zero mutations happen until confirmed).

use crate::backend::{GuiController, UiCommand};
use crate::i18n::Language;
use crate::state::AppState;
use crate::theme::{Palette, ThemeMode};
use crate::ui_kit::{
    app_icon, humanize_package_id, pill_badge, primary_icon_button, secondary_icon_button, semibold,
};
use appdock_safety::Reversibility;
use egui::{CornerRadius, Label, Margin, RichText, Stroke};
use lucide_icons::Icon;

pub fn render_dry_run_modal(ctx: &egui::Context, state: &mut AppState, controller: &GuiController) {
    let Some(report) = state.dry_run_modal.report.clone() else {
        return;
    };
    let pal = Palette::for_mode(state.theme);
    let dark = state.theme == ThemeMode::Dark;
    let lang = state.lang;

    let mut close_modal = false;
    let mut execute_clicked = false;

    egui::Window::new(lang.pick("Review Changes", "Xem lại thay đổi"))
        .collapsible(false)
        .resizable(true)
        .default_width(640.0)
        .max_height(600.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(
            egui::Frame::window(&ctx.global_style())
                .fill(pal.bg_card)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(20)),
        )
        .show(ctx, |ui| {
            // Calm target header
            egui::Frame::new()
                .fill(pal.bg_surface)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(semibold(
                        format!("{} · User {}", report.device_model, report.target.user_id),
                        14.0,
                        pal.text_primary,
                    ));
                    ui.add(
                        Label::new(
                            RichText::new(lang.pick(
                                "Nothing has changed on your device yet. Review the list below before applying.",
                                "Chưa có thay đổi nào trên thiết bị. Hãy kiểm tra danh sách bên dưới trước khi áp dụng.",
                            ))
                            .size(13.0)
                            .color(pal.text_muted),
                        )
                        .wrap(),
                    );
                });

            ui.add_space(12.0);

            egui::ScrollArea::vertical()
                .max_height(280.0)
                .show(ui, |ui| {
                    ui.label(semibold(
                        format!(
                            "{} ({})",
                            lang.pick("Changes to Apply", "Thay đổi sẽ thực hiện"),
                            report.executable_steps.len()
                        ),
                        14.0,
                        pal.text_primary,
                    ));
                    ui.add_space(6.0);

                    for preview in &report.executable_steps {
                        let s = &preview.step;
                        let (rev_txt, text_color, fill_color) =
                            reversibility_pill(s.reversibility, lang, pal);
                        egui::Frame::new()
                            .fill(pal.bg_surface)
                            .stroke(Stroke::new(1.0, pal.border))
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal_wrapped(|ui| {
                                    let friendly = humanize_package_id(s.package_id.as_str());
                                    app_icon(
                                        ui,
                                        pal,
                                        dark,
                                        state.icon_texture(&s.package_id),
                                        s.package_id.as_str(),
                                        &friendly,
                                        None,
                                        24.0,
                                    );
                                    ui.label(semibold(friendly, 14.0, pal.text_primary));
                                    pill_badge(
                                        ui,
                                        s.effective_action.as_label(),
                                        pal.accent,
                                        pal.accent_soft,
                                    );
                                    pill_badge(ui, rev_txt, text_color, fill_color);
                                });
                                ui.label(
                                    RichText::new(s.package_id.as_str())
                                        .size(12.0)
                                        .color(pal.text_muted),
                                );
                                if state.dry_run_modal.show_adb_commands {
                                    ui.add_space(3.0);
                                    for cmd in &preview.adb_commands {
                                        ui.add(
                                            Label::new(
                                                RichText::new(format!("adb shell {cmd}"))
                                                    .size(12.0)
                                                    .monospace()
                                                    .color(pal.text_muted),
                                            )
                                            .wrap(),
                                        );
                                    }
                                }
                            });
                        ui.add_space(5.0);
                    }

                    // Blocked Items
                    if !report.blocked_items.is_empty() {
                        ui.add_space(8.0);
                        ui.label(semibold(
                            format!(
                                "{} ({})",
                                lang.pick("Protected (Skipped)", "Được bảo vệ (Bỏ qua)"),
                                report.blocked_items.len()
                            ),
                            14.0,
                            pal.danger,
                        ));
                        ui.add_space(4.0);
                        for blk in &report.blocked_items {
                            ui.add(
                                Label::new(
                                    RichText::new(format!(
                                        "• {} — {}",
                                        humanize_package_id(blk.package_id.as_str()),
                                        blk.explanation
                                    ))
                                    .size(13.0)
                                    .color(pal.danger),
                                )
                                .wrap(),
                            );
                        }
                    }

                    // Warnings
                    if !report.warnings.is_empty() {
                        ui.add_space(8.0);
                        ui.label(semibold(
                            format!(
                                "{} ({})",
                                lang.pick("Notices", "Lưu ý an toàn"),
                                report.warnings.len()
                            ),
                            14.0,
                            pal.warning,
                        ));
                        for w in &report.warnings {
                            ui.add(
                                Label::new(
                                    RichText::new(format!("• {w:?}"))
                                        .size(12.5)
                                        .color(pal.warning),
                                )
                                .wrap(),
                            );
                        }
                    }
                });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);

            ui.checkbox(
                &mut state.dry_run_modal.capture_snapshot_first,
                RichText::new(lang.pick(
                    "Save app state before applying (records enabled/removed states only, not app data)",
                    "Lưu trạng thái ứng dụng trước khi chạy (chỉ lưu trạng thái bật/gỡ, không sao lưu dữ liệu trong app)",
                ))
                .size(13.0),
            );

            ui.checkbox(
                &mut state.dry_run_modal.show_adb_commands,
                RichText::new(lang.pick("Show technical ADB commands", "Hiển thị lệnh ADB kỹ thuật"))
                    .size(13.0)
                    .color(pal.text_muted),
            );

            if report.requires_expert_ack {
                ui.checkbox(
                    &mut state.dry_run_modal.ack.expert_mode_acknowledged,
                    RichText::new(lang.pick(
                        "I understand I am applying changes in Expert Mode.",
                        "Tôi hiểu mình đang áp dụng thay đổi ở Chế độ Chuyên gia.",
                    ))
                    .size(13.0)
                    .color(pal.warning),
                );
            }
            if report.requires_system_uninstall_ack {
                ui.checkbox(
                    &mut state.dry_run_modal.ack.system_uninstall_acknowledged,
                    RichText::new(lang.pick(
                        "I confirm removing system app(s) for this user instead of disabling.",
                        "Tôi xác nhận gỡ ứng dụng hệ thống cho user này thay vì tạm tắt.",
                    ))
                    .size(13.0)
                    .color(pal.warning),
                );
            }
            if report.requires_user_data_loss_ack {
                ui.checkbox(
                    &mut state.dry_run_modal.ack.user_data_loss_acknowledged,
                    RichText::new(lang.pick(
                        "I understand removing User App(s) permanently deletes their data and cannot be undone by a saved state.",
                        "Tôi hiểu gỡ ứng dụng người dùng sẽ xóa vĩnh viễn dữ liệu và không thể khôi phục từ trạng thái đã lưu.",
                    ))
                    .size(13.0)
                    .color(pal.danger),
                );
            }

            ui.add_space(12.0);
            let acks_ok = (!report.requires_expert_ack
                || state.dry_run_modal.ack.expert_mode_acknowledged)
                && (!report.requires_system_uninstall_ack
                    || state.dry_run_modal.ack.system_uninstall_acknowledged)
                && (!report.requires_user_data_loss_ack
                    || state.dry_run_modal.ack.user_data_loss_acknowledged);
            let can_execute = !report.executable_steps.is_empty() && acks_ok;

            ui.horizontal(|ui| {
                if secondary_icon_button(ui, pal, Some(Icon::X), lang.pick("Cancel", "Hủy"))
                    .clicked()
                {
                    close_modal = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(can_execute, |ui| {
                        let lbl = format!(
                            "{} ({})",
                            lang.pick("Apply Changes", "Áp dụng thay đổi"),
                            report.executable_steps.len()
                        );
                        if primary_icon_button(ui, pal, Some(Icon::Check), &lbl).clicked() {
                            execute_clicked = true;
                        }
                    });
                });
            });
        });

    if execute_clicked {
        controller.send(UiCommand::ExecutePlan {
            plan_id: report.plan_id,
            ack: state.dry_run_modal.ack,
            capture_snapshot_first: state.dry_run_modal.capture_snapshot_first,
        });
        state.dry_run_modal.report = None;
    } else if close_modal {
        state.dry_run_modal.report = None;
    }
}

fn reversibility_pill(
    rev: Reversibility,
    lang: Language,
    pal: Palette,
) -> (&'static str, egui::Color32, egui::Color32) {
    match rev {
        Reversibility::ReversibleViaEnable => (
            lang.pick("Easily reversible", "Dễ bật lại"),
            pal.success,
            pal.success_soft,
        ),
        Reversibility::ReversibleViaInstallExisting => (
            lang.pick("Restorable system app", "Có thể khôi phục"),
            pal.warning,
            pal.warning_soft,
        ),
        Reversibility::IrreversibleUserDataLoss => (
            lang.pick("Deletes app data", "Xóa dữ liệu app"),
            pal.danger,
            pal.danger_soft,
        ),
        Reversibility::ReversibleViaReupdate => (
            lang.pick("Re-update from Play Store", "Cập nhật lại từ cửa hàng"),
            pal.warning,
            pal.warning_soft,
        ),
    }
}
