//! Clean Apple System Settings section for App Recognition Database (Catalogs).

use crate::backend::{GuiController, UiCommand};
use crate::i18n::Language;
use crate::state::AppState;
use crate::theme::Palette;
use crate::ui_kit::{card, pill_badge, primary_icon_button, secondary_icon_button, semibold};
use appdock_classify::{
    CatalogKind, OFFICIAL_UAD_NG_JSON_URL, UAD_NG_LICENSE_NOTICE_EN, UAD_NG_LICENSE_NOTICE_VI,
};
use egui::{CornerRadius, Label, Margin, RichText, Stroke};
use lucide_icons::Icon;

pub fn render_catalogs_section(
    ui: &mut egui::Ui,
    state: &mut AppState,
    controller: &GuiController,
) {
    let pal = Palette::for_mode(state.theme);
    let lang = state.lang;
    let has_external = state
        .installed_catalogs
        .iter()
        .any(|c| c.kind == CatalogKind::ExternalCommunityUadNg);

    card(ui, pal, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(semibold(
                lang.pick(
                    "App Recognition Database",
                    "Cơ sở dữ liệu nhận diện ứng dụng",
                ),
                15.5,
                pal.text_primary,
            ));
            if state.catalog_updating {
                ui.add(egui::Spinner::new().size(16.0).color(pal.accent));
                ui.label(
                    RichText::new(lang.pick("Updating...", "Đang cập nhật..."))
                        .size(13.0)
                        .color(pal.accent),
                );
            }
        });

        ui.add_space(4.0);
        ui.add(
            Label::new(
                RichText::new(lang.pick(
                    "Helps identify which apps are safe to disable. Built-in safety locks always take priority.",
                    "Giúp nhận diện ứng dụng nào có thể tắt an toàn. Lớp bảo vệ lõi luôn được ưu tiên cao nhất.",
                ))
                .size(13.0)
                .color(pal.text_muted),
            )
            .wrap(),
        );

        let cov = &state.coverage;
        if cov.total_packages > 0 {
            ui.add_space(10.0);
            let frac = (cov.classified_percent() / 100.0).clamp(0.0, 1.0) as f32;
            ui.label(semibold(
                format!(
                    "{:.1}% {} ({} / {})",
                    cov.classified_percent(),
                    lang.pick("recognized on this device", "đã nhận diện trên máy này"),
                    cov.classified_packages,
                    cov.total_packages
                ),
                13.5,
                pal.text_primary,
            ));
            ui.add_space(5.0);
            ui.add(
                egui::ProgressBar::new(frac)
                    .desired_height(7.0)
                    .fill(pal.accent)
                    .corner_radius(CornerRadius::same(4)),
            );
        }

        ui.add_space(12.0);

        for cat in &state.installed_catalogs {
            egui::Frame::new()
                .fill(pal.bg_surface)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let title = if cat.kind == CatalogKind::AppDockCleanRoom {
                            lang.pick(
                                "AppDock Built-in Database",
                                "Cơ sở dữ liệu mặc định AppDock",
                            )
                        } else {
                            lang.pick(
                                "Community Database (UAD-NG)",
                                "Cơ sở dữ liệu cộng đồng (UAD-NG)",
                            )
                        };
                        ui.label(semibold(title, 14.0, pal.text_primary));
                        pill_badge(
                            ui,
                            &format!("{} {}", cat.entry_count, lang.pick("apps", "ứng dụng")),
                            pal.accent,
                            pal.accent_soft,
                        );
                        if !cat.enabled {
                            pill_badge(
                                ui,
                                lang.pick("Off", "Đang tắt"),
                                pal.text_muted,
                                pal.bg_control,
                            );
                        }
                    });

                    if cat.kind == CatalogKind::ExternalCommunityUadNg {
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.add_enabled_ui(!state.catalog_updating, |ui| {
                                if primary_icon_button(
                                    ui,
                                    pal,
                                    Some(Icon::Download),
                                    lang.pick("Update", "Cập nhật"),
                                )
                                .clicked()
                                {
                                    controller.send(UiCommand::DownloadExternalUadFeed {
                                        url: OFFICIAL_UAD_NG_JSON_URL.to_string(),
                                        consent_acknowledged: true,
                                    });
                                }
                                if secondary_icon_button(
                                    ui,
                                    pal,
                                    Some(Icon::FolderOpen),
                                    lang.pick("Import File...", "Nhập tệp..."),
                                )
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

                            if cat.enabled {
                                if secondary_icon_button(
                                    ui,
                                    pal,
                                    Some(Icon::Ban),
                                    lang.pick("Disable", "Tạm tắt"),
                                )
                                .clicked()
                                {
                                    controller.send(UiCommand::SetExternalCatalogEnabled {
                                        enabled: false,
                                    });
                                }
                            } else if secondary_icon_button(
                                ui,
                                pal,
                                Some(Icon::Play),
                                lang.pick("Enable", "Bật lại"),
                            )
                            .clicked()
                            {
                                controller
                                    .send(UiCommand::SetExternalCatalogEnabled { enabled: true });
                            }

                            if cat.has_rollback
                                && secondary_icon_button(
                                    ui,
                                    pal,
                                    Some(Icon::RotateCcw),
                                    lang.pick("Rollback", "Bản trước"),
                                )
                                .clicked()
                            {
                                controller.send(UiCommand::RollbackExternalCatalog);
                            }

                            if secondary_icon_button(
                                ui,
                                pal,
                                Some(Icon::Trash2),
                                lang.pick("Remove", "Xóa"),
                            )
                            .clicked()
                            {
                                controller.send(UiCommand::ClearExternalUadFeed);
                            }
                        });
                    }
                });
            ui.add_space(8.0);
        }

        // Only expand the full first-time GPL-3.0 consent & install block when UAD-NG is NOT installed yet
        if !has_external {
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(10.0);

            ui.label(semibold(
                lang.pick(
                    "Optional Community Database (UAD-NG)",
                    "Cơ sở dữ liệu cộng đồng tùy chọn (UAD-NG)",
                ),
                14.0,
                pal.text_primary,
            ));
            ui.add_space(4.0);
            ui.add(
                Label::new(
                    RichText::new(match lang {
                        Language::English => UAD_NG_LICENSE_NOTICE_EN,
                        Language::Vietnamese => UAD_NG_LICENSE_NOTICE_VI,
                    })
                    .size(12.5)
                    .color(pal.text_muted),
                )
                .wrap(),
            );
            ui.add_space(6.0);
            ui.checkbox(
                &mut state.external_license_ack,
                RichText::new(lang.pick(
                    "I accept the GPL-3.0 license and consent to load UAD-NG data locally",
                    "Tôi đồng ý giấy phép GPL-3.0 để tải/nạp dữ liệu UAD-NG cục bộ",
                ))
                .size(13.0),
            );
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add_enabled_ui(
                    state.external_license_ack && !state.catalog_updating,
                    |ui| {
                        if primary_icon_button(
                            ui,
                            pal,
                            Some(Icon::Download),
                            lang.pick("Download Latest", "Tải bản mới nhất"),
                        )
                        .clicked()
                        {
                            controller.send(UiCommand::DownloadExternalUadFeed {
                                url: OFFICIAL_UAD_NG_JSON_URL.to_string(),
                                consent_acknowledged: true,
                            });
                        }
                        if secondary_icon_button(
                            ui,
                            pal,
                            Some(Icon::FolderOpen),
                            lang.pick("Import Local JSON...", "Nhập tệp JSON..."),
                        )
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
                    },
                );
            });
        }

        ui.add_space(8.0);
        egui::CollapsingHeader::new(semibold(
            lang.pick("License & Coverage Details", "Chi tiết giấy phép & độ phủ"),
            13.0,
            pal.text_muted,
        ))
        .show(ui, |ui| {
            if cov.total_packages > 0 {
                ui.label(
                    RichText::new(format!(
                        "{}: {} · {}: {} · {}: {} · {}: {} · {}: {} · {}: {}",
                        lang.pick("Safe to Clean", "Nên dọn"),
                        cov.recommended,
                        lang.pick("Optional", "Tùy chọn"),
                        cov.optional,
                        lang.pick("Advanced", "Nâng cao"),
                        cov.advanced,
                        lang.pick("Expert", "Chuyên sâu"),
                        cov.expert,
                        lang.pick("Protected", "Hệ thống lõi"),
                        cov.unsafe_tier,
                        lang.pick("Unknown", "Chưa rõ"),
                        cov.unknown_packages,
                    ))
                    .size(12.5)
                    .color(pal.text_muted),
                );
                ui.add_space(4.0);
            }
            for cat in &state.installed_catalogs {
                let sig_lbl = match lang {
                    Language::English => cat.signature_status.label_en(),
                    Language::Vietnamese => cat.signature_status.label_vi(),
                };
                ui.add(
                    Label::new(
                        RichText::new(format!(
                            "{} ({}) · {} · {} · SHA-256: {}",
                            cat.display_name,
                            cat.version,
                            cat.license,
                            sig_lbl,
                            &cat.sha256[..16.min(cat.sha256.len())]
                        ))
                        .size(12.0)
                        .color(pal.text_muted),
                    )
                    .wrap(),
                );
            }
        });
    });
}
