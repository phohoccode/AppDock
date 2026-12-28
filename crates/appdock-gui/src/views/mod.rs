//! Main application shell: top bar, minimalist sidebar navigation, status bar,
//! and dispatch to feature views.

pub mod dry_run;
pub mod history;
pub mod packages;
pub mod settings;

use crate::backend::{GuiController, UiCommand};
use crate::i18n::Language;
use crate::state::{AppState, NavTab};
use crate::theme::{Palette, apply_theme, configure_unicode_fonts};
use appdock_safety::SafetyMode;
use egui::{Color32, RichText};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug)]
pub struct AppDockApp {
    pub state: AppState,
    controller: GuiController,
    screenshot_out: Option<PathBuf>,
    screenshot_requested: bool,
    screenshot_saved: Arc<AtomicBool>,
    frames_after_load: u32,
}

impl AppDockApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        screenshot_out: Option<PathBuf>,
    ) -> Result<Self, String> {
        configure_unicode_fonts(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx, crate::theme::ThemeMode::Dark);

        let ctx_clone = cc.egui_ctx.clone();
        let repaint_cb: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            ctx_clone.request_repaint();
        });

        let controller = GuiController::spawn_default(repaint_cb)?;
        controller.send(UiCommand::RefreshDevices);

        Ok(Self {
            state: AppState::default(),
            controller,
            screenshot_out,
            screenshot_requested: false,
            screenshot_saved: Arc::new(AtomicBool::new(false)),
            frames_after_load: 0,
        })
    }

    fn handle_optional_screenshot(&mut self, ctx: &egui::Context) {
        let Some(ref out_path) = self.screenshot_out else {
            return;
        };
        if self.screenshot_saved.load(Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        // Wait until live packages finish loading (or fallback after 180 frames if no device connected).
        if !self.state.rows.is_empty() || self.frames_after_load > 180 {
            self.frames_after_load += 1;
            if self.frames_after_load >= 6 && !self.screenshot_requested {
                self.screenshot_requested = true;
                let dest = out_path.clone();
                let saved_flag = Arc::clone(&self.screenshot_saved);
                let ctx_cb = ctx.clone();
                ctx.request_screenshot(move |image| {
                    let size = image.resolution();
                    let rgba: Vec<u8> = image
                        .pixels()
                        .iter()
                        .flat_map(egui::Color32::to_array)
                        .collect();
                    if let Some(buf) =
                        image::RgbaImage::from_raw(size[0] as u32, size[1] as u32, rgba)
                    {
                        let _ = buf.save(&dest);
                    }
                    saved_flag.store(true, Ordering::SeqCst);
                    ctx_cb.request_repaint();
                });
            }
            ctx.request_repaint();
        } else {
            self.frames_after_load += 1;
            ctx.request_repaint();
        }
    }
}

impl eframe::App for AppDockApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        for ev in self.controller.drain_events() {
            self.state.apply_event(ev);
        }
        self.state.ensure_filtered();

        let pal = Palette::for_mode(self.state.theme);
        let lang = self.state.lang;

        // Top Control Bar (Device Selector, User Selector, Safe/Expert Mode, Language EN/VI)
        egui::Panel::top("top_bar")
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_card)
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .stroke(egui::Stroke::new(1.0, pal.border)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("AppDock")
                            .strong()
                            .size(16.0)
                            .color(pal.text_primary),
                    );
                    ui.separator();

                    // Device selector
                    let selected_dev_label = self.state.active_device.as_ref().map_or_else(
                        || lang.pick("No Device Connected", "Chưa kết nối thiết bị").to_string(),
                        |d| format!("{} ({:?})", d.display_name, d.connection),
                    );
                    egui::ComboBox::from_id_salt("device_selector")
                        .selected_text(selected_dev_label)
                        .width(240.0)
                        .show_ui(ui, |ui| {
                            for dev in &self.state.devices {
                                let label = format!(
                                    "{} · Android {} · {}",
                                    dev.primary.display_name,
                                    dev.primary.android_release,
                                    dev.primary.physical_serial
                                );
                                let is_cur = self
                                    .state
                                    .active_device
                                    .as_ref()
                                    .is_some_and(|a| a.physical_serial == dev.primary.physical_serial);
                                if ui.selectable_label(is_cur, label).clicked() && !is_cur {
                                    self.controller.send(UiCommand::SelectDevice {
                                        physical_serial: dev.primary.physical_serial.clone(),
                                    });
                                }
                            }
                        });

                    if ui
                        .button(lang.pick("Refresh", "Làm mới"))
                        .on_hover_text(lang.pick("Refresh ADB devices", "Quét lại thiết bị ADB"))
                        .clicked()
                    {
                        self.controller.send(UiCommand::RefreshDevices);
                    }

                    ui.separator();

                    // Android User/Profile selector (never hardcodes user 0)
                    let user_label = self
                        .state
                        .active_user_id
                        .and_then(|uid| self.state.users.iter().find(|u| u.id == uid))
                        .map_or_else(
                            || lang.pick("User: —", "Người dùng: —").to_string(),
                            |u| format!("User {} ({})", u.id, u.name),
                        );
                    egui::ComboBox::from_id_salt("user_selector")
                        .selected_text(user_label)
                        .width(190.0)
                        .show_ui(ui, |ui| {
                            for u in &self.state.users {
                                let tag = if u.accessible {
                                    format!("User {} · {} ({:?})", u.id, u.name, u.profile_kind)
                                } else {
                                    format!("User {} · {} [LOCKED]", u.id, u.name)
                                };
                                let is_cur = self.state.active_user_id == Some(u.id);
                                ui.add_enabled_ui(u.accessible, |ui| {
                                    if ui.selectable_label(is_cur, tag).clicked() && !is_cur {
                                        self.state.loading_packages = true;
                                        self.controller
                                            .send(UiCommand::SelectUser { user_id: u.id });
                                    }
                                });
                            }
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Language toggle (English default + Tiếng Việt)
                        if ui
                            .button(lang.label())
                            .on_hover_text(lang.pick("Switch to Tiếng Việt", "Chuyển sang English"))
                            .clicked()
                        {
                            self.state.lang = match self.state.lang {
                                Language::English => Language::Vietnamese,
                                Language::Vietnamese => Language::English,
                            };
                        }

                        ui.separator();

                        // Safe / Expert Mode toggle
                        let is_expert = self.state.safety_mode == SafetyMode::Expert;
                        let mode_text = if is_expert {
                            RichText::new(lang.pick("Expert Mode", "Chế độ Chuyên gia"))
                                .color(pal.warning)
                                .strong()
                        } else {
                            RichText::new(lang.pick("Safe Mode", "Chế độ An toàn"))
                                .color(pal.success)
                                .strong()
                        };
                        if ui
                            .button(mode_text)
                            .on_hover_text(lang.pick(
                                "Expert Mode allows direct system uninstall with confirmation. Hard Blocklist & Dynamic Protections are NEVER bypassed.",
                                "Chế độ Chuyên gia cho phép gỡ trực tiếp app hệ thống có xác nhận. Danh sách chặn cứng & Bảo vệ động KHÔNG BAO GIỜ bị vượt qua.",
                            ))
                            .clicked()
                        {
                            self.state.safety_mode = if is_expert {
                                SafetyMode::Safe
                            } else {
                                SafetyMode::Expert
                            };
                        }
                    });
                });
            });

        // Bottom Status Bar
        egui::Panel::bottom("status_bar")
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_sidebar)
                    .inner_margin(egui::Margin::symmetric(12, 6))
                    .stroke(egui::Stroke::new(1.0, pal.border)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let srv_txt = match &self.state.server_info {
                        Some(s) => format!(
                            "ADB {} (v{}, {:?})",
                            s.addr, s.protocol_version, s.ownership
                        ),
                        None => lang
                            .pick("ADB: Connecting...", "ADB: Đang kết nối...")
                            .into(),
                    };
                    ui.label(RichText::new(srv_txt).small().color(pal.text_muted));
                    ui.separator();

                    let scan_txt = match (self.state.last_scan_ms, self.state.last_scan_round_trips)
                    {
                        (Some(ms), Some(rt)) => {
                            format!("{} pkgs · {} ms · {} RT", self.state.counts.total, ms, rt)
                        }
                        _ => format!("{} pkgs", self.state.counts.total),
                    };
                    ui.label(RichText::new(scan_txt).small().color(pal.text_muted));
                    ui.separator();

                    let cat_txt = if self.state.external_rules > 0 {
                        format!(
                            "Catalog v{} ({} + {} ext)",
                            self.state.baseline_version,
                            self.state.baseline_rules,
                            self.state.external_rules
                        )
                    } else {
                        format!(
                            "Catalog v{} ({} Apache-2.0 · Offline)",
                            self.state.baseline_version, self.state.baseline_rules
                        )
                    };
                    ui.label(RichText::new(cat_txt).small().color(pal.text_muted));

                    if self.state.batch_running {
                        ui.separator();
                        ui.spinner();
                        ui.label(
                            RichText::new(format!(
                                "{} ({})",
                                lang.pick("Executing batch...", "Đang thực thi hàng loạt..."),
                                self.state.batch_total_steps
                            ))
                            .small()
                            .color(pal.accent),
                        );
                        if ui.small_button(lang.pick("Cancel", "Hủy")).clicked() {
                            self.controller.send(UiCommand::CancelActiveBatch);
                        }
                    }
                });
            });

        // Left Sidebar Navigation
        egui::Panel::left("sidebar")
            .resizable(false)
            .exact_size(185.0)
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_sidebar)
                    .inner_margin(egui::Margin::symmetric(10, 12))
                    .stroke(egui::Stroke::new(1.0, pal.border)),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                let nav_items = [
                    (NavTab::Applications, lang.pick("Applications", "Ứng dụng")),
                    (NavTab::Debloat, lang.pick("Debloat", "Dọn Bloatware")),
                    (
                        NavTab::History,
                        lang.pick("History & Recovery", "Lịch sử & Phục hồi"),
                    ),
                    (NavTab::Wireless, lang.pick("Wireless ADB", "ADB Không dây")),
                    (NavTab::Settings, lang.pick("Settings", "Cài đặt")),
                ];

                for (tab, label) in nav_items {
                    let selected = self.state.active_tab == tab;
                    let fill = if selected {
                        pal.accent_soft
                    } else {
                        Color32::TRANSPARENT
                    };
                    let text_col = if selected {
                        pal.accent
                    } else {
                        pal.text_primary
                    };
                    let btn = egui::Button::new(RichText::new(label).color(text_col).strong())
                        .fill(fill)
                        .min_size(egui::vec2(164.0, 32.0));
                    if ui.add(btn).clicked() {
                        self.state.active_tab = tab;
                        self.state.filter_dirty = true;
                        if tab == NavTab::History {
                            self.controller.send(UiCommand::RefreshHistory);
                        }
                    }
                }

                ui.add_space(16.0);
                ui.separator();
                ui.add_space(6.0);

                // Safety health compact indicator
                if let Some(ref dyn_snap) = self.state.dynamic_protections {
                    let ok = dyn_snap.health.all_mandatory_verified();
                    ui.label(
                        RichText::new(lang.pick("Safety Shield", "Lá chắn An toàn"))
                            .small()
                            .strong()
                            .color(pal.text_muted),
                    );
                    let status_col = if ok { pal.success } else { pal.danger };
                    let status_lbl = if ok {
                        lang.pick("Dynamic Probes OK", "Bảo vệ động: OK")
                    } else {
                        lang.pick("FAIL-CLOSED ACTIVE", "KHÓA AN TOÀN (Fail-closed)")
                    };
                    ui.label(RichText::new(status_lbl).small().color(status_col));
                    if let Some(ref l) = dyn_snap.active_launcher {
                        ui.label(
                            RichText::new(format!("Home: {}", l.as_str()))
                                .small()
                                .color(pal.text_muted),
                        );
                    }
                    if let Some(ref i) = dyn_snap.active_ime {
                        ui.label(
                            RichText::new(format!("IME: {}", i.as_str()))
                                .small()
                                .color(pal.text_muted),
                        );
                    }
                }
            });

        // Main Central Panel
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_surface)
                    .inner_margin(egui::Margin::same(14)),
            )
            .show(ui, |ui| {
                // Global notification banners
                if self.state.unresolved_journal_count > 0 {
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(245, 158, 11, 28))
                        .stroke(egui::Stroke::new(1.0, pal.warning))
                        .corner_radius(6)
                        .inner_margin(8)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{} ({})",
                                        lang.pick(
                                            "Interrupted/Uncertain journal items detected for this device.",
                                            "Phát hiện tác vụ gián đoạn/chưa rõ kết quả trên thiết bị này."
                                        ),
                                        self.state.unresolved_journal_count
                                    ))
                                    .color(pal.warning)
                                    .strong(),
                                );
                                if ui
                                    .button(lang.pick("Reconcile Live State", "Đối chiếu thiết bị"))
                                    .clicked()
                                {
                                    self.controller.send(UiCommand::ReconcileJournal);
                                }
                            });
                        });
                    ui.add_space(6.0);
                }

                if let Some(err) = self.state.error_banner.clone() {
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(239, 68, 68, 24))
                        .stroke(egui::Stroke::new(1.0, pal.danger))
                        .corner_radius(6)
                        .inner_margin(8)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(err).color(pal.danger));
                                if ui.small_button("×").clicked() {
                                    self.state.error_banner = None;
                                }
                            });
                        });
                    ui.add_space(6.0);
                } else if let Some(msg) = self.state.status_banner.clone() {
                    egui::Frame::new()
                        .fill(pal.accent_soft)
                        .stroke(egui::Stroke::new(1.0, pal.accent))
                        .corner_radius(6)
                        .inner_margin(8)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(msg).color(pal.text_primary));
                                if ui.small_button("×").clicked() {
                                    self.state.status_banner = None;
                                }
                            });
                        });
                    ui.add_space(6.0);
                }

                match self.state.active_tab {
                    NavTab::Applications | NavTab::Debloat => {
                        packages::render_packages_view(ui, &mut self.state, &self.controller);
                    }
                    NavTab::History => {
                        history::render_history_view(ui, &self.state, &self.controller);
                    }
                    NavTab::Wireless => {
                        settings::render_wireless_view(ui, &mut self.state, &self.controller);
                    }
                    NavTab::Settings => {
                        let prev_theme = self.state.theme;
                        settings::render_settings_view(ui, &mut self.state, &self.controller);
                        if self.state.theme != prev_theme {
                            apply_theme(&ctx, self.state.theme);
                        }
                    }
                }
            });

        // Dry-Run Preview & Confirmation Modal
        dry_run::render_dry_run_modal(&ctx, &mut self.state, &self.controller);

        // Optional automated screenshot capture for verification
        self.handle_optional_screenshot(&ctx);
    }
}
