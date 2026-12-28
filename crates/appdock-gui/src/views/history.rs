//! Operation History, Snapshots, and Live-Device Reconciliation view.

use crate::backend::{GuiController, UiCommand};
use crate::state::AppState;
use crate::theme::Palette;
use egui::RichText;

pub fn render_history_view(ui: &mut egui::Ui, state: &AppState, controller: &GuiController) {
    let pal = Palette::for_mode(state.theme);
    let lang = state.lang;

    ui.horizontal(|ui| {
        ui.heading(lang.pick(
            "Operation History & Snapshots",
            "Lịch sử thao tác & Snapshot",
        ));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(lang.pick("Refresh", "Làm mới")).clicked() {
                controller.send(UiCommand::RefreshHistory);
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
            "Snapshots store Package State ONLY (enabled/disabled/uninstalled-for-user). They are NOT full application data backups.",
            "Snapshot CHỈ lưu trạng thái gói (bật/tắt/đã gỡ). Đây KHÔNG phải bản sao lưu dữ liệu ứng dụng.",
        ))
        .small()
        .color(pal.text_muted),
    );
    ui.add_space(8.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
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
                        ui.label(
                            RichText::new(format!(
                                "{} · User {} · {:?}",
                                op.created_at, op.user_id, op.status
                            ))
                            .strong(),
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
        ui.label(
            RichText::new(format!(
                "{} ({})",
                lang.pick("Package State Snapshots", "Ảnh chụp trạng thái gói"),
                state.snapshots.len()
            ))
            .strong(),
        );
        for snap in &state.snapshots {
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
        }
    });
}
