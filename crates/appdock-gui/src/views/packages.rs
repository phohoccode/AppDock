//! Virtualized package table (`egui_extras::TableBuilder`), statistics bar, search/filter/sort,
//! batch selection controls, and collapsible Package Inspector.

use crate::backend::{GuiController, UiCommand, single_action_request};
use crate::i18n::Language;
use crate::state::{AppState, CategoryFilter, NavTab, SortColumn, tier_filter_index};
use crate::theme::{Palette, ThemeMode, tier_color};
use appdock_android::{PackageInstallState, PackageOrigin};
use appdock_classify::ClassificationTier;
use appdock_core::{ApkExportFormat, ApkInstallOptions};
use appdock_safety::{PackageAction, SafetyMode};
use egui::{Color32, RichText};
use egui_extras::{Column, TableBuilder};

pub fn render_packages_view(ui: &mut egui::Ui, state: &mut AppState, controller: &GuiController) {
    let pal = Palette::for_mode(state.theme);
    let dark = state.theme == ThemeMode::Dark;
    let lang = state.lang;

    // 1. Compact Package Statistics Strip
    ui.horizontal_wrapped(|ui| {
        stat_pill(
            ui,
            pal,
            lang.pick("Total", "Tổng"),
            state.counts.total,
            pal.text_primary,
        );
        stat_pill(
            ui,
            pal,
            lang.pick("User", "Người dùng"),
            state.counts.user,
            Color32::from_rgb(96, 165, 250),
        );
        stat_pill(
            ui,
            pal,
            lang.pick("System", "Hệ thống"),
            state.counts.system,
            Color32::from_rgb(251, 191, 36),
        );
        stat_pill(
            ui,
            pal,
            lang.pick("Updated Sys", "Hệ thống cập nhật"),
            state.counts.updated_system,
            Color32::from_rgb(192, 132, 252),
        );
        stat_pill(
            ui,
            pal,
            lang.pick("Disabled", "Đã tắt"),
            state.counts.disabled,
            pal.text_muted,
        );
        stat_pill(
            ui,
            pal,
            lang.pick("Uninstalled", "Đã gỡ (User)"),
            state.counts.uninstalled_for_user,
            pal.danger,
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .button(if state.inspector_open {
                    lang.pick("Hide Inspector", "Ẩn chi tiết")
                } else {
                    lang.pick("Show Inspector", "Hiện chi tiết")
                })
                .clicked()
            {
                state.inspector_open = !state.inspector_open;
            }
            if ui
                .button(lang.pick("Rescan", "Quét lại"))
                .clicked()
            {
                state.loading_packages = true;
                controller.send(UiCommand::RefreshPackages {
                    include_sizes: false,
                });
            }
            if ui
                .button(lang.pick("Snapshot State", "Chụp Snapshot"))
                .on_hover_text(lang.pick(
                    "Saves Package State Snapshot (installed/disabled state only; NOT full app data backup).",
                    "Lưu ảnh chụp trạng thái gói (chỉ trạng thái bật/tắt/gỡ; KHÔNG sao lưu dữ liệu trong app).",
                ))
                .clicked()
            {
                controller.send(UiCommand::CaptureSnapshot {
                    label: "Manual snapshot".to_string(),
                });
            }
            ui.add_enabled_ui(
                state.active_device.is_some() && !state.apk_install_running && !state.batch_running,
                |ui| {
                    if ui
                        .button(lang.pick(
                            "Install APK / Split APK...",
                            "Cài APK / Split APK...",
                        ))
                        .on_hover_text(lang.pick(
                            "Install one or more .apk files or a .apks/.xapk/.apkm split bundle for the selected Android user.",
                            "Cài một/nhiều tệp .apk hoặc gói .apks/.xapk/.apkm cho Android user đang chọn.",
                        ))
                        .clicked()
                        && let Some(files) = rfd::FileDialog::new()
                            .add_filter(
                                "Android Packages",
                                &["apk", "apks", "xapk", "apkm"],
                            )
                            .pick_files()
                    {
                        controller.send(UiCommand::InstallApks {
                            paths: files,
                            options: ApkInstallOptions::default(),
                        });
                    }
                },
            );
        });
    });

    ui.add_space(6.0);

    // 2. Search + Origin/State Filter + 6-Tier Filter Bar
    ui.horizontal_wrapped(|ui| {
        ui.label(lang.pick("Search:", "Tìm:"));
        let resp = ui.add(
            egui::TextEdit::singleline(&mut state.search_query)
                .desired_width(220.0)
                .hint_text(lang.pick("Package ID or description...", "Tên gói hoặc mô tả...")),
        );
        if resp.changed() {
            state.filter_dirty = true;
        }

        ui.separator();
        for (cat, en, vi) in [
            (CategoryFilter::All, "All", "Tất cả"),
            (CategoryFilter::User, "User", "Người dùng"),
            (CategoryFilter::System, "System", "Hệ thống"),
            (CategoryFilter::UpdatedSystem, "Updated", "Cập nhật"),
            (CategoryFilter::Disabled, "Disabled", "Đã tắt"),
            (CategoryFilter::UninstalledForUser, "Removed", "Đã gỡ"),
        ] {
            if ui
                .selectable_label(state.category_filter == cat, lang.pick(en, vi))
                .clicked()
            {
                state.category_filter = cat;
                state.filter_dirty = true;
            }
        }
    });

    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(lang.pick("Tiers:", "Mức độ:"))
                .small()
                .color(pal.text_muted),
        );
        for tier in ClassificationTier::ALL {
            let idx = tier_filter_index(tier);
            let col = tier_color(tier, dark);
            let lbl = match lang {
                Language::English => tier.as_en(),
                Language::Vietnamese => tier.as_vi(),
            };
            if ui
                .checkbox(
                    &mut state.tier_filters[idx],
                    RichText::new(lbl).small().color(col),
                )
                .changed()
            {
                state.filter_dirty = true;
            }
        }
        if state.active_tab == NavTab::Debloat
            && ui
                .small_button(lang.pick("Recommended Only", "Chỉ Khuyến nghị"))
                .clicked()
        {
            state.tier_filters = [true, false, false, false, false, false];
            state.filter_dirty = true;
        }
    });

    ui.add_space(4.0);

    // 3. Batch Selection & Dry-Run Action Bar (EVERY mutation goes through BuildDryRun!)
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(format!(
                "{} {} · {} {}",
                state.filtered_indices.len(),
                lang.pick("shown", "hiển thị"),
                state.selected_packages.len(),
                lang.pick("selected", "đã chọn")
            ))
            .small()
            .color(pal.text_muted),
        );
        if ui
            .small_button(lang.pick("Select Safe Recommended", "Chọn Khuyến nghị an toàn"))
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
        if !state.selected_packages.is_empty()
            && ui
                .small_button(lang.pick("Clear Selection", "Bỏ chọn"))
                .clicked()
        {
            state.selected_packages.clear();
        }

        ui.separator();
        let can_act = !state.selected_packages.is_empty() && !state.batch_running;
        ui.add_enabled_ui(can_act, |ui| {
            if ui
                .button(lang.pick("Dry Run: Disable", "Chạy thử: Vô hiệu hóa"))
                .clicked()
            {
                trigger_batch_dry_run(state, controller, PackageAction::Disable);
            }
            if ui
                .button(lang.pick("Dry Run: Enable", "Chạy thử: Bật lại"))
                .clicked()
            {
                trigger_batch_dry_run(state, controller, PackageAction::Enable);
            }
            if ui
                .button(lang.pick("Dry Run: Uninstall", "Chạy thử: Gỡ cài đặt"))
                .clicked()
            {
                trigger_batch_dry_run(
                    state,
                    controller,
                    PackageAction::UninstallForUser { keep_data: false },
                );
            }
            if ui
                .button(lang.pick("Dry Run: Restore", "Chạy thử: Khôi phục"))
                .clicked()
            {
                trigger_batch_dry_run(state, controller, PackageAction::RestoreExisting);
            }
        });
    });

    ui.separator();

    // 4. Right Collapsible Package Inspector
    if state.inspector_open {
        egui::Panel::right("package_inspector")
            .resizable(true)
            .default_size(340.0)
            .size_range(260.0..=480.0)
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_card)
                    .inner_margin(egui::Margin::same(12))
                    .stroke(egui::Stroke::new(1.0, pal.border)),
            )
            .show(ui, |ui| {
                render_inspector(ui, state, controller);
            });
    }

    // 5. Virtualized Application Table (egui_extras::TableBuilder)
    if state.loading_packages {
        ui.centered_and_justified(|ui| {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(lang.pick("Scanning packages...", "Đang quét danh sách gói..."));
            });
        });
        return;
    }

    state.ensure_filtered();
    let visible_len = state.filtered_indices.len();
    let avail_h = ui.available_height().max(200.0);

    let mut clicked_sort: Option<SortColumn> = None;
    let mut newly_focused: Option<appdock_android::PackageId> = None;

    TableBuilder::new(ui)
        .striped(true)
        .resizable(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .min_scrolled_height(avail_h)
        .max_scroll_height(avail_h)
        .column(Column::exact(28.0))
        .column(Column::remainder().at_least(220.0))
        .column(Column::initial(95.0).at_least(75.0))
        .column(Column::initial(90.0).at_least(75.0))
        .column(Column::initial(115.0).at_least(95.0))
        .header(24.0, |mut header| {
            header.col(|ui| {
                ui.label("");
            });
            header.col(|ui| {
                if ui
                    .button(sort_header(
                        lang.pick("Package ID", "Tên gói"),
                        state.sort_col == SortColumn::PackageId,
                        state.sort_asc,
                    ))
                    .clicked()
                {
                    clicked_sort = Some(SortColumn::PackageId);
                }
            });
            header.col(|ui| {
                if ui
                    .button(sort_header(
                        lang.pick("Origin", "Nguồn"),
                        state.sort_col == SortColumn::Origin,
                        state.sort_asc,
                    ))
                    .clicked()
                {
                    clicked_sort = Some(SortColumn::Origin);
                }
            });
            header.col(|ui| {
                if ui
                    .button(sort_header(
                        lang.pick("State", "Trạng thái"),
                        state.sort_col == SortColumn::State,
                        state.sort_asc,
                    ))
                    .clicked()
                {
                    clicked_sort = Some(SortColumn::State);
                }
            });
            header.col(|ui| {
                if ui
                    .button(sort_header(
                        lang.pick("Risk Tier", "Phân loại"),
                        state.sort_col == SortColumn::Tier,
                        state.sort_asc,
                    ))
                    .clicked()
                {
                    clicked_sort = Some(SortColumn::Tier);
                }
            });
        })
        .body(|body| {
            body.rows(24.0, visible_len, |mut row| {
                let visible_idx = row.index();
                let row_idx = state.filtered_indices[visible_idx];
                let item = &state.rows[row_idx];
                let pid = &item.package.package_id;
                let locked = item.classification.safety_locked;
                let is_focused = state.focused_package.as_ref() == Some(pid);

                row.col(|ui| {
                    if locked {
                        ui.label(RichText::new("LOCK").small().color(pal.danger))
                            .on_hover_text(
                                item.classification
                                    .lock_reason
                                    .as_deref()
                                    .unwrap_or("Protected by Safety Engine"),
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

                row.col(|ui| {
                    let txt = if is_focused {
                        RichText::new(pid.as_str()).strong().color(pal.accent)
                    } else {
                        RichText::new(pid.as_str()).color(pal.text_primary)
                    };
                    if ui.selectable_label(is_focused, txt).clicked() {
                        newly_focused = Some(pid.clone());
                    }
                });

                row.col(|ui| {
                    let lbl = match item.package.origin {
                        PackageOrigin::User => lang.pick("User", "Người dùng"),
                        PackageOrigin::System => lang.pick("System", "Hệ thống"),
                        PackageOrigin::UpdatedSystem => lang.pick("Updated Sys", "HT cập nhật"),
                    };
                    ui.label(RichText::new(lbl).small().color(pal.text_muted));
                });

                row.col(|ui| {
                    let (lbl, col) = match item.package.state {
                        PackageInstallState::Enabled => {
                            (lang.pick("Enabled", "Đang bật"), pal.success)
                        }
                        PackageInstallState::Disabled => {
                            (lang.pick("Disabled", "Đã tắt"), pal.text_muted)
                        }
                        PackageInstallState::UninstalledForUser => {
                            (lang.pick("Removed", "Đã gỡ"), pal.danger)
                        }
                    };
                    ui.label(RichText::new(lbl).small().color(col));
                });

                row.col(|ui| {
                    let t = item.classification.tier;
                    let col = tier_color(t, dark);
                    let lbl = match lang {
                        Language::English => t.as_en(),
                        Language::Vietnamese => t.as_vi(),
                    };
                    ui.label(RichText::new(lbl).small().strong().color(col));
                });
            });
        });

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

fn render_inspector(ui: &mut egui::Ui, state: &mut AppState, controller: &GuiController) {
    let pal = Palette::for_mode(state.theme);
    let dark = state.theme == ThemeMode::Dark;
    let lang = state.lang;

    let Some(focused_id) = state.focused_package.clone() else {
        ui.label(
            RichText::new(lang.pick(
                "Select a package row to inspect classification, safety rules, and metadata.",
                "Chọn một gói trong bảng để xem phân loại, quy tắc an toàn và thông tin chi tiết.",
            ))
            .color(pal.text_muted),
        );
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

    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.label(
            RichText::new(focused_id.as_str())
                .strong()
                .size(14.0)
                .color(pal.text_primary),
        );
        ui.label(
            RichText::new(&row.package.base_apk_path)
                .small()
                .monospace()
                .color(pal.text_muted),
        );
        ui.add_space(8.0);

        // Safety Lock Banner (when protected)
        if row.classification.safety_locked {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(239, 68, 68, 28))
                .stroke(egui::Stroke::new(1.0, pal.danger))
                .corner_radius(6)
                .inner_margin(8)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(lang.pick(
                            "PROTECTED — Locked by Safety Engine",
                            "ĐƯỢC BẢO VỆ — Bị khóa bởi Safety Engine",
                        ))
                        .strong()
                        .color(pal.danger),
                    );
                    let reason = match lang {
                        Language::English => &row.classification.summary_en,
                        Language::Vietnamese => &row.classification.summary_vi,
                    };
                    ui.label(RichText::new(reason).small().color(pal.text_primary));
                });
            ui.add_space(8.0);
        }

        // Classification Card
        let t = row.classification.tier;
        ui.label(
            RichText::new(lang.pick("Classification", "Phân loại"))
                .strong()
                .color(pal.text_muted),
        );
        ui.horizontal_wrapped(|ui| {
            let tier_lbl = match lang {
                Language::English => t.as_en(),
                Language::Vietnamese => t.as_vi(),
            };
            ui.label(RichText::new(tier_lbl).strong().color(tier_color(t, dark)));
            ui.separator();
            let conf_lbl = match lang {
                Language::English => row.classification.confidence.as_en(),
                Language::Vietnamese => row.classification.confidence.as_vi(),
            };
            ui.label(RichText::new(conf_lbl).small().color(pal.text_muted));
        });

        let src_lbl = match lang {
            Language::English => row.classification.source.label_en(),
            Language::Vietnamese => row.classification.source.label_vi(),
        };
        ui.label(
            RichText::new(format!(
                "{}: {src_lbl}",
                lang.pick("Source", "Nguồn dữ liệu")
            ))
            .small()
            .color(pal.text_muted),
        );
        ui.add_space(4.0);
        ui.label(match lang {
            Language::English => &row.classification.summary_en,
            Language::Vietnamese => &row.classification.summary_vi,
        });
        let impact = match lang {
            Language::English => &row.classification.impact_en,
            Language::Vietnamese => &row.classification.impact_vi,
        };
        if !impact.is_empty() {
            ui.label(RichText::new(impact).small().color(pal.text_muted));
        }

        if !row.classification.needed_by.is_empty() {
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "{}: {}",
                    lang.pick(
                        "Needed by (never auto-removed)",
                        "Được dùng bởi (không tự gỡ)"
                    ),
                    row.classification.needed_by.join(", ")
                ))
                .small()
                .color(pal.warning),
            );
        }

        if !row.classification.conflicts.is_empty() {
            ui.add_space(6.0);
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(245, 158, 11, 24))
                .stroke(egui::Stroke::new(1.0, pal.warning))
                .corner_radius(6)
                .inner_margin(8)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(lang.pick(
                            "Classification Conflict Resolved",
                            "Xung đột phân loại đã được phân giải",
                        ))
                        .small()
                        .strong()
                        .color(pal.warning),
                    );
                    for c in &row.classification.conflicts {
                        let res_txt = match lang {
                            Language::English => &c.resolution_en,
                            Language::Vietnamese => &c.resolution_vi,
                        };
                        ui.label(
                            RichText::new(format!(
                                "{:?} ({}) > {:?} ({}): {res_txt}",
                                c.winner_tier,
                                c.winner_source,
                                c.overridden_tier,
                                c.overridden_source
                            ))
                            .small(),
                        );
                    }
                });
        }

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(6.0);

        // Quick single-package Dry-Run buttons (NEVER bypass DryRunPlanner!)
        ui.horizontal_wrapped(|ui| {
            let disabled_by_lock = row.classification.safety_locked || state.batch_running;
            ui.add_enabled_ui(!disabled_by_lock, |ui| {
                if row.package.state == PackageInstallState::Enabled
                    && ui
                        .button(lang.pick("Dry Run: Disable", "Chạy thử: Tắt"))
                        .clicked()
                {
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
                    && ui
                        .button(lang.pick("Dry Run: Uninstall", "Chạy thử: Gỡ"))
                        .clicked()
                {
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

            ui.add_enabled_ui(!state.batch_running, |ui| {
                if row.package.state == PackageInstallState::Disabled
                    && ui
                        .button(lang.pick("Dry Run: Enable", "Chạy thử: Bật"))
                        .clicked()
                {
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
                    && ui
                        .button(lang.pick("Dry Run: Restore", "Chạy thử: Khôi phục"))
                        .clicked()
                {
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

        ui.add_space(6.0);
        // Non-destructive utility actions (Export APK/Split APK, Launch, Force Stop)
        ui.horizontal_wrapped(|ui| {
            if row.package.state != PackageInstallState::UninstalledForUser {
                if ui
                    .small_button(lang.pick("Export APK / .apks...", "Xuất APK / .apks..."))
                    .on_hover_text(lang.pick(
                        "Exports base/split APK installation files ONLY (does NOT back up user app data).",
                        "Chỉ trích xuất tệp cài đặt APK/Split APK (KHÔNG sao lưu dữ liệu ứng dụng).",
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
                if ui
                    .small_button(lang.pick("Export Split Folder...", "Xuất thư mục Split..."))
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
            if row.package.state == PackageInstallState::Enabled {
                if ui.small_button(lang.pick("Launch", "Mở app")).clicked() {
                    controller.send(UiCommand::LaunchPackage {
                        package_id: focused_id.clone(),
                    });
                }
                if ui
                    .small_button(lang.pick("Force Stop", "Buộc dừng"))
                    .clicked()
                {
                    controller.send(UiCommand::ForceStopPackage {
                        package_id: focused_id.clone(),
                    });
                }
            }
        });
        ui.label(
            RichText::new(lang.pick(
                "APK Export extracts install packages ONLY (never /data/data app data).",
                "Xuất APK chỉ trích xuất file cài đặt (không bao gồm dữ liệu /data/data).",
            ))
            .small()
            .color(pal.text_muted),
        );

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(6.0);

        // Lazy-loaded dumpsys metadata (event-driven: zero spinner repaints when idle!)
        ui.label(
            RichText::new(lang.pick(
                "Package Metadata (Lazy)",
                "Thông tin gói (Tải theo nhu cầu)",
            ))
            .strong()
            .color(pal.text_muted),
        );
        if let Some(d) = state.details_cache.get(&focused_id) {
            kv_line(
                ui,
                lang.pick("Version", "Phiên bản"),
                &format!(
                    "{} ({})",
                    d.version_name.as_deref().unwrap_or("—"),
                    d.version_code.map_or_else(|| "—".into(), |v| v.to_string())
                ),
            );
            kv_line(
                ui,
                "SDK",
                &format!("min {:?} / target {:?}", d.min_sdk, d.target_sdk),
            );
            kv_line(
                ui,
                lang.pick("APK Size", "Dung lượng APK"),
                &d.total_apk_size_bytes
                    .map_or_else(|| "—".into(), format_bytes),
            );
            kv_line(
                ui,
                lang.pick("APK Splits", "Số file APK/Split"),
                &d.apk_paths.len().to_string(),
            );
            kv_line(
                ui,
                lang.pick("Installer", "Nguồn cài đặt"),
                d.installer_package.as_deref().unwrap_or("—"),
            );
            kv_line(
                ui,
                lang.pick("Updated", "Cập nhật lần cuối"),
                d.last_update_time.as_deref().unwrap_or("—"),
            );

            ui.add_space(4.0);
            egui::CollapsingHeader::new(format!(
                "{} ({})",
                lang.pick("Granted Permissions", "Quyền đã cấp"),
                d.granted_permissions.len()
            ))
            .show(ui, |ui| {
                for perm in &d.granted_permissions {
                    ui.label(
                        RichText::new(perm)
                            .small()
                            .monospace()
                            .color(pal.text_muted),
                    );
                }
            });
        } else if state.inspecting_packages.contains(&focused_id) {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    RichText::new(lang.pick("Loading metadata...", "Đang tải chi tiết..."))
                        .small()
                        .color(pal.text_muted),
                );
            });
        } else if ui
            .small_button(lang.pick("Load Full Metadata", "Tải chi tiết & quyền"))
            .clicked()
        {
            state.inspecting_packages.insert(focused_id.clone());
            controller.send(UiCommand::InspectPackage {
                package_id: focused_id.clone(),
            });
        }

        if state.safety_mode == SafetyMode::Expert {
            ui.add_space(6.0);
            ui.label(
                RichText::new(lang.pick(
                    "Note: Expert Mode never bypasses Hard Blocklist or Dynamic Protections.",
                    "Lưu ý: Chế độ Chuyên gia không bao giờ vượt qua Chặn cứng hay Bảo vệ động.",
                ))
                .small()
                .color(pal.warning),
            );
        }
    });
}

fn trigger_batch_dry_run(state: &AppState, controller: &GuiController, action: PackageAction) {
    let items = state
        .selected_packages
        .iter()
        .cloned()
        .map(|pid| single_action_request(pid, action))
        .collect();
    controller.send(UiCommand::BuildDryRun {
        mode: state.safety_mode,
        downgrade_system_uninstall: state.downgrade_system_uninstall_in_safe,
        items,
    });
}

fn stat_pill(ui: &mut egui::Ui, pal: Palette, label: &str, count: usize, color: Color32) {
    egui::Frame::new()
        .fill(pal.bg_card)
        .stroke(egui::Stroke::new(1.0, pal.border))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).small().color(pal.text_muted));
                ui.label(RichText::new(count.to_string()).strong().color(color));
            });
        });
}

fn kv_line(ui: &mut egui::Ui, k: &str, v: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(format!("{k}:")).small().strong());
        ui.label(RichText::new(v).small());
    });
}

fn sort_header(label: &str, active: bool, asc: bool) -> String {
    if active {
        if asc {
            format!("{label} ^")
        } else {
            format!("{label} v")
        }
    } else {
        label.to_string()
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.2} MiB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}
