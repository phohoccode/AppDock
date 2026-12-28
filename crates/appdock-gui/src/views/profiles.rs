//! Profiles view: save your app cleanup list and safely validate it on any target device.

use crate::backend::{GuiController, UiCommand};
use crate::i18n::Language;
use crate::state::AppState;
use crate::theme::Palette;
use crate::ui_kit::{
    CENTERED_PAGE_W, card, centered_scroll_page, form_row, primary_icon_button,
    secondary_icon_button, semibold, text_input,
};
use appdock_safety::PackageAction;
use egui::{CornerRadius, Label, Margin, RichText, Stroke};
use lucide_icons::Icon;

pub fn render_profiles_view(ui: &mut egui::Ui, state: &mut AppState, controller: &GuiController) {
    let pal = Palette::for_mode(state.theme);
    let lang = state.lang;
    let has_dev = state.active_device.is_some();

    centered_scroll_page(ui, CENTERED_PAGE_W, |ui| {
        ui.label(semibold(
            lang.pick("Profiles", "Cấu hình"),
            22.0,
            pal.text_primary,
        ));
        ui.add_space(4.0);
        ui.add(
            Label::new(
                RichText::new(lang.pick(
                    "Save your disabled apps as a reusable profile. Every profile is checked for safety before applying to another phone.",
                    "Lưu danh sách ứng dụng đã dọn thành cấu hình dùng lại. Mọi cấu hình đều được kiểm tra an toàn trước khi áp dụng sang máy khác.",
                ))
                .size(13.5)
                .color(pal.text_muted),
            )
            .wrap(),
        );
        ui.add_space(16.0);

        if !has_dev {
            egui::Frame::new()
                .fill(pal.bg_card)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(lang.pick(
                            "Connect an Android phone to save or apply cleanup profiles.",
                            "Hãy kết nối điện thoại Android để lưu hoặc áp dụng cấu hình dọn ứng dụng.",
                        ))
                        .size(13.5)
                        .color(pal.text_muted),
                    );
                });
            ui.add_space(14.0);
        }

        // 1. Save Profile Card (flush-left form labels, zero useless "(0)" button!)
        card(ui, pal, |ui| {
            ui.label(semibold(
                lang.pick("Save Profile", "Lưu cấu hình"),
                15.5,
                pal.text_primary,
            ));
            ui.add_space(12.0);

            form_row(ui, pal, 96.0, lang.pick("Name", "Tên"), |ui| {
                text_input(
                    ui,
                    pal,
                    &mut state.profile_name_input,
                    lang.pick("Profile name", "Tên cấu hình"),
                    300.0,
                );
            });
            ui.add_space(8.0);
            form_row(ui, pal, 96.0, lang.pick("Note", "Ghi chú"), |ui| {
                text_input(
                    ui,
                    pal,
                    &mut state.profile_desc_input,
                    lang.pick("Optional description...", "Mô tả ngắn (tùy chọn)..."),
                    380.0,
                );
            });

            ui.add_space(14.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add_enabled_ui(has_dev, |ui| {
                    if primary_icon_button(
                        ui,
                        pal,
                        Some(Icon::Save),
                        lang.pick("Save Current Setup...", "Lưu trạng thái hiện tại..."),
                    )
                    .clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .set_file_name("device-cleanup.appdock-profile.json")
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

                    // Show "Save Selected Apps" ONLY when the user has actually selected apps
                    let sel_count = state.selected_packages.len();
                    if sel_count > 0 {
                        let lbl = format!(
                            "{} ({sel_count})...",
                            lang.pick("Save Selected Apps", "Lưu app đã chọn")
                        );
                        if secondary_icon_button(ui, pal, Some(Icon::Bookmark), &lbl).clicked()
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
                    }
                });
            });
        });

        ui.add_space(14.0);

        // 2. Apply Saved Profile Card
        card(ui, pal, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(semibold(
                    lang.pick("Apply Saved Profile", "Áp dụng cấu hình đã lưu"),
                    15.5,
                    pal.text_primary,
                ));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(has_dev, |ui| {
                        if secondary_icon_button(
                            ui,
                            pal,
                            Some(Icon::FolderOpen),
                            lang.pick("Choose File...", "Chọn tệp..."),
                        )
                        .clicked()
                            && let Some(path) = rfd::FileDialog::new()
                                .add_filter("AppDock Profile", &["json"])
                                .pick_file()
                        {
                            controller.send(UiCommand::LoadDebloatProfile { path });
                        }
                    });
                });
            });

            if let Some(ref eval) = state.active_profile_eval {
                ui.add_space(10.0);
                ui.label(semibold(&eval.profile_name, 14.5, pal.accent));

                if !eval.portability_warnings.is_empty() {
                    ui.add_space(6.0);
                    egui::Frame::new()
                        .fill(pal.warning_soft)
                        .stroke(Stroke::new(1.0, pal.warning.gamma_multiply(0.4)))
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(semibold(
                                lang.pick(
                                    "Device Compatibility Notice",
                                    "Lưu ý tương thích thiết bị",
                                ),
                                13.5,
                                pal.warning,
                            ));
                            for w in &eval.portability_warnings {
                                let msg = match lang {
                                    Language::English => &w.message_en,
                                    Language::Vietnamese => &w.message_vi,
                                };
                                ui.add(
                                    Label::new(
                                        RichText::new(format!("• {msg}"))
                                            .size(13.0)
                                            .color(pal.text_primary),
                                    )
                                    .wrap(),
                                );
                            }
                        });
                }

                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!(
                        "{}: {}  ·  {}: {}  ·  {}: {}",
                        lang.pick("Ready to apply", "Có thể áp dụng"),
                        eval.plan_requests.len(),
                        lang.pick("Already done", "Đã khớp"),
                        eval.already_satisfied.len(),
                        lang.pick("Not on this device", "Không có trên máy"),
                        eval.not_installed_on_target.len()
                    ))
                    .size(13.5)
                    .color(pal.text_muted),
                );

                ui.add_space(10.0);
                ui.add_enabled_ui(
                    !eval.plan_requests.is_empty()
                        && !state.batch_running
                        && !state.dry_run_loading,
                    |ui| {
                        if primary_icon_button(
                            ui,
                            pal,
                            Some(Icon::Check),
                            lang.pick("Review Changes", "Xem lại thay đổi"),
                        )
                        .clicked()
                        {
                            state.dry_run_loading = true;
                            controller.send(UiCommand::BuildDryRun {
                                mode: state.safety_mode,
                                downgrade_system_uninstall: state
                                    .downgrade_system_uninstall_in_safe,
                                items: eval.plan_requests.clone(),
                            });
                        }
                    },
                );
            } else {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(lang.pick(
                        "Choose an .appdock-profile.json file to preview which apps match this phone.",
                        "Chọn tệp .appdock-profile.json để xem trước các ứng dụng tương thích trên máy này.",
                    ))
                    .size(13.5)
                    .color(pal.text_muted),
                );
            }
        });
    });
}
