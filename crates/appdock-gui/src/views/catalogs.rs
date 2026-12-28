//! Catalog Management view:
//! - Installed catalogs (AppDock Clean-Room Apache-2.0 & isolated External UAD-NG GPL-3.0)
//! - Local offline import & optional user-consented HTTPS download
//! - Version, source, license, provenance, SHA-256 checksum & signature transparency
//! - Enable/Disable toggle & 1-click Rollback to previous known-good version
//! - Live device coverage statistics (6-tier breakdown, catalog match rate, OEM match rate)
//! - Active classification conflicts & clear separation of Catalog vs Safety Engine protection

use crate::backend::{GuiController, UiCommand};
use crate::i18n::Language;
use crate::state::AppState;
use crate::theme::{Palette, ThemeMode, tier_color};
use appdock_classify::{
    CatalogKind, ClassificationTier, OFFICIAL_UAD_NG_JSON_URL, UAD_NG_LICENSE_NOTICE_EN,
    UAD_NG_LICENSE_NOTICE_VI,
};
use egui::{Color32, RichText};

pub fn render_catalogs_view(ui: &mut egui::Ui, state: &mut AppState, controller: &GuiController) {
    let pal = Palette::for_mode(state.theme);
    let dark = state.theme == ThemeMode::Dark;
    let lang = state.lang;

    ui.horizontal_wrapped(|ui| {
        ui.heading(lang.pick(
            "Classification Catalogs & Coverage",
            "Quản lý Catalog Phân loại & Độ phủ",
        ));
        if state.catalog_updating {
            ui.spinner();
            ui.label(
                RichText::new(lang.pick(
                    "Downloading & verifying catalog...",
                    "Đang tải & xác thực catalog...",
                ))
                .color(pal.accent),
            );
        }
    });

    ui.label(
        RichText::new(lang.pick(
            "Safety Engine protections (Hard Blocklist + Live Dynamic Probes) ALWAYS override catalog recommendations. Importing or updating catalogs performs ZERO device mutations.",
            "Bảo vệ của Safety Engine (Chặn cứng + Bảo vệ động trực tiếp) LUÔN ưu tiên cao hơn khuyến nghị trong catalog. Nhập/cập nhật catalog KHÔNG thực hiện bất kỳ thao tác thay đổi nào trên điện thoại.",
        ))
        .small()
        .color(pal.text_muted),
    );
    ui.add_space(8.0);

    egui::ScrollArea::vertical().show(ui, |ui| {
        // 1. Live Coverage Summary Card
        let cov = &state.coverage;
        egui::Frame::new()
            .fill(pal.bg_card)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .corner_radius(6)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.label(
                    RichText::new(lang.pick(
                        "Live Device Classification Coverage",
                        "Thống kê độ phủ phân loại trên thiết bị đang kết nối",
                    ))
                    .strong(),
                );
                if cov.total_packages == 0 {
                    ui.label(
                        RichText::new(lang.pick(
                            "Connect a device to inspect live package coverage.",
                            "Kết nối thiết bị để xem thống kê độ phủ thực tế.",
                        ))
                        .small()
                        .color(pal.text_muted),
                    );
                } else {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        metric_box(
                            ui,
                            pal,
                            lang.pick("Classified", "Đã phân loại"),
                            &format!(
                                "{}/{} ({:.1}%)",
                                cov.classified_packages,
                                cov.total_packages,
                                cov.classified_percent()
                            ),
                            pal.accent,
                        );
                        metric_box(
                            ui,
                            pal,
                            lang.pick("Unknown (Not Safe)", "Chưa rõ (Không mặc định an toàn)"),
                            &format!(
                                "{} ({:.1}%)",
                                cov.unknown_packages,
                                100.0 - cov.classified_percent()
                            ),
                            pal.text_muted,
                        );
                        metric_box(
                            ui,
                            pal,
                            lang.pick("Safety Engine Locked", "Khóa bởi Safety Engine"),
                            &format!(
                                "{} ({} HB + {} Dyn)",
                                cov.safety_locked_packages,
                                cov.hard_blocklist_count,
                                cov.dynamic_protection_count
                            ),
                            pal.danger,
                        );
                        metric_box(
                            ui,
                            pal,
                            lang.pick("Catalog Match", "Khớp Catalog"),
                            &format!(
                                "{}/{} ({:.1}%)",
                                cov.catalog_match_count(),
                                cov.total_packages,
                                cov.catalog_match_percent()
                            ),
                            pal.success,
                        );
                        metric_box(
                            ui,
                            pal,
                            lang.pick("OEM Match", "Khớp gói hãng (OEM)"),
                            &format!(
                                "{}/{} ({:.1}%)",
                                cov.oem_packages_classified,
                                cov.oem_packages_total,
                                cov.oem_match_percent()
                            ),
                            Color32::from_rgb(251, 191, 36),
                        );
                        metric_box(
                            ui,
                            pal,
                            lang.pick("Rule Conflicts Resolved", "Xung đột đã phân giải"),
                            &cov.conflict_count.to_string(),
                            pal.warning,
                        );
                    });

                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(lang.pick("6-Tier Breakdown:", "Phân bố 6 cấp độ:"))
                                .small()
                                .strong()
                                .color(pal.text_muted),
                        );
                        let tiers = [
                            (ClassificationTier::Recommended, cov.recommended),
                            (ClassificationTier::Optional, cov.optional),
                            (ClassificationTier::Advanced, cov.advanced),
                            (ClassificationTier::Expert, cov.expert),
                            (ClassificationTier::Unsafe, cov.unsafe_tier),
                            (ClassificationTier::Unknown, cov.unknown_packages),
                        ];
                        for (tier, cnt) in tiers {
                            let lbl = match lang {
                                Language::English => tier.as_en(),
                                Language::Vietnamese => tier.as_vi(),
                            };
                            ui.label(
                                RichText::new(format!("{lbl}: {cnt}"))
                                    .small()
                                    .strong()
                                    .color(tier_color(tier, dark)),
                            );
                            ui.separator();
                        }
                    });
                }
            });

        ui.add_space(10.0);

        // 2. Installed Catalogs (Clean-Room + Isolated External)
        egui::Frame::new()
            .fill(pal.bg_card)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .corner_radius(6)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.label(
                    RichText::new(lang.pick("Installed Catalogs", "Các Catalog đã cài đặt"))
                        .strong(),
                );
                ui.add_space(6.0);

                for cat in &state.installed_catalogs {
                    egui::Frame::new()
                        .fill(pal.bg_surface)
                        .stroke(egui::Stroke::new(1.0, pal.border))
                        .corner_radius(6)
                        .inner_margin(10)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(&cat.display_name)
                                        .strong()
                                        .color(pal.text_primary),
                                );
                                let ver_display = if cat.version.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                                    format!("v{}", cat.version)
                                } else {
                                    cat.version.clone()
                                };
                                ui.label(
                                    RichText::new(ver_display)
                                        .small()
                                        .color(pal.accent),
                                );
                                ui.label(
                                    RichText::new(format!("[{}]", cat.license))
                                        .small()
                                        .color(if cat.license == "Apache-2.0" {
                                            pal.success
                                        } else {
                                            pal.warning
                                        }),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{} {}",
                                        cat.entry_count,
                                        lang.pick("rules", "luật")
                                    ))
                                    .small()
                                    .color(pal.text_muted),
                                );
                                if !cat.enabled {
                                    ui.label(
                                        RichText::new(lang.pick("DISABLED", "ĐANG TẮT"))
                                            .small()
                                            .strong()
                                            .color(pal.text_muted),
                                    );
                                }
                            });

                            let sig_lbl = match lang {
                                Language::English => cat.signature_status.label_en(),
                                Language::Vietnamese => cat.signature_status.label_vi(),
                            };
                            ui.label(
                                RichText::new(format!(
                                    "{}: {sig_lbl}  |  SHA-256: {}",
                                    lang.pick("Integrity", "Toàn vẹn"),
                                    &cat.sha256[..16.min(cat.sha256.len())]
                                ))
                                .small()
                                .color(pal.text_muted),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "{}: {}  ({:?})",
                                    lang.pick("Provenance", "Nguồn gốc"),
                                    cat.provenance_url,
                                    cat.source_origin
                                ))
                                .small()
                                .color(pal.text_muted),
                            );

                            if cat.kind == CatalogKind::ExternalCommunityUadNg {
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    if cat.enabled {
                                        if ui
                                            .small_button(lang.pick("Disable", "Tạm tắt"))
                                            .clicked()
                                        {
                                            controller.send(UiCommand::SetExternalCatalogEnabled {
                                                enabled: false,
                                            });
                                        }
                                    } else if ui
                                        .small_button(lang.pick("Enable", "Bật lại"))
                                        .clicked()
                                    {
                                        controller.send(UiCommand::SetExternalCatalogEnabled {
                                            enabled: true,
                                        });
                                    }

                                    ui.add_enabled_ui(cat.has_rollback, |ui| {
                                        let rb_lbl = match &cat.previous_version {
                                            Some(pv) => format!(
                                                "{} ({pv})",
                                                lang.pick("Rollback", "Khôi phục bản cũ")
                                            ),
                                            None => lang.pick("Rollback", "Khôi phục bản cũ").into(),
                                        };
                                        if ui.small_button(rb_lbl).clicked() {
                                            controller.send(UiCommand::RollbackExternalCatalog);
                                        }
                                    });

                                    if ui
                                        .small_button(lang.pick("Remove", "Xóa nguồn ngoài"))
                                        .clicked()
                                    {
                                        controller.send(UiCommand::ClearExternalUadFeed);
                                    }
                                });
                            }
                        });
                    ui.add_space(6.0);
                }
            });

        ui.add_space(10.0);

        // 3. Optional External Community Catalog (UAD-NG GPL-3.0) — Import or Download
        egui::Frame::new()
            .fill(pal.bg_card)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .corner_radius(6)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.label(
                    RichText::new(lang.pick(
                        "External Community Catalog (UAD-NG · Optional · Isolated Storage)",
                        "Danh mục Cộng đồng Ngoài (UAD-NG · Tùy chọn · Lưu tách biệt)",
                    ))
                    .strong(),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(match lang {
                        Language::English => UAD_NG_LICENSE_NOTICE_EN,
                        Language::Vietnamese => UAD_NG_LICENSE_NOTICE_VI,
                    })
                    .small()
                    .color(pal.text_muted),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "{}: {OFFICIAL_UAD_NG_JSON_URL}",
                        lang.pick("Upstream HTTPS source", "Nguồn HTTPS gốc")
                    ))
                    .small()
                    .monospace()
                    .color(pal.text_muted),
                );
                ui.label(
                    RichText::new(lang.pick(
                        "Integrity note: Upstream UAD-NG does not publish Ed25519 signatures. Downloads are verified via HTTPS TLS, 8 MiB size cap, SHA-256 digest, and strict JSON schema validation.",
                        "Lưu ý toàn vẹn: Nguồn UAD-NG không cung cấp chữ ký Ed25519. Tệp tải về được kiểm tra qua HTTPS TLS, giới hạn 8 MiB, mã băm SHA-256 và kiểm tra cấu trúc JSON chặt chẽ.",
                    ))
                    .small()
                    .color(pal.warning),
                );

                ui.add_space(6.0);
                ui.checkbox(
                    &mut state.external_license_ack,
                    lang.pick(
                        "I acknowledge the GPL-3.0 license and consent to load/download external UAD-NG data locally (Safety Engine rules remain enforced)",
                        "Tôi hiểu rõ giấy phép GPL-3.0 và đồng ý nạp/tải dữ liệu UAD-NG cục bộ (các quy tắc Safety Engine vẫn luôn được áp dụng)",
                    ),
                );

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.add_enabled_ui(
                        state.external_license_ack && !state.catalog_updating,
                        |ui| {
                            if ui
                                .button(lang.pick(
                                    "Import Local uad_lists.json (Offline)...",
                                    "Nhập tệp uad_lists.json cục bộ (Offline)...",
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
                            if ui
                                .button(lang.pick(
                                    "Download Latest UAD-NG (HTTPS)",
                                    "Tải bản UAD-NG mới nhất (HTTPS)",
                                ))
                                .clicked()
                            {
                                controller.send(UiCommand::DownloadExternalUadFeed {
                                    url: OFFICIAL_UAD_NG_JSON_URL.to_string(),
                                    consent_acknowledged: true,
                                });
                            }
                        },
                    );
                });
            });

        ui.add_space(10.0);

        // 4. Conflict Resolution Transparency List
        let conflict_rows: Vec<_> = state
            .rows
            .iter()
            .filter(|r| !r.classification.conflicts.is_empty())
            .collect();
        egui::Frame::new()
            .fill(pal.bg_card)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .corner_radius(6)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} ({})",
                        lang.pick(
                            "Cross-Layer Classification Conflicts (Safety & Conservative Wins)",
                            "Xung đột phân loại giữa các tầng (Ưu tiên An toàn & Bảo thủ)"
                        ),
                        conflict_rows.len()
                    ))
                    .strong(),
                );
                if conflict_rows.is_empty() {
                    ui.label(
                        RichText::new(lang.pick(
                            "No conflicts between active catalogs and Safety Engine on the current package list.",
                            "Không có xung đột giữa các catalog đang bật và Safety Engine trên danh sách gói hiện tại.",
                        ))
                        .small()
                        .color(pal.text_muted),
                    );
                } else {
                    for row in conflict_rows.iter().take(40) {
                        for c in &row.classification.conflicts {
                            let res_txt = match lang {
                                Language::English => &c.resolution_en,
                                Language::Vietnamese => &c.resolution_vi,
                            };
                            ui.label(
                                RichText::new(format!(
                                    "• {} — {:?} ({}) overrode {:?} ({}) — {res_txt}",
                                    row.package.package_id.as_str(),
                                    c.winner_tier,
                                    c.winner_source,
                                    c.overridden_tier,
                                    c.overridden_source
                                ))
                                .small()
                                .color(pal.warning),
                            );
                        }
                    }
                }
            });
    });
}

fn metric_box(ui: &mut egui::Ui, pal: Palette, label: &str, value: &str, color: Color32) {
    egui::Frame::new()
        .fill(pal.bg_surface)
        .stroke(egui::Stroke::new(1.0, pal.border))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(label).small().color(pal.text_muted));
                ui.label(RichText::new(value).strong().color(color));
            });
        });
}
