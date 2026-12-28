//! Unified Apple-clean Apps workspace:
//! - Exact 34px uniform height across Segmented Control, Search input, and Filters button
//! - Sleek 22px pill badges and official Lucide vector icons
//! - Full-row clickable virtualized table (zero dead void at 1920px, zero overlap at 960px)
//! - Dead-center loading and empty states
//! - Non-clipping Right Inspector (reserves scrollbar gutter!)

use crate::backend::{GuiController, UiCommand, single_action_request};
use crate::i18n::Language;
use crate::state::{AppState, CategoryFilter, SortColumn, tier_filter_index};
use crate::theme::{Palette, ThemeMode, tier_pill_colors};
use crate::ui_kit::{
    CONTROL_H, app_icon, danger_icon_button, humanize_package_id, icon_text, lock_badge,
    pill_badge, primary_icon_button, search_input, secondary_icon_button, segmented_control,
    semibold, sort_header_button, split_summary_urls, tier_plain_label, toggle_icon_button,
};
use appdock_android::{PackageInstallState, PackageOrigin};
use appdock_classify::ClassificationTier;
use appdock_core::ApkExportFormat;
use appdock_safety::PackageAction;
use egui::{CornerRadius, Label, Margin, RichText, Stroke, Vec2};
use egui_extras::{Column, TableBuilder};
use lucide_icons::Icon;

pub fn render_packages_view(ui: &mut egui::Ui, state: &mut AppState, controller: &GuiController) {
    let pal = Palette::for_mode(state.theme);
    let dark = state.theme == ThemeMode::Dark;
    let lang = state.lang;

    // 1. Page Header Row (responsive subtitle avoids overlap on narrow windows)
    let narrow_central = ui.available_width() < 580.0;
    ui.horizontal(|ui| {
        ui.label(semibold(
            lang.pick("Apps", "Ứng dụng"),
            22.0,
            pal.text_primary,
        ));
        ui.add_space(6.0);
        let subtitle = if narrow_central {
            format!("{} {}", state.counts.total, lang.pick("apps", "ứng dụng"))
        } else {
            format!(
                "{} {} · {} {} · {} {}",
                state.counts.total,
                lang.pick("total", "tổng"),
                state.counts.user,
                lang.pick("user", "người dùng"),
                state.counts.system + state.counts.updated_system,
                lang.pick("system", "hệ thống"),
            )
        };
        ui.label(RichText::new(subtitle).size(13.5).color(pal.text_muted));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (info_ic, info_lbl) = if state.inspector_open {
                (Icon::PanelRightClose, lang.pick("Hide Info", "Ẩn chi tiết"))
            } else {
                (Icon::PanelRightOpen, lang.pick("Show Info", "Xem chi tiết"))
            };
            if secondary_icon_button(ui, pal, Some(info_ic), info_lbl).clicked() {
                state.inspector_open = !state.inspector_open;
            }

            let can_snap = state.active_device.is_some() && !state.loading_packages;
            ui.add_enabled_ui(can_snap, |ui| {
                if secondary_icon_button(
                    ui,
                    pal,
                    Some(Icon::Bookmark),
                    lang.pick("Save State", "Lưu trạng thái"),
                )
                .on_hover_text(lang.pick(
                    "Save which apps are enabled or removed (does not back up app data).",
                    "Lưu danh sách trạng thái bật/tắt/gỡ ứng dụng (không sao lưu dữ liệu trong app).",
                ))
                .clicked()
                {
                    controller.send(UiCommand::CaptureSnapshot {
                        label: "Saved state".to_string(),
                    });
                }
            });
        });
    });

    ui.add_space(12.0);

    // 2. Unified Search + Apple Segmented Control Row (EXACT 34px height across every element!)
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;

        let safe_cnt = state.safe_to_clean_count();
        let safe_lbl = if safe_cnt > 0 {
            format!("{} ({safe_cnt})", lang.pick("Safe to Clean", "Nên dọn"))
        } else {
            lang.pick("Safe to Clean", "Nên dọn").to_string()
        };

        let mut seg_val = match state.category_filter {
            CategoryFilter::UpdatedSystem | CategoryFilter::UninstalledForUser => {
                CategoryFilter::All
            }
            other => other,
        };
        let options: &[(CategoryFilter, &str)] = &[
            (CategoryFilter::All, lang.pick("All", "Tất cả")),
            (CategoryFilter::SafeToClean, safe_lbl.as_str()),
            (CategoryFilter::User, lang.pick("User", "Người dùng")),
            (CategoryFilter::System, lang.pick("System", "Hệ thống")),
            (CategoryFilter::Disabled, lang.pick("Disabled", "Đã tắt")),
        ];
        if segmented_control(ui, pal, &mut seg_val, options) {
            state.category_filter = seg_val;
            state.filter_dirty = true;
        }

        // Uniform 34px rounded Search box with Lucide Search + Clear icons
        let search_w = ui.available_width().clamp(180.0, 260.0);
        if search_input(
            ui,
            pal,
            &mut state.search_query,
            lang.pick("Search apps...", "Tìm ứng dụng..."),
            search_w,
        ) {
            state.filter_dirty = true;
        }

        // Uniform 34px Filters toggle button with Lucide SlidersHorizontal icon
        if toggle_icon_button(
            ui,
            pal,
            state.show_advanced_filters,
            Some(Icon::SlidersHorizontal),
            lang.pick("Filters", "Bộ lọc"),
        )
        .clicked()
        {
            state.show_advanced_filters = !state.show_advanced_filters;
        }

        // Helpful 1-click select button when browsing "Safe to Clean"
        if state.category_filter == CategoryFilter::SafeToClean
            && safe_cnt > 0
            && primary_icon_button(
                ui,
                pal,
                Some(Icon::Check),
                lang.pick("Select All Safe", "Chọn tất cả mục an toàn"),
            )
            .clicked()
        {
            for &idx in &state.filtered_indices {
                let r = &state.rows[idx];
                if !r.classification.safety_locked
                    && r.classification.tier == ClassificationTier::Recommended
                    && r.package.state == PackageInstallState::Enabled
                {
                    state.selected_packages.insert(r.package.package_id.clone());
                }
            }
        }
    });

    // Optional collapsible Advanced Tier Filters (toggling ANY checkbox always works!)
    if state.show_advanced_filters {
        ui.add_space(6.0);
        egui::Frame::new()
            .fill(pal.bg_card)
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(semibold(
                        lang.pick("Safety Levels:", "Mức độ an toàn:"),
                        12.5,
                        pal.text_muted,
                    ));
                    for tier in ClassificationTier::ALL {
                        let idx = tier_filter_index(tier);
                        let (fg, _) = tier_pill_colors(tier, dark);
                        let lbl = tier_plain_label(tier, lang);
                        if ui
                            .checkbox(
                                &mut state.tier_filters[idx],
                                RichText::new(lbl).size(13.0).color(fg),
                            )
                            .changed()
                        {
                            // Ensure checkboxes always respond even if user was in SafeToClean tab!
                            if state.category_filter == CategoryFilter::SafeToClean {
                                state.category_filter = CategoryFilter::All;
                            }
                            state.filter_dirty = true;
                        }
                    }
                    ui.separator();
                    let show_removed = state.category_filter == CategoryFilter::UninstalledForUser;
                    if ui
                        .selectable_label(
                            show_removed,
                            RichText::new(format!(
                                "{} ({})",
                                lang.pick("Removed", "Đã gỡ"),
                                state.counts.uninstalled_for_user
                            ))
                            .size(13.0),
                        )
                        .clicked()
                    {
                        state.category_filter = if show_removed {
                            CategoryFilter::All
                        } else {
                            CategoryFilter::UninstalledForUser
                        };
                        state.filter_dirty = true;
                    }
                });
            });
    }

    ui.add_space(10.0);

    // 3. Dead-Center Loading & Empty States (centered BOTH horizontally and vertically!)
    if state.loading_packages {
        let avail_h = ui.available_height();
        ui.vertical_centered(|ui| {
            ui.add_space(((avail_h - 68.0) * 0.42).max(24.0));
            ui.add(egui::Spinner::new().size(28.0).color(pal.accent));
            ui.add_space(10.0);
            ui.label(
                RichText::new(lang.pick(
                    "Loading apps from device...",
                    "Đang tải danh sách ứng dụng...",
                ))
                .size(14.5)
                .color(pal.text_muted),
            );
        });
        return;
    }

    if state.active_device.is_none() {
        let avail_h = ui.available_height();
        ui.vertical_centered(|ui| {
            ui.add_space(((avail_h - 110.0) * 0.42).max(24.0));
            ui.label(icon_text(Icon::Smartphone, 36.0, pal.text_muted));
            ui.add_space(10.0);
            ui.label(semibold(
                lang.pick("Connect an Android Device", "Kết nối điện thoại Android"),
                18.0,
                pal.text_primary,
            ));
            ui.add_space(6.0);
            ui.add(
                Label::new(
                    RichText::new(lang.pick(
                        "Plug in via USB with USB Debugging enabled, or connect over Wi-Fi in Settings.",
                        "Cắm cáp USB (đã bật Gỡ lỗi USB) hoặc kết nối qua Wi-Fi trong mục Cài đặt.",
                    ))
                    .size(14.0)
                    .color(pal.text_muted),
                )
                .wrap(),
            );
        });
        return;
    }

    state.ensure_filtered();
    let visible_len = state.filtered_indices.len();
    let has_selection = !state.selected_packages.is_empty();

    let mut clicked_sort: Option<SortColumn> = None;
    let mut newly_focused: Option<appdock_android::PackageId> = None;
    let mut icons_to_request: Vec<(appdock_android::PackageId, String)> = Vec::new();

    // 4. Smart Contextual Bottom Selection Bar (only shows actions applicable to selected apps!)
    if has_selection {
        let mut has_enabled = false;
        let mut has_disabled = false;
        let mut has_restorable_sys = false;
        for r in &state.rows {
            if state.selected_packages.contains(&r.package.package_id) {
                match r.package.state {
                    PackageInstallState::Enabled => has_enabled = true,
                    PackageInstallState::Disabled => has_disabled = true,
                    PackageInstallState::UninstalledForUser => {
                        if r.package.origin != PackageOrigin::User {
                            has_restorable_sys = true;
                        }
                    }
                }
            }
        }
        let has_removable = has_enabled || has_disabled;
        let action_btn_count = usize::from(has_enabled)
            + usize::from(has_removable)
            + usize::from(has_disabled)
            + usize::from(has_restorable_sys);

        egui::Panel::bottom("selection_action_bar")
            .frame(egui::Frame::NONE.inner_margin(Margin {
                left: 0,
                right: 0,
                top: 10,
                bottom: 0,
            }))
            .show_separator_line(false)
            .show(ui, |ui| {
                egui::Frame::new()
                    .fill(pal.bg_card)
                    .stroke(Stroke::new(1.0, pal.accent.gamma_multiply(0.45)))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(14, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let busy = state.batch_running || state.dry_run_loading;
                        let min_single_row_w = if action_btn_count <= 2 { 440.0 } else { 640.0 };
                        let single_row = ui.available_width() >= min_single_row_w;

                        if single_row {
                            ui.allocate_ui_with_layout(
                                Vec2::new(ui.available_width(), CONTROL_H),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    ui.label(semibold(
                                        format!(
                                            "{} {}",
                                            state.selected_packages.len(),
                                            lang.pick("selected", "đã chọn")
                                        ),
                                        14.0,
                                        pal.accent,
                                    ));
                                    if secondary_icon_button(
                                        ui,
                                        pal,
                                        Some(Icon::X),
                                        lang.pick("Clear", "Bỏ chọn"),
                                    )
                                    .clicked()
                                    {
                                        state.selected_packages.clear();
                                    }

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = 8.0;
                                            ui.add_enabled_ui(!busy, |ui| {
                                                if has_removable
                                                    && danger_icon_button(
                                                        ui,
                                                        pal,
                                                        Some(Icon::Trash2),
                                                        lang.pick("Remove", "Gỡ bỏ"),
                                                    )
                                                    .clicked()
                                                {
                                                    trigger_batch_dry_run(
                                                        state,
                                                        controller,
                                                        PackageAction::UninstallForUser {
                                                            keep_data: false,
                                                        },
                                                    );
                                                }
                                                if has_enabled
                                                    && primary_icon_button(
                                                        ui,
                                                        pal,
                                                        Some(Icon::Ban),
                                                        lang.pick("Disable", "Tắt"),
                                                    )
                                                    .clicked()
                                                {
                                                    trigger_batch_dry_run(
                                                        state,
                                                        controller,
                                                        PackageAction::Disable,
                                                    );
                                                }
                                                if has_disabled
                                                    && secondary_icon_button(
                                                        ui,
                                                        pal,
                                                        Some(Icon::Play),
                                                        lang.pick("Enable", "Bật lại"),
                                                    )
                                                    .clicked()
                                                {
                                                    trigger_batch_dry_run(
                                                        state,
                                                        controller,
                                                        PackageAction::Enable,
                                                    );
                                                }
                                                if has_restorable_sys
                                                    && secondary_icon_button(
                                                        ui,
                                                        pal,
                                                        Some(Icon::RotateCcw),
                                                        lang.pick("Restore", "Khôi phục"),
                                                    )
                                                    .clicked()
                                                {
                                                    trigger_batch_dry_run(
                                                        state,
                                                        controller,
                                                        PackageAction::RestoreExisting,
                                                    );
                                                }
                                            });
                                        },
                                    );
                                },
                            );
                        } else {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 8.0;
                                ui.allocate_ui_with_layout(
                                    Vec2::new(ui.available_width(), CONTROL_H),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        ui.label(semibold(
                                            format!(
                                                "{} {}",
                                                state.selected_packages.len(),
                                                lang.pick("selected", "đã chọn")
                                            ),
                                            14.0,
                                            pal.accent,
                                        ));
                                        if secondary_icon_button(
                                            ui,
                                            pal,
                                            Some(Icon::X),
                                            lang.pick("Clear", "Bỏ chọn"),
                                        )
                                        .clicked()
                                        {
                                            state.selected_packages.clear();
                                        }
                                    },
                                );
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                                    ui.add_enabled_ui(!busy, |ui| {
                                        if has_enabled
                                            && primary_icon_button(
                                                ui,
                                                pal,
                                                Some(Icon::Ban),
                                                lang.pick("Disable", "Tắt"),
                                            )
                                            .clicked()
                                        {
                                            trigger_batch_dry_run(
                                                state,
                                                controller,
                                                PackageAction::Disable,
                                            );
                                        }
                                        if has_removable
                                            && danger_icon_button(
                                                ui,
                                                pal,
                                                Some(Icon::Trash2),
                                                lang.pick("Remove", "Gỡ bỏ"),
                                            )
                                            .clicked()
                                        {
                                            trigger_batch_dry_run(
                                                state,
                                                controller,
                                                PackageAction::UninstallForUser {
                                                    keep_data: false,
                                                },
                                            );
                                        }
                                        if has_disabled
                                            && secondary_icon_button(
                                                ui,
                                                pal,
                                                Some(Icon::Play),
                                                lang.pick("Enable", "Bật lại"),
                                            )
                                            .clicked()
                                        {
                                            trigger_batch_dry_run(
                                                state,
                                                controller,
                                                PackageAction::Enable,
                                            );
                                        }
                                        if has_restorable_sys
                                            && secondary_icon_button(
                                                ui,
                                                pal,
                                                Some(Icon::RotateCcw),
                                                lang.pick("Restore", "Khôi phục"),
                                            )
                                            .clicked()
                                        {
                                            trigger_batch_dry_run(
                                                state,
                                                controller,
                                                PackageAction::RestoreExisting,
                                            );
                                        }
                                    });
                                });
                            });
                        }
                    });
            });
    }

    // 5. Full-Width Responsive Virtualized App List (strictly fits remaining space above Selection Bar)
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ui, |ui| {
            let header_h = 34.0;
            // TableBuilder's min/max scroll height applies ONLY to `.body(...)`, excluding header,
            // header spacing, and outer card frame padding/stroke.
            let table_chrome_h = header_h + ui.spacing().item_spacing.y + 12.0;
            let table_body_h = (ui.available_height() - table_chrome_h).max(120.0);

            egui::Frame::new()
                .fill(pal.bg_card)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::symmetric(0, 4))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    TableBuilder::new(ui)
                        .striped(true)
                        .resizable(false)
                        .sense(egui::Sense::click())
                        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                        .min_scrolled_height(table_body_h)
                        .max_scroll_height(table_body_h)
                        .column(Column::exact(44.0).clip(true))
                        .column(Column::remainder().at_least(160.0).clip(true))
                        .column(Column::exact(92.0).clip(true))
                        .column(Column::exact(126.0).clip(true))
                        .header(header_h, |mut header| {
                            header.col(|ui| {
                                ui.add_space(4.0);
                            });
                            header.col(|ui| {
                                if sort_header_button(
                                    ui,
                                    pal,
                                    lang.pick("App", "Ứng dụng"),
                                    state.sort_col == SortColumn::PackageId,
                                    state.sort_asc,
                                )
                                .clicked()
                                {
                                    clicked_sort = Some(SortColumn::PackageId);
                                }
                            });
                            header.col(|ui| {
                                if sort_header_button(
                                    ui,
                                    pal,
                                    lang.pick("Status", "Trạng thái"),
                                    state.sort_col == SortColumn::State,
                                    state.sort_asc,
                                )
                                .clicked()
                                {
                                    clicked_sort = Some(SortColumn::State);
                                }
                            });
                            header.col(|ui| {
                                if sort_header_button(
                                    ui,
                                    pal,
                                    lang.pick("Safety", "Đánh giá"),
                                    state.sort_col == SortColumn::Tier,
                                    state.sort_asc,
                                )
                                .clicked()
                                {
                                    clicked_sort = Some(SortColumn::Tier);
                                }
                            });
                        })
                        .body(|body| {
                            body.rows(52.0, visible_len, |mut row| {
                                let visible_idx = row.index();
                                let row_idx = state.filtered_indices[visible_idx];
                                let item = &state.rows[row_idx];
                                let pid = &item.package.package_id;
                                let locked = item.classification.safety_locked;
                                let is_focused = state.focused_package.as_ref() == Some(pid);

                                row.set_selected(is_focused);

                                // Lazily queue real APK icon extraction for visible rows (capped at 6 per frame)
                                if icons_to_request.len() < 6
                                    && !state.icon_textures.contains_key(pid)
                                    && !state.requested_icons.contains(pid)
                                    && !state.unavailable_icons.contains(pid)
                                    && !state.too_large_icons.contains_key(pid)
                                {
                                    icons_to_request
                                        .push((pid.clone(), item.package.base_apk_path.clone()));
                                }

                                row.col(|ui| {
                                    ui.centered_and_justified(|ui| {
                                        if locked {
                                            lock_badge(ui, pal.danger, pal.danger_soft)
                                                .on_hover_text(
                                                    item.classification
                                                        .lock_reason
                                                        .as_deref()
                                                        .unwrap_or("Protected system component"),
                                                );
                                        } else {
                                            let mut sel = state.selected_packages.contains(pid);
                                            if ui.checkbox(&mut sel, "").changed() {
                                                if sel {
                                                    state.selected_packages.insert(pid.clone());
                                                } else {
                                                    state.selected_packages.remove(pid);
                                                }
                                            }
                                        }
                                    });
                                });

                                row.col(|ui| {
                                    let friendly = humanize_package_id(pid.as_str());
                                    let kind_tag = match item.package.origin {
                                        PackageOrigin::User => lang.pick("User", "Người dùng"),
                                        PackageOrigin::System | PackageOrigin::UpdatedSystem => {
                                            lang.pick("System", "Hệ thống")
                                        }
                                    };
                                    ui.spacing_mut().item_spacing.x = 10.0;
                                    app_icon(
                                        ui,
                                        pal,
                                        dark,
                                        state.icon_texture(pid),
                                        pid.as_str(),
                                        &friendly,
                                        Some(item.package.origin),
                                        30.0,
                                    );
                                    let text_w = ui.available_width().max(80.0);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(text_w, 34.0),
                                        egui::Layout::top_down(egui::Align::LEFT),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.y = 1.0;
                                            ui.add(
                                                Label::new(semibold(
                                                    friendly,
                                                    14.0,
                                                    if is_focused {
                                                        pal.accent
                                                    } else {
                                                        pal.text_primary
                                                    },
                                                ))
                                                .truncate()
                                                .selectable(false),
                                            );
                                            ui.add(
                                                Label::new(
                                                    RichText::new(format!(
                                                        "{} · {kind_tag}",
                                                        pid.as_str()
                                                    ))
                                                    .size(12.0)
                                                    .color(pal.text_muted),
                                                )
                                                .truncate()
                                                .selectable(false),
                                            );
                                        },
                                    );
                                });

                                row.col(|ui| {
                                    let (lbl, fg, bg) = match item.package.state {
                                        PackageInstallState::Enabled => (
                                            lang.pick("Active", "Đang bật"),
                                            pal.success,
                                            pal.success_soft,
                                        ),
                                        PackageInstallState::Disabled => (
                                            lang.pick("Disabled", "Đã tắt"),
                                            pal.text_muted,
                                            pal.bg_control,
                                        ),
                                        PackageInstallState::UninstalledForUser => (
                                            lang.pick("Removed", "Đã gỡ"),
                                            pal.danger,
                                            pal.danger_soft,
                                        ),
                                    };
                                    pill_badge(ui, lbl, fg, bg);
                                });

                                row.col(|ui| {
                                    let t = item.classification.tier;
                                    let (fg, bg) = tier_pill_colors(t, dark);
                                    let lbl = tier_plain_label(t, lang);
                                    pill_badge(ui, lbl, fg, bg);
                                });

                                // Full-row click handler: clicking ANY cell/whitespace focuses this app!
                                if row.response().clicked() {
                                    newly_focused = Some(pid.clone());
                                }
                            });
                        });
                });
        });

    for (pid, base_apk_path) in icons_to_request {
        if state.requested_icons.insert(pid.clone()) {
            controller.send(UiCommand::LoadPackageIcon {
                package_id: pid,
                base_apk_path,
                force: false,
            });
        }
    }

    if let Some(col) = clicked_sort {
        if state.sort_col == col {
            state.sort_asc = !state.sort_asc;
        } else {
            state.sort_col = col;
            state.sort_asc = true;
        }
        state.filter_dirty = true;
    }

    if let Some(pid) = newly_focused {
        state.focused_package = Some(pid.clone());
        state.inspector_open = true;
        if !state.details_cache.contains_key(&pid) && state.inspecting_packages.insert(pid.clone())
        {
            controller.send(UiCommand::InspectPackage { package_id: pid });
        }
    }
}

/// Top-level Right Inspector rendered by `views/mod.rs` as a sibling to `CentralPanel`.
/// Reserves scrollbar gutter (`- 14px`) so text and buttons NEVER clip on the right edge!
pub fn render_inspector(ui: &mut egui::Ui, state: &mut AppState, controller: &GuiController) {
    let pal = Palette::for_mode(state.theme);
    let dark = state.theme == ThemeMode::Dark;
    let lang = state.lang;

    let Some(focused_id) = state.focused_package.clone() else {
        let avail_h = ui.available_height();
        ui.vertical_centered(|ui| {
            ui.add_space(((avail_h - 80.0) * 0.42).max(24.0));
            ui.label(icon_text(Icon::LayoutGrid, 28.0, pal.text_muted));
            ui.add_space(8.0);
            ui.label(
                RichText::new(lang.pick(
                    "Select an app to view details",
                    "Chọn một ứng dụng để xem chi tiết",
                ))
                .size(13.5)
                .color(pal.text_muted),
            );
        });
        return;
    };

    let Some(row) = state
        .rows
        .iter()
        .find(|r| r.package.package_id == focused_id)
        .cloned()
    else {
        return;
    };

    // Auto-inspect any focused package (including initial auto-focus) — no redundant manual button!
    if state.active_device.is_some()
        && !state.details_cache.contains_key(&focused_id)
        && state.inspecting_packages.insert(focused_id.clone())
    {
        controller.send(UiCommand::InspectPackage {
            package_id: focused_id.clone(),
        });
    }

    // Reserve 14px for the vertical scrollbar so nothing clips at the right edge!
    let content_w = (ui.available_width() - 14.0).max(180.0);

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_max_width(content_w);

            // App Store style Header: 44x44 App Icon + Friendly Name + Package ID + Close button
            let friendly = humanize_package_id(focused_id.as_str());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                app_icon(
                    ui,
                    pal,
                    dark,
                    state.icon_texture(&focused_id),
                    focused_id.as_str(),
                    &friendly,
                    Some(row.package.origin),
                    44.0,
                );
                let title_w = (content_w - 44.0 - 12.0 - 32.0).max(100.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(title_w, 44.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add(Label::new(semibold(&friendly, 16.5, pal.text_primary)).truncate());
                        ui.add(
                            Label::new(
                                RichText::new(focused_id.as_str())
                                    .size(12.0)
                                    .color(pal.text_muted),
                            )
                            .truncate(),
                        );
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(icon_text(Icon::X, 15.0, pal.text_muted))
                                .frame(false)
                                .min_size(Vec2::splat(26.0)),
                        )
                        .clicked()
                    {
                        state.inspector_open = false;
                    }
                });
            });

            if let Some(&apk_sz) = state.too_large_icons.get(&focused_id)
                && !state.icon_textures.contains_key(&focused_id)
            {
                ui.add_space(6.0);
                let lbl = format!(
                    "{} ({})",
                    lang.pick("Load Real Icon", "Tải icon thật"),
                    format_bytes(apk_sz)
                );
                if secondary_icon_button(ui, pal, Some(Icon::Download), &lbl).clicked() {
                    state.too_large_icons.remove(&focused_id);
                    controller.send(UiCommand::LoadPackageIcon {
                        package_id: focused_id.clone(),
                        base_apk_path: row.package.base_apk_path.clone(),
                        force: true,
                    });
                }
            }

            ui.add_space(10.0);

            // Single Deduplicated Safety & Recommendation Block (strips raw URLs to Technical Details!)
            let raw_summary = match lang {
                Language::English => row.classification.summary_en.trim(),
                Language::Vietnamese => row.classification.summary_vi.trim(),
            };
            let (summary, summary_urls) = split_summary_urls(raw_summary);
            let impact = match lang {
                Language::English => row.classification.impact_en.trim(),
                Language::Vietnamese => row.classification.impact_vi.trim(),
            };

            if row.classification.safety_locked {
                egui::Frame::new()
                    .fill(pal.danger_soft)
                    .stroke(Stroke::new(1.0, pal.danger.gamma_multiply(0.35)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(icon_text(Icon::Lock, 14.0, pal.danger));
                            ui.label(semibold(
                                lang.pick("Protected System App", "Ứng dụng hệ thống được bảo vệ"),
                                13.5,
                                pal.danger,
                            ));
                        });
                        ui.add_space(4.0);
                        ui.add(
                            Label::new(RichText::new(&summary).size(13.0).color(pal.text_primary))
                                .wrap(),
                        );
                    });
            } else {
                let t = row.classification.tier;
                let (fg, bg) = tier_pill_colors(t, dark);
                ui.horizontal_wrapped(|ui| {
                    pill_badge(ui, tier_plain_label(t, lang), fg, bg);
                    let origin_lbl = item_origin_label(row.package.origin, lang);
                    pill_badge(ui, origin_lbl, pal.text_muted, pal.bg_control);
                });
                ui.add_space(8.0);
                if !summary.is_empty() {
                    ui.add(
                        Label::new(RichText::new(&summary).size(13.5).color(pal.text_primary))
                            .wrap(),
                    );
                }
                if !impact.is_empty() && impact != summary.as_str() {
                    ui.add_space(4.0);
                    ui.add(
                        Label::new(RichText::new(impact).size(12.5).color(pal.text_muted)).wrap(),
                    );
                }
            }

            if !row.classification.needed_by.is_empty() {
                ui.add_space(8.0);
                ui.add(
                    Label::new(
                        RichText::new(format!(
                            "{}: {}",
                            lang.pick("Used by", "Được dùng bởi"),
                            row.classification.needed_by.join(", ")
                        ))
                        .size(12.5)
                        .color(pal.warning),
                    )
                    .wrap(),
                );
            }

            ui.add_space(14.0);
            ui.separator();
            ui.add_space(12.0);

            // Primary Action Buttons (all uniform 34px + Lucide icons + dry_run_loading feedback!)
            let busy = state.batch_running || state.loading_packages || state.dry_run_loading;
            let disabled_by_lock = row.classification.safety_locked || busy;
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(!disabled_by_lock, |ui| {
                    if row.package.state == PackageInstallState::Enabled
                        && primary_icon_button(
                            ui,
                            pal,
                            Some(Icon::Ban),
                            lang.pick("Disable", "Tắt"),
                        )
                        .clicked()
                    {
                        state.dry_run_loading = true;
                        controller.send(UiCommand::BuildDryRun {
                            mode: state.safety_mode,
                            downgrade_system_uninstall: state.downgrade_system_uninstall_in_safe,
                            items: vec![single_action_request(
                                focused_id.clone(),
                                PackageAction::Disable,
                            )],
                        });
                    }
                    if row.package.state != PackageInstallState::UninstalledForUser
                        && danger_icon_button(
                            ui,
                            pal,
                            Some(Icon::Trash2),
                            lang.pick("Remove", "Gỡ bỏ"),
                        )
                        .clicked()
                    {
                        state.dry_run_loading = true;
                        controller.send(UiCommand::BuildDryRun {
                            mode: state.safety_mode,
                            downgrade_system_uninstall: state.downgrade_system_uninstall_in_safe,
                            items: vec![single_action_request(
                                focused_id.clone(),
                                PackageAction::UninstallForUser { keep_data: false },
                            )],
                        });
                    }
                });

                ui.add_enabled_ui(!busy, |ui| {
                    if row.package.state == PackageInstallState::Disabled
                        && primary_icon_button(
                            ui,
                            pal,
                            Some(Icon::Play),
                            lang.pick("Enable", "Bật lại"),
                        )
                        .clicked()
                    {
                        state.dry_run_loading = true;
                        controller.send(UiCommand::BuildDryRun {
                            mode: state.safety_mode,
                            downgrade_system_uninstall: state.downgrade_system_uninstall_in_safe,
                            items: vec![single_action_request(
                                focused_id.clone(),
                                PackageAction::Enable,
                            )],
                        });
                    }
                    if row.package.state == PackageInstallState::UninstalledForUser
                        && row.package.origin != PackageOrigin::User
                        && primary_icon_button(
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
                            downgrade_system_uninstall: state.downgrade_system_uninstall_in_safe,
                            items: vec![single_action_request(
                                focused_id.clone(),
                                PackageAction::RestoreExisting,
                            )],
                        });
                    }
                });
            });

            // Secondary utility actions (wrap cleanly within `content_w`!)
            if row.package.state != PackageInstallState::UninstalledForUser {
                ui.add_space(8.0);
                ui.add_enabled_ui(!state.loading_packages && !state.batch_running, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if row.package.state == PackageInstallState::Enabled {
                            if secondary_icon_button(
                                ui,
                                pal,
                                Some(Icon::Play),
                                lang.pick("Open", "Mở"),
                            )
                            .clicked()
                            {
                                controller.send(UiCommand::LaunchPackage {
                                    package_id: focused_id.clone(),
                                });
                            }
                            if secondary_icon_button(
                                ui,
                                pal,
                                Some(Icon::Square),
                                lang.pick("Stop", "Dừng"),
                            )
                            .on_hover_text(lang.pick("Force stop app", "Buộc dừng ứng dụng"))
                            .clicked()
                            {
                                controller.send(UiCommand::ForceStopPackage {
                                    package_id: focused_id.clone(),
                                });
                            }
                        }
                        if secondary_icon_button(
                            ui,
                            pal,
                            Some(Icon::Download),
                            lang.pick("Export APK", "Xuất APK"),
                        )
                        .on_hover_text(lang.pick(
                            "Saves install files only (.apk/.apks). Does not include app data.",
                            "Chỉ lưu tệp cài đặt (.apk/.apks), không bao gồm dữ liệu ứng dụng.",
                        ))
                        .clicked()
                            && let Some(dir) = rfd::FileDialog::new().pick_folder()
                        {
                            controller.send(UiCommand::ExportPackageApk {
                                package_id: focused_id.clone(),
                                dest_dir: dir,
                                format: ApkExportFormat::AutoSingleOrApks,
                            });
                        }
                    });
                });
            }

            ui.add_space(14.0);
            ui.separator();
            ui.add_space(12.0);

            // Clean App Info section
            ui.label(semibold(
                lang.pick("App Info", "Thông tin ứng dụng"),
                14.0,
                pal.text_primary,
            ));
            ui.add_space(6.0);

            kv_row(
                ui,
                pal,
                lang.pick("Type", "Loại"),
                item_origin_label(row.package.origin, lang),
            );

            if let Some(d) = state.details_cache.get(&focused_id) {
                kv_row(
                    ui,
                    pal,
                    lang.pick("Version", "Phiên bản"),
                    d.version_name.as_deref().unwrap_or("—"),
                );
                kv_row(
                    ui,
                    pal,
                    lang.pick("Size", "Dung lượng"),
                    &d.total_apk_size_bytes
                        .map_or_else(|| "—".into(), format_bytes),
                );
                if let Some(ref inst) = d.installer_package {
                    kv_row(ui, pal, lang.pick("Installer", "Nguồn cài"), inst);
                }
                if let Some(ref upd) = d.last_update_time {
                    kv_row(ui, pal, lang.pick("Updated", "Cập nhật"), upd);
                }

                ui.add_space(8.0);
                egui::CollapsingHeader::new(semibold(
                    format!(
                        "{} ({})",
                        lang.pick("Permissions", "Quyền truy cập"),
                        d.granted_permissions.len()
                    ),
                    13.0,
                    pal.text_muted,
                ))
                .show(ui, |ui| {
                    for perm in &d.granted_permissions {
                        let short = perm
                            .strip_prefix("android.permission.")
                            .unwrap_or(perm.as_str());
                        ui.add(
                            Label::new(RichText::new(short).size(12.0).color(pal.text_muted))
                                .wrap(),
                        );
                    }
                });
            } else if state.inspecting_packages.contains(&focused_id) {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(15.0).color(pal.accent));
                    ui.label(
                        RichText::new(lang.pick("Loading info...", "Đang tải thông tin..."))
                            .size(13.0)
                            .color(pal.text_muted),
                    );
                });
            }

            // Technical details neatly tucked away in a disclosure
            ui.add_space(8.0);
            egui::CollapsingHeader::new(semibold(
                lang.pick("Technical Details", "Chi tiết kỹ thuật"),
                13.0,
                pal.text_muted,
            ))
            .show(ui, |ui| {
                let src_lbl = match lang {
                    Language::English => row.classification.source.label_en(),
                    Language::Vietnamese => row.classification.source.label_vi(),
                };
                kv_row(ui, pal, lang.pick("Source", "Nguồn"), &src_lbl);
                kv_row(
                    ui,
                    pal,
                    lang.pick("APK Path", "Đường dẫn"),
                    &row.package.base_apk_path,
                );
                if !summary_urls.is_empty() {
                    ui.add_space(4.0);
                    for url in &summary_urls {
                        ui.add(
                            Label::new(RichText::new(url).size(11.5).color(pal.text_muted)).wrap(),
                        );
                    }
                }
                if row.package.state != PackageInstallState::UninstalledForUser {
                    ui.add_space(4.0);
                    if secondary_icon_button(
                        ui,
                        pal,
                        Some(Icon::FolderOpen),
                        lang.pick("Export Split Folder...", "Xuất thư mục Split..."),
                    )
                    .clicked()
                        && let Some(dir) = rfd::FileDialog::new().pick_folder()
                    {
                        controller.send(UiCommand::ExportPackageApk {
                            package_id: focused_id.clone(),
                            dest_dir: dir,
                            format: ApkExportFormat::SplitDirectory,
                        });
                    }
                }
                if !row.classification.conflicts.is_empty() {
                    ui.add_space(4.0);
                    for c in &row.classification.conflicts {
                        let res = match lang {
                            Language::English => &c.resolution_en,
                            Language::Vietnamese => &c.resolution_vi,
                        };
                        ui.add(Label::new(RichText::new(res).size(12.0).color(pal.warning)).wrap());
                    }
                }
            });
        });
}

fn trigger_batch_dry_run(state: &mut AppState, controller: &GuiController, action: PackageAction) {
    let items = state
        .selected_packages
        .iter()
        .cloned()
        .map(|pid| single_action_request(pid, action))
        .collect();
    state.dry_run_loading = true;
    controller.send(UiCommand::BuildDryRun {
        mode: state.safety_mode,
        downgrade_system_uninstall: state.downgrade_system_uninstall_in_safe,
        items,
    });
}

fn item_origin_label(origin: PackageOrigin, lang: Language) -> &'static str {
    match origin {
        PackageOrigin::User => lang.pick("User App", "Ứng dụng người dùng"),
        PackageOrigin::System => lang.pick("System App", "Ứng dụng hệ thống"),
        PackageOrigin::UpdatedSystem => lang.pick("System App (Updated)", "Hệ thống (Đã cập nhật)"),
    }
}

fn kv_row(ui: &mut egui::Ui, pal: Palette, k: &str, v: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(semibold(format!("{k}:"), 13.0, pal.text_muted));
        ui.add(Label::new(RichText::new(v).size(13.0).color(pal.text_primary)).wrap());
    });
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}
