//! Apple macOS System Settings style view:
//! - Uniform 34px controls & official Lucide vector icons
//! - Friendly validation hints when Connect/Pair inputs are empty
//! - Collapsible Technical Diagnostics (ADB server, scan telemetry, live probes)

use crate::backend::{GuiController, UiCommand};
use crate::i18n::Language;
use crate::state::AppState;
use crate::theme::{Palette, ThemeMode};
use crate::ui_kit::{
    card, primary_icon_button, secondary_icon_button, segmented_control, semibold, status_icon_row,
    text_input,
};
use crate::views::catalogs;
use appdock_safety::SafetyMode;
use egui::{Label, RichText};
use lucide_icons::Icon;

pub fn render_settings_view(ui: &mut egui::Ui, state: &mut AppState, controller: &GuiController) {
    let pal = Palette::for_mode(state.theme);
    let lang = state.lang;

    ui.label(semibold(
        lang.pick("Settings", "Cài đặt"),
        22.0,
        pal.text_primary,
    ));
    ui.add_space(14.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
        let max_w = (ui.available_width() - 12.0).min(780.0);
        ui.set_max_width(max_w);

        // 1. Appearance & Language
        card(ui, pal, |ui| {
            ui.label(semibold(
                lang.pick("Appearance & Language", "Giao diện & Ngôn ngữ"),
                15.5,
                pal.text_primary,
            ));
            ui.add_space(12.0);

            ui.horizontal(|ui| {
                ui.add_sized(
                    [150.0, 34.0],
                    Label::new(semibold(
                        lang.pick("Appearance", "Chủ đề"),
                        14.0,
                        pal.text_muted,
                    )),
                );
                segmented_control(
                    ui,
                    pal,
                    &mut state.theme,
                    &[
                        (ThemeMode::Light, lang.pick("Light", "Sáng")),
                        (ThemeMode::Dark, lang.pick("Dark", "Tối")),
                    ],
                );
            });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.add_sized(
                    [150.0, 34.0],
                    Label::new(semibold(
                        lang.pick("Language", "Ngôn ngữ"),
                        14.0,
                        pal.text_muted,
                    )),
                );
                segmented_control(
                    ui,
                    pal,
                    &mut state.lang,
                    &[
                        (Language::English, "English"),
                        (Language::Vietnamese, "Tiếng Việt"),
                    ],
                );
            });
        });

        ui.add_space(14.0);

        // 2. Safety & Protection
        card(ui, pal, |ui| {
            ui.label(semibold(
                lang.pick("Safety & Protection", "An toàn & Bảo vệ"),
                15.5,
                pal.text_primary,
            ));
            ui.add_space(12.0);

            ui.horizontal(|ui| {
                ui.add_sized(
                    [150.0, 34.0],
                    Label::new(semibold(
                        lang.pick("Protection Mode", "Chế độ bảo vệ"),
                        14.0,
                        pal.text_muted,
                    )),
                );
                segmented_control(
                    ui,
                    pal,
                    &mut state.safety_mode,
                    &[
                        (SafetyMode::Safe, lang.pick("Safe Mode", "An toàn")),
                        (SafetyMode::Expert, lang.pick("Expert Mode", "Chuyên gia")),
                    ],
                );
            });

            ui.add_space(8.0);
            ui.add(
                Label::new(
                    RichText::new(lang.pick(
                        "Safe Mode prefers disabling system apps so they can be re-enabled anytime. Critical system components stay locked in all modes.",
                        "Chế độ An toàn ưu tiên tắt ứng dụng hệ thống để dễ bật lại. Các thành phần hệ thống thiết yếu luôn được khóa ở mọi chế độ.",
                    ))
                    .size(13.0)
                    .color(pal.text_muted),
                )
                .wrap(),
            );

            ui.add_space(8.0);
            ui.checkbox(
                &mut state.downgrade_system_uninstall_in_safe,
                RichText::new(lang.pick(
                    "In Safe Mode, convert system app removal to Disable automatically",
                    "Trong Chế độ An toàn, tự chuyển lệnh gỡ ứng dụng hệ thống sang Tắt (Disable)",
                ))
                .size(13.5),
            );
        });

        ui.add_space(14.0);

        // 3. Wireless Connection (exact 34px inputs + buttons, clear validation hints!)
        card(ui, pal, |ui| {
            ui.label(semibold(
                lang.pick("Wireless Connection", "Kết nối không dây (Wi-Fi)"),
                15.5,
                pal.text_primary,
            ));
            ui.add_space(4.0);
            ui.add(
                Label::new(
                    RichText::new(lang.pick(
                        "Connect to an Android phone over your local Wi-Fi network.",
                        "Kết nối với điện thoại Android trong cùng mạng Wi-Fi nội bộ.",
                    ))
                    .size(13.0)
                    .color(pal.text_muted),
                )
                .wrap(),
            );
            ui.add_space(10.0);

            ui.horizontal_wrapped(|ui| {
                text_input(
                    ui,
                    pal,
                    &mut state.wifi_connect_input,
                    "192.168.1.42:5555",
                    230.0,
                );
                if primary_icon_button(
                    ui,
                    pal,
                    Some(Icon::Wifi),
                    lang.pick("Connect", "Kết nối"),
                )
                .clicked()
                {
                    let ep = state.wifi_connect_input.trim().to_string();
                    if ep.is_empty() {
                        state.error_banner = Some(
                            lang.pick(
                                "Enter an IP:Port address (for example 192.168.1.42:5555).",
                                "Vui lòng nhập địa chỉ IP:Port (ví dụ 192.168.1.42:5555).",
                            )
                            .to_string(),
                        );
                    } else {
                        controller.send(UiCommand::ConnectWifi { endpoint: ep });
                    }
                }
            });

            ui.add_space(12.0);
            ui.label(semibold(
                lang.pick(
                    "Pair New Device (Android 11+)",
                    "Ghép đôi thiết bị mới (Android 11+)",
                ),
                13.5,
                pal.text_muted,
            ));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                text_input(
                    ui,
                    pal,
                    &mut state.wifi_pair_endpoint,
                    "192.168.1.42:37123",
                    210.0,
                );
                text_input(
                    ui,
                    pal,
                    &mut state.wifi_pair_code,
                    lang.pick("6-digit code", "Mã 6 số"),
                    130.0,
                );
                if secondary_icon_button(ui, pal, Some(Icon::Wifi), lang.pick("Pair", "Ghép đôi"))
                    .clicked()
                {
                    let ep = state.wifi_pair_endpoint.trim().to_string();
                    let code = state.wifi_pair_code.trim().to_string();
                    if ep.is_empty() || code.is_empty() {
                        state.error_banner = Some(
                            lang.pick(
                                "Enter both the pairing IP:Port and the 6-digit pairing code.",
                                "Vui lòng nhập cả địa chỉ IP:Port và mã ghép đôi 6 số.",
                            )
                            .to_string(),
                        );
                    } else {
                        controller.send(UiCommand::PairWireless { endpoint: ep, code });
                    }
                }
            });
        });

        ui.add_space(14.0);

        // 4. App Recognition Database
        catalogs::render_catalogs_section(ui, state, controller);

        ui.add_space(14.0);

        // 5. Collapsible Technical Diagnostics
        card(ui, pal, |ui| {
            egui::CollapsingHeader::new(semibold(
                lang.pick("Diagnostics & Connection Details", "Chẩn đoán & Chi tiết kết nối"),
                14.5,
                pal.text_primary,
            ))
            .show(ui, |ui| {
                ui.add_space(6.0);
                if let Some(ref srv) = state.server_info {
                    status_icon_row(
                        ui,
                        Icon::ShieldCheck,
                        pal.success,
                        &format!(
                            "ADB {} (v{}, {:?})",
                            srv.addr, srv.protocol_version, srv.ownership
                        ),
                        pal.text_primary,
                    );
                } else {
                    status_icon_row(
                        ui,
                        Icon::Smartphone,
                        pal.text_muted,
                        lang.pick("ADB not connected", "Chưa kết nối ADB"),
                        pal.text_muted,
                    );
                }

                if let (Some(ms), Some(rt)) = (state.last_scan_ms, state.last_scan_round_trips) {
                    ui.label(
                        RichText::new(format!(
                            "{}: {} apps · {} ms ({} ADB round-trip)",
                            lang.pick("Last scan", "Lần quét gần nhất"),
                            state.counts.total,
                            ms,
                            rt
                        ))
                        .size(13.0)
                        .color(pal.text_muted),
                    );
                }

                if let Some(ref dyn_snap) = state.dynamic_protections {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!(
                            "Active Home: {}  |  Active Keyboard: {}",
                            dyn_snap
                                .active_launcher
                                .as_ref()
                                .map_or("—", |p| p.as_str()),
                            dyn_snap.active_ime.as_ref().map_or("—", |p| p.as_str())
                        ))
                        .size(12.5)
                        .color(pal.text_muted),
                    );
                }

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{}: {} {} (LRU 50 MB / 1,000)",
                            lang.pick("Loaded app icons", "Icon ứng dụng đã tải"),
                            state.icon_textures.len(),
                            lang.pick("in memory", "trong bộ nhớ"),
                        ))
                        .size(12.5)
                        .color(pal.text_muted),
                    );
                    if secondary_icon_button(
                        ui,
                        pal,
                        Some(Icon::Trash2),
                        lang.pick("Clear Icon Cache", "Xóa cache icon"),
                    )
                    .clicked()
                    {
                        controller.send(UiCommand::ClearIconCache);
                    }
                });

                ui.add_space(4.0);
                ui.add(
                    Label::new(
                        RichText::new(lang.pick(
                            "AppDock connects as a pure-Rust ADB client and never kills or restarts an existing ADB server.",
                            "AppDock kết nối trực tiếp qua Pure-Rust ADB và không bao giờ tắt hay khởi động lại ADB server đang chạy.",
                        ))
                        .size(12.5)
                        .color(pal.text_muted),
                    )
                    .wrap(),
                );
            });
        });

        ui.add_space(20.0);
    });
}
