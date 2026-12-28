//! Settings and Wireless ADB management views.

use crate::backend::{GuiController, UiCommand};
use crate::i18n::Language;
use crate::state::AppState;
use crate::theme::{Palette, ThemeMode};
use appdock_classify::{UAD_NG_LICENSE_NOTICE_EN, UAD_NG_LICENSE_NOTICE_VI};
use egui::RichText;

pub fn render_settings_view(ui: &mut egui::Ui, state: &mut AppState, controller: &GuiController) {
    let pal = Palette::for_mode(state.theme);
    let lang = state.lang;

    ui.heading(lang.pick("Settings", "Cài đặt"));
    ui.add_space(8.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
        // Appearance & Language
        egui::Frame::new()
            .fill(pal.bg_card)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .corner_radius(6)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.label(RichText::new(lang.pick("Interface", "Giao diện")).strong());
                ui.horizontal(|ui| {
                    ui.label(lang.pick("Language:", "Ngôn ngữ:"));
                    ui.selectable_value(&mut state.lang, Language::English, "English (Default)");
                    ui.selectable_value(&mut state.lang, Language::Vietnamese, "Tiếng Việt");
                });
                ui.horizontal(|ui| {
                    ui.label(lang.pick("Theme:", "Chủ đề:"));
                    ui.selectable_value(
                        &mut state.theme,
                        ThemeMode::Dark,
                        lang.pick("Dark", "Tối"),
                    );
                    ui.selectable_value(
                        &mut state.theme,
                        ThemeMode::Light,
                        lang.pick("Light", "Sáng"),
                    );
                });
                ui.checkbox(
                    &mut state.downgrade_system_uninstall_in_safe,
                    lang.pick(
                        "In Safe Mode, automatically downgrade system package Uninstall to Disable",
                        "Trong Chế độ An toàn, tự chuyển gỡ gói hệ thống sang Vô hiệu hóa (Disable)",
                    ),
                );
            });

        ui.add_space(10.0);

        // Classification Catalog & Optional External UAD-NG Feed (License-compliant)
        egui::Frame::new()
            .fill(pal.bg_card)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .corner_radius(6)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.label(
                    RichText::new(lang.pick(
                        "Classification Catalogs (Offline-First)",
                        "Cơ sở dữ liệu Phân loại (Hoạt động Offline)",
                    ))
                    .strong(),
                );
                ui.label(format!(
                    "• AppDock Clean-Room Baseline (Apache-2.0): v{} ({} rules)",
                    state.baseline_version, state.baseline_rules
                ));
                if let Some(ref ext_lbl) = state.external_label {
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "• External Feed: {ext_lbl} ({} entries, GPL-3.0)",
                            state.external_rules
                        ));
                        if ui.small_button(lang.pick("Remove", "Gỡ nguồn")).clicked() {
                            controller.send(UiCommand::ClearExternalUadFeed);
                        }
                    });
                }

                ui.add_space(6.0);
                ui.label(
                    RichText::new(match lang {
                        Language::English => UAD_NG_LICENSE_NOTICE_EN,
                        Language::Vietnamese => UAD_NG_LICENSE_NOTICE_VI,
                    })
                    .small()
                    .color(pal.text_muted),
                );
                ui.checkbox(
                    &mut state.external_license_ack,
                    lang.pick(
                        "I acknowledge the GPL-3.0 upstream notice for importing an external uad_lists.json file",
                        "Tôi đã đọc thông báo giấy phép GPL-3.0 khi nhập tệp uad_lists.json bên ngoài",
                    ),
                );
                ui.add_enabled_ui(state.external_license_ack, |ui| {
                    if ui
                        .button(lang.pick(
                            "Import Local uad_lists.json...",
                            "Nhập tệp uad_lists.json cục bộ...",
                        ))
                        .clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("JSON", &["json"])
                            .pick_file()
                    {
                        controller.send(UiCommand::LoadExternalUadFeed {
                            path,
                            license_acknowledged: true,
                        });
                    }
                });
            });

        ui.add_space(10.0);

        // ADB Server Non-Interference Status
        egui::Frame::new()
            .fill(pal.bg_card)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .corner_radius(6)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.label(RichText::new("ADB Server").strong());
                if let Some(ref srv) = state.server_info {
                    ui.label(format!(
                        "Address: {} | Protocol v{} | Ownership: {:?}",
                        srv.addr, srv.protocol_version, srv.ownership
                    ));
                }
                ui.label(
                    RichText::new(lang.pick(
                        "AppDock connects as a Pure-Rust smart-socket client and NEVER kills or restarts an existing host ADB server.",
                        "AppDock kết nối bằng Pure-Rust smart-socket và KHÔNG BAO GIỜ tắt hoặc khởi động lại ADB server đang chạy.",
                    ))
                    .small()
                    .color(pal.text_muted),
                );
            });
    });
}

pub fn render_wireless_view(ui: &mut egui::Ui, state: &mut AppState, controller: &GuiController) {
    let pal = Palette::for_mode(state.theme);
    let lang = state.lang;

    ui.heading(lang.pick("Wireless ADB", "ADB Không dây"));
    ui.label(
        RichText::new(lang.pick(
            "Explicit user-initiated pairing and connection only. AppDock never enables TCP/IP 5555 automatically.",
            "Chỉ ghép đôi và kết nối khi người dùng chủ động thao tác. AppDock không tự động bật TCP/IP 5555.",
        ))
        .small()
        .color(pal.text_muted),
    );
    ui.add_space(10.0);

    egui::Frame::new()
        .fill(pal.bg_card)
        .stroke(egui::Stroke::new(1.0, pal.border))
        .corner_radius(6)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.label(
                RichText::new(lang.pick("Connect Endpoint (IP:Port)", "Kết nối địa chỉ (IP:Port)"))
                    .strong(),
            );
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.wifi_connect_input)
                        .hint_text("192.168.1.42:5555")
                        .desired_width(220.0),
                );
                if ui.button(lang.pick("Connect", "Kết nối")).clicked() {
                    let ep = state.wifi_connect_input.trim().to_string();
                    if !ep.is_empty() {
                        controller.send(UiCommand::ConnectWifi { endpoint: ep });
                    }
                }
            });

            ui.add_space(10.0);
            ui.label(
                RichText::new(lang.pick(
                    "Android 11+ Wireless Debugging Pairing",
                    "Ghép đôi Wireless Debugging Android 11+",
                ))
                .strong(),
            );
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.wifi_pair_endpoint)
                        .hint_text("192.168.1.42:37123")
                        .desired_width(190.0),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut state.wifi_pair_code)
                        .hint_text("6-digit code")
                        .desired_width(110.0),
                );
                if ui.button(lang.pick("Pair", "Ghép đôi")).clicked() {
                    let ep = state.wifi_pair_endpoint.trim().to_string();
                    let code = state.wifi_pair_code.trim().to_string();
                    if !ep.is_empty() && !code.is_empty() {
                        controller.send(UiCommand::PairWireless { endpoint: ep, code });
                    }
                }
            });
        });
}
