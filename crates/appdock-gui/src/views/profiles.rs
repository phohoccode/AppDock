//! Debloat Profiles view: export, import, cross-device OEM/ROM/SDK portability checks,
//! and mandatory Dry-Run / Safety Engine validation before execution.

use crate::backend::{GuiController, UiCommand};
use crate::i18n::Language;
use crate::state::AppState;
use crate::theme::Palette;
use appdock_safety::PackageAction;
use egui::{Color32, RichText};

pub fn render_profiles_view(ui: &mut egui::Ui, state: &mut AppState, controller: &GuiController) {
    let pal = Palette::for_mode(state.theme);
    let lang = state.lang;

    ui.heading(lang.pick("Debloat Profiles", "Cấu hình Debloat"));
    ui.label(
        RichText::new(lang.pick(
            "Profiles exported from one device are NEVER blindly trusted on another. Every profile is re-validated against the target device's Hard Blocklist and live Dynamic Protections via Dry Run.",
            "Cấu hình xuất từ một thiết bị KHÔNG BAO GIỜ được tin cậy mù trên thiết bị khác. Mọi cấu hình đều phải kiểm tra lại qua Danh sách chặn cứng, Bảo vệ động và Dry Run trên máy đích.",
        ))
        .small()
        .color(pal.text_muted),
    );
    ui.add_space(10.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
        // 1. Export Profile Card
        egui::Frame::new()
            .fill(pal.bg_card)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .corner_radius(6)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.label(
                    RichText::new(lang.pick(
                        "Export Portable Profile (.appdock-profile.json)",
                        "Xuất cấu hình di động (.appdock-profile.json)",
                    ))
                    .strong(),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(lang.pick("Profile name:", "Tên cấu hình:"));
                    ui.add(
                        egui::TextEdit::singleline(&mut state.profile_name_input)
                            .desired_width(240.0),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(lang.pick("Description:", "Mô tả:"));
                    ui.add(
                        egui::TextEdit::singleline(&mut state.profile_desc_input)
                            .desired_width(360.0),
                    );
                });
                ui.add_space(6.0);

                ui.horizontal_wrapped(|ui| {
                    let has_dev = state.active_device.is_some();
                    ui.add_enabled_ui(has_dev, |ui| {
                        if ui
                            .button(lang.pick(
                                "Export Current Disabled/Removed State...",
                                "Xuất trạng thái đã tắt/gỡ hiện tại...",
                            ))
                            .clicked()
                            && let Some(path) = rfd::FileDialog::new()
                                .set_file_name("device-debloat.appdock-profile.json")
                                .add_filter("AppDock Profile", &["json"])
                                .save_file()
                        {
                            controller.send(UiCommand::ExportDebloatProfile {
                                name: state.profile_name_input.clone(),
                                description: state.profile_desc_input.clone(),
                                dest_path: path,
                                selected_only: None,
                                default_action: PackageAction::Disable,
                            });
                        }

                        let sel_count = state.selected_packages.len();
                        ui.add_enabled_ui(sel_count > 0, |ui| {
                            if ui
                                .button(format!(
                                    "{} ({sel_count})...",
                                    lang.pick(
                                        "Export Selected Packages as Disable Profile",
                                        "Xuất các gói đã chọn (Tắt)"
                                    )
                                ))
                                .clicked()
                                && let Some(path) = rfd::FileDialog::new()
                                    .set_file_name("selected.appdock-profile.json")
                                    .add_filter("AppDock Profile", &["json"])
                                    .save_file()
                            {
                                controller.send(UiCommand::ExportDebloatProfile {
                                    name: state.profile_name_input.clone(),
                                    description: state.profile_desc_input.clone(),
                                    dest_path: path,
                                    selected_only: Some(state.selected_packages.clone()),
                                    default_action: PackageAction::Disable,
                                });
                            }
                        });
                    });
                });
            });

        ui.add_space(10.0);

        // 2. Import & Revalidate Profile Card
        egui::Frame::new()
            .fill(pal.bg_card)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .corner_radius(6)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(lang.pick(
                            "Import & Revalidate Profile on Target Device",
                            "Nhập & kiểm tra lại cấu hình trên máy đích",
                        ))
                        .strong(),
                    );
                    ui.add_enabled_ui(state.active_device.is_some(), |ui| {
                        if ui
                            .button(lang.pick(
                                "Load .appdock-profile.json...",
                                "Chọn tệp .appdock-profile.json...",
                            ))
                            .clicked()
                            && let Some(path) = rfd::FileDialog::new()
                                .add_filter("AppDock Profile", &["json"])
                                .pick_file()
                        {
                            controller.send(UiCommand::LoadDebloatProfile { path });
                        }
                    });
                });

                if let Some(ref eval) = state.active_profile_eval {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!(
                            "{}: {}",
                            lang.pick("Loaded Profile", "Cấu hình đã nạp"),
                            eval.profile_name
                        ))
                        .strong()
                        .color(pal.accent),
                    );

                    if !eval.portability_warnings.is_empty() {
                        ui.add_space(4.0);
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(245, 158, 11, 26))
                            .stroke(egui::Stroke::new(1.0, pal.warning))
                            .corner_radius(6)
                            .inner_margin(8)
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(lang.pick(
                                        "Cross-Device Portability Warnings",
                                        "Cảnh báo tương thích giữa các thiết bị",
                                    ))
                                    .strong()
                                    .color(pal.warning),
                                );
                                for w in &eval.portability_warnings {
                                    let msg = match lang {
                                        Language::English => &w.message_en,
                                        Language::Vietnamese => &w.message_vi,
                                    };
                                    ui.label(
                                        RichText::new(format!("• [{0}] {msg}", w.code)).small(),
                                    );
                                }
                            });
                    }

                    ui.add_space(6.0);
                    ui.label(format!(
                        "{}: {} | {}: {} | {}: {}",
                        lang.pick("Actionable on this device", "Có thể áp dụng"),
                        eval.plan_requests.len(),
                        lang.pick("Already satisfied", "Đã đúng trạng thái"),
                        eval.already_satisfied.len(),
                        lang.pick("Not installed on target", "Không có trên máy đích"),
                        eval.not_installed_on_target.len()
                    ));

                    if !eval.skipped_incompatible_entries.is_empty() {
                        ui.label(
                            RichText::new(format!(
                                "{}: {}",
                                lang.pick("Skipped incompatible", "Bỏ qua không tương thích"),
                                eval.skipped_incompatible_entries.join("; ")
                            ))
                            .small()
                            .color(pal.text_muted),
                        );
                    }

                    ui.add_space(8.0);
                    ui.add_enabled_ui(
                        !eval.plan_requests.is_empty() && !state.batch_running,
                        |ui| {
                            if ui
                                .button(
                                    RichText::new(lang.pick(
                                        "Run Dry Run Preview (Safety Engine)",
                                        "Chạy thử Dry Run (Qua Safety Engine)",
                                    ))
                                    .strong(),
                                )
                                .clicked()
                            {
                                controller.send(UiCommand::BuildDryRun {
                                    mode: state.safety_mode,
                                    downgrade_system_uninstall: state
                                        .downgrade_system_uninstall_in_safe,
                                    items: eval.plan_requests.clone(),
                                });
                            }
                        },
                    );
                }
            });
    });
}
