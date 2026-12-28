//! Dry-Run Preview & Operation Confirmation Modal.
//!
//! Displays target device, Android user, exact effective actions, reversibility,
//! blocked items, warnings, optional ADB command preview, snapshot disclaimer,
//! and mandatory acknowledgment gates before permitting `ExecutePlan`.

use crate::backend::{GuiController, UiCommand};
use crate::state::AppState;
use crate::theme::Palette;
use appdock_safety::Reversibility;
use egui::{Color32, RichText};

pub fn render_dry_run_modal(ctx: &egui::Context, state: &mut AppState, controller: &GuiController) {
    let Some(report) = state.dry_run_modal.report.clone() else {
        return;
    };
    let pal = Palette::for_mode(state.theme);
    let lang = state.lang;

    let mut close_modal = false;
    let mut execute_clicked = false;

    egui::Window::new(lang.pick(
        "Dry Run Preview & Operation Confirmation",
        "Xem trước Chạy thử (Dry Run) & Xác nhận thao tác",
    ))
    .collapsible(false)
    .resizable(true)
    .default_width(720.0)
    .max_height(620.0)
    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
    .show(ctx, |ui| {
        // Target binding header
        egui::Frame::new()
            .fill(pal.bg_sidebar)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .corner_radius(6)
            .inner_margin(8)
            .show(ui, |ui| {
                ui.label(
                    RichText::new(format!(
                        "{}: {} | HW Serial: {} | Transport: {} | Android User: {} | Mode: {:?}",
                        lang.pick("Target", "Thiết bị đích"),
                        report.device_model,
                        report.target.physical_serial,
                        report.target.transport_serial,
                        report.target.user_id,
                        report.mode
                    ))
                    .small()
                    .strong(),
                );
                ui.label(
                    RichText::new(lang.pick(
                        "Dry Run performed ZERO changes on the device. Plan will be re-validated against live device state immediately before execution.",
                        "Dry Run KHÔNG làm thay đổi thiết bị. Kế hoạch sẽ được kiểm tra lại trực tiếp với thiết bị ngay trước khi thực thi.",
                    ))
                    .small()
                    .color(pal.text_muted),
                );
            });

        ui.add_space(6.0);

        egui::ScrollArea::vertical()
            .max_height(320.0)
            .show(ui, |ui| {
                // 1. Executable Steps
                ui.label(
                    RichText::new(format!(
                        "{} ({})",
                        lang.pick("Planned Operations", "Thao tác dự kiến thực thi"),
                        report.executable_steps.len()
                    ))
                    .strong(),
                );

                for preview in &report.executable_steps {
                    let s = &preview.step;
                    let rev_col = match s.reversibility {
                        Reversibility::IrreversibleUserDataLoss => pal.danger,
                        Reversibility::ReversibleViaEnable => pal.success,
                        _ => pal.warning,
                    };
                    egui::Frame::new()
                        .fill(pal.bg_card)
                        .stroke(egui::Stroke::new(1.0, pal.border))
                        .corner_radius(4)
                        .inner_margin(6)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(s.package_id.as_str()).strong());
                                ui.label(
                                    RichText::new(format!(
                                        "{:?} -> {:?} ({})",
                                        s.expected_before_state,
                                        s.expected_after_state,
                                        s.effective_action.as_label()
                                    ))
                                    .small(),
                                );
                                ui.label(
                                    RichText::new(format!("{:?}", s.reversibility))
                                        .small()
                                        .color(rev_col),
                                );
                            });
                            if state.dry_run_modal.show_adb_commands {
                                for cmd in &preview.adb_commands {
                                    ui.label(
                                        RichText::new(format!("  $ adb shell {cmd}"))
                                            .small()
                                            .monospace()
                                            .color(pal.text_muted),
                                    );
                                }
                            }
                        });
                }

                // 2. Blocked Items
                if !report.blocked_items.is_empty() {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!(
                            "{} ({})",
                            lang.pick("Blocked by Safety Engine", "Bị chặn bởi Safety Engine"),
                            report.blocked_items.len()
                        ))
                        .strong()
                        .color(pal.danger),
                    );
                    for blk in &report.blocked_items {
                        ui.label(
                            RichText::new(format!(
                                "• {} — {}",
                                blk.package_id, blk.explanation
                            ))
                            .small()
                            .color(pal.danger),
                        );
                    }
                }

                // 3. Warnings
                if !report.warnings.is_empty() {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!(
                            "{} ({})",
                            lang.pick("Safety Warnings", "Cảnh báo an toàn"),
                            report.warnings.len()
                        ))
                        .strong()
                        .color(pal.warning),
                    );
                    for w in &report.warnings {
                        ui.label(RichText::new(format!("• {w:?}")).small().color(pal.warning));
                    }
                }
            });

        ui.add_space(6.0);
        ui.separator();

        ui.checkbox(
            &mut state.dry_run_modal.show_adb_commands,
            lang.pick("Show exact ADB commands", "Hiển thị chính xác lệnh ADB sẽ chạy"),
        );

        ui.checkbox(
            &mut state.dry_run_modal.capture_snapshot_first,
            lang.pick(
                "Capture Package State Snapshot before executing (records enabled/disabled/removed state ONLY — NOT an application data backup)",
                "Tự chụp Package State Snapshot trước khi chạy (CHỈ lưu trạng thái gói — KHÔNG phải sao lưu dữ liệu ứng dụng)",
            ),
        );

        // Mandatory acknowledgment gates
        if report.requires_expert_ack {
            ui.checkbox(
                &mut state.dry_run_modal.ack.expert_mode_acknowledged,
                RichText::new(lang.pick(
                    "I understand I am executing an Expert Mode operation.",
                    "Tôi hiểu mình đang thực thi thao tác ở Chế độ Chuyên gia.",
                ))
                .color(pal.warning),
            );
        }
        if report.requires_system_uninstall_ack {
            ui.checkbox(
                &mut state.dry_run_modal.ack.system_uninstall_acknowledged,
                RichText::new(lang.pick(
                    "I confirm direct uninstall-for-user of system package(s) instead of Disable.",
                    "Tôi xác nhận gỡ trực tiếp gói hệ thống cho user thay vì Vô hiệu hóa.",
                ))
                .color(pal.warning),
            );
        }
        if report.requires_user_data_loss_ack {
            ui.checkbox(
                &mut state.dry_run_modal.ack.user_data_loss_acknowledged,
                RichText::new(lang.pick(
                    "I understand uninstalling User App(s) permanently deletes app data and CANNOT be restored by a Package State Snapshot.",
                    "Tôi hiểu gỡ ứng dụng người dùng sẽ xóa vĩnh viễn dữ liệu ứng dụng và KHÔNG thể khôi phục bằng Package State Snapshot.",
                ))
                .color(pal.danger),
            );
        }

        ui.add_space(8.0);
        let acks_ok = (!report.requires_expert_ack
            || state.dry_run_modal.ack.expert_mode_acknowledged)
            && (!report.requires_system_uninstall_ack
                || state.dry_run_modal.ack.system_uninstall_acknowledged)
            && (!report.requires_user_data_loss_ack
                || state.dry_run_modal.ack.user_data_loss_acknowledged);
        let can_execute = !report.executable_steps.is_empty() && acks_ok;

        ui.horizontal(|ui| {
            if ui.button(lang.pick("Cancel", "Đóng")).clicked() {
                close_modal = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let exec_btn = egui::Button::new(
                    RichText::new(format!(
                        "{} ({})",
                        lang.pick("Confirm & Execute", "Xác nhận & Thực thi"),
                        report.executable_steps.len()
                    ))
                    .strong()
                    .color(Color32::WHITE),
                )
                .fill(if can_execute { pal.accent } else { pal.border });
                if ui.add_enabled(can_execute, exec_btn).clicked() {
                    execute_clicked = true;
                }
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
