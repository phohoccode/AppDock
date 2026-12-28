//! Main Apple-style application shell:
//! - Uniform 34px Top Toolbar with official Lucide icons
//! - Clean 4-item macOS Sidebar with Lucide icons & calm Protection indicator
//! - Top-level Right Inspector sibling panel (zero overlap, always toggleable!)
//! - Zero technical bottom bar clutter (diagnostics live in Settings -> Diagnostics)

pub mod catalogs;
pub mod dry_run;
pub mod history;
pub mod packages;
pub mod profiles;
pub mod settings;

use crate::backend::{ActiveTaskKind, GuiController, UiCommand};
use crate::i18n::Language;
use crate::state::{AppState, CategoryFilter, NavTab};
use crate::theme::{Palette, ThemeMode, apply_theme, configure_unicode_fonts};
use crate::ui_kit::{
    CONTROL_H, app_icon, friendly_action_progress_verb, humanize_package_id, icon_label_job,
    icon_text, nav_item_button, pill_badge, primary_icon_button, secondary_icon_button, semibold,
    status_icon_row,
};
use appdock_adb::AdbConnectionKind;
use appdock_core::ApkInstallOptions;
use appdock_safety::SafetyMode;
use egui::{CornerRadius, Margin, Stroke, Vec2};
use lucide_icons::Icon;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct LaunchOptions {
    pub process_start: Instant,
    pub gfx_init_start: Instant,
    pub screenshot_out: Option<PathBuf>,
    pub bench_perf_out: Option<PathBuf>,
    pub initial_tab: NavTab,
    pub initial_category: CategoryFilter,
    pub initial_theme: ThemeMode,
    pub initial_lang: Language,
}

#[derive(Debug, Serialize)]
struct BenchPerfMetrics {
    backend: &'static str,
    adapter_info: String,
    process_startup_ms: f64,
    gfx_init_ms: f64,
    first_frame_ms: f64,
    first_packages_ms: f64,
    package_count: usize,
    frame_samples: usize,
    frame_p50_us: u64,
    frame_p95_us: u64,
    frame_p99_us: u64,
    search_filter_us: u64,
}

#[derive(Debug)]
struct BenchTracker {
    out_path: PathBuf,
    process_start: Instant,
    process_startup_ms: f64,
    gfx_init_ms: f64,
    adapter_info: String,
    first_frame_ms: Option<f64>,
    first_packages_ms: Option<f64>,
    frame_times_us: Vec<u64>,
    search_filter_us: Option<u64>,
    idle_started_at: Option<Instant>,
    written: bool,
}

#[derive(Debug)]
pub struct AppDockApp {
    pub state: AppState,
    controller: GuiController,
    screenshot_out: Option<PathBuf>,
    screenshot_started_at: Instant,
    screenshot_requested: bool,
    screenshot_saved: Arc<AtomicBool>,
    frames_after_load: u32,
    bench: Option<BenchTracker>,
}

impl AppDockApp {
    pub fn new(cc: &eframe::CreationContext<'_>, opts: LaunchOptions) -> Result<Self, String> {
        let now = Instant::now();
        let process_startup_ms = now.duration_since(opts.process_start).as_secs_f64() * 1000.0;
        let gfx_init_ms = now.duration_since(opts.gfx_init_start).as_secs_f64() * 1000.0;
        let adapter_info = detect_graphics_adapter(cc);

        configure_unicode_fonts(&cc.egui_ctx);
        apply_theme(&cc.egui_ctx, opts.initial_theme);

        let ctx_clone = cc.egui_ctx.clone();
        let repaint_cb: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            ctx_clone.request_repaint();
        });

        let controller = GuiController::spawn_default(repaint_cb)?;
        controller.send(UiCommand::RefreshDevices);

        let bench = opts.bench_perf_out.map(|out_path| BenchTracker {
            out_path,
            process_start: opts.process_start,
            process_startup_ms,
            gfx_init_ms,
            adapter_info,
            first_frame_ms: None,
            first_packages_ms: None,
            frame_times_us: Vec::with_capacity(64),
            search_filter_us: None,
            idle_started_at: None,
            written: false,
        });

        let state = AppState {
            active_tab: opts.initial_tab,
            category_filter: opts.initial_category,
            theme: opts.initial_theme,
            lang: opts.initial_lang,
            ..AppState::default()
        };
        Ok(Self {
            state,
            controller,
            screenshot_out: opts.screenshot_out,
            screenshot_started_at: Instant::now(),
            screenshot_requested: false,
            screenshot_saved: Arc::new(AtomicBool::new(false)),
            frames_after_load: 0,
            bench,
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
        if !self.state.rows.is_empty()
            || self.screenshot_started_at.elapsed() >= Duration::from_secs(8)
        {
            if self.frames_after_load == 0
                && std::env::var_os("APPDOCK_SCREENSHOT_SELECT_FIRST").is_some()
                && self.state.selected_packages.is_empty()
            {
                self.state.ensure_filtered();
                if let Some(&idx) = self.state.filtered_indices.iter().find(|&&i| {
                    self.state
                        .rows
                        .get(i)
                        .is_some_and(|r| !r.classification.safety_locked)
                }) {
                    let pid = self.state.rows[idx].package.package_id.clone();
                    self.state.selected_packages.insert(pid.clone());
                    self.state.focused_package = Some(pid);
                }
            }
            if self.frames_after_load == 0
                && std::env::var_os("APPDOCK_SCREENSHOT_SHOW_PROGRESS").is_some()
            {
                let sample_pkg = self
                    .state
                    .rows
                    .iter()
                    .find(|r| !r.classification.safety_locked)
                    .map(|r| r.package.package_id.clone());
                self.state.batch_progress = crate::state::BatchProgressState {
                    running: true,
                    preparing_snapshot: false,
                    cancel_requested: false,
                    current_step: 4,
                    total_steps: 14,
                    completed_steps: 3,
                    succeeded: 3,
                    failed: 0,
                    current_package: sample_pkg,
                    current_action: Some(appdock_safety::PackageAction::UninstallForUser {
                        keep_data: false,
                    }),
                };
            }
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
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }
}

impl eframe::App for AppDockApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let frame_start = Instant::now();
        let ctx = ui.ctx().clone();
        for ev in self.controller.drain_events() {
            self.state.apply_event(ev);
        }
        self.state.flush_pending_icon_uploads(&ctx);
        self.state.ensure_filtered();

        let pal = Palette::for_mode(self.state.theme);
        let lang = self.state.lang;

        // 1. Calm Top Toolbar (uniform 34px height across all controls!)
        egui::Panel::top("top_bar")
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_card)
                    .inner_margin(Margin::symmetric(16, 10))
                    .stroke(Stroke::new(1.0, pal.border)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;

                    // Device selector pill (explicit 34px height)
                    let selected_dev_label = self.state.active_device.as_ref().map_or_else(
                        || {
                            lang.pick("No Device Connected", "Chưa kết nối thiết bị")
                                .to_string()
                        },
                        |d| {
                            let conn = match d.connection {
                                AdbConnectionKind::Usb => "USB",
                                AdbConnectionKind::WifiTcpIp | AdbConnectionKind::WifiTls => {
                                    "Wi-Fi"
                                }
                            };
                            format!("{} · {conn}", d.display_name)
                        },
                    );
                    ui.scope(|ui| {
                        ui.spacing_mut().interact_size.y = CONTROL_H;
                        ui.spacing_mut().button_padding = Vec2::new(12.0, 0.0);
                        egui::ComboBox::from_id_salt("device_selector")
                            .selected_text(icon_label_job(
                                Some(Icon::Smartphone),
                                &selected_dev_label,
                                13.5,
                                pal.text_muted,
                                pal.text_primary,
                            ))
                            .width(230.0)
                            .show_ui(ui, |ui| {
                                for dev in &self.state.devices {
                                    let label = format!(
                                        "{} · Android {}",
                                        dev.primary.display_name, dev.primary.android_release
                                    );
                                    let is_cur = self.state.active_device.as_ref().is_some_and(
                                        |a| a.physical_serial == dev.primary.physical_serial,
                                    );
                                    if ui.selectable_label(is_cur, label).clicked() && !is_cur {
                                        self.state.loading_packages = true;
                                        self.state.focused_package = None;
                                        self.controller.send(UiCommand::SelectDevice {
                                            physical_serial: dev.primary.physical_serial.clone(),
                                        });
                                    }
                                }
                                if !self.state.devices.is_empty() {
                                    ui.separator();
                                }
                                if ui
                                    .selectable_label(
                                        false,
                                        lang.pick("Connect over Wi-Fi...", "Kết nối qua Wi-Fi..."),
                                    )
                                    .clicked()
                                {
                                    self.state.active_tab = NavTab::Settings;
                                }
                            });

                        // User / Profile selector (only when multi-user exists)
                        if self.state.users.len() > 1 {
                            let user_label = self
                                .state
                                .active_user_id
                                .and_then(|uid| self.state.users.iter().find(|u| u.id == uid))
                                .map_or_else(
                                    || lang.pick("Profile", "Hồ sơ").to_string(),
                                    |u| format!("{} ({})", u.name, u.id),
                                );
                            egui::ComboBox::from_id_salt("user_selector")
                                .selected_text(icon_label_job(
                                    Some(Icon::User),
                                    &user_label,
                                    13.5,
                                    pal.text_muted,
                                    pal.text_primary,
                                ))
                                .width(175.0)
                                .show_ui(ui, |ui| {
                                    for u in &self.state.users {
                                        let tag = if u.accessible {
                                            format!("{} (User {})", u.name, u.id)
                                        } else {
                                            format!("{} (User {} · Locked)", u.name, u.id)
                                        };
                                        let is_cur = self.state.active_user_id == Some(u.id);
                                        ui.add_enabled_ui(u.accessible, |ui| {
                                            if ui.selectable_label(is_cur, tag).clicked()
                                                && !is_cur
                                            {
                                                self.state.loading_packages = true;
                                                self.state.focused_package = None;
                                                self.state.selected_packages.clear();
                                                self.controller
                                                    .send(UiCommand::SelectUser { user_id: u.id });
                                            }
                                        });
                                    }
                                });
                        }
                    });

                    // Refresh reloads devices + active user's app list (and history on Recovery tab!)
                    ui.add_enabled_ui(!self.state.loading_packages, |ui| {
                        if secondary_icon_button(
                            ui,
                            pal,
                            Some(Icon::RefreshCw),
                            lang.pick("Refresh", "Làm mới"),
                        )
                        .on_hover_text(lang.pick(
                            "Rescan connected devices and app list",
                            "Quét lại thiết bị và danh sách ứng dụng",
                        ))
                        .clicked()
                        {
                            if self.state.active_device.is_some() {
                                self.state.loading_packages = true;
                            }
                            self.controller.send(UiCommand::RefreshDevices);
                            if self.state.active_tab == NavTab::Recovery {
                                self.controller.send(UiCommand::RefreshHistory);
                            }
                        }
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Primary CTA: Install APK
                        let can_install = self.state.active_device.is_some()
                            && !self.state.apk_install_running
                            && !self.state.batch_running
                            && !self.state.loading_packages;
                        ui.add_enabled_ui(can_install, |ui| {
                            if primary_icon_button(
                                ui,
                                pal,
                                Some(Icon::Plus),
                                lang.pick("Install APK", "Cài APK"),
                            )
                            .on_hover_text(lang.pick(
                                "Install .apk or split .apks / .xapk packages onto the active device",
                                "Cài đặt tệp .apk hoặc gói .apks / .xapk lên thiết bị đang chọn",
                            ))
                            .clicked()
                                && let Some(files) = rfd::FileDialog::new()
                                    .add_filter("Android Packages", &["apk", "apks", "xapk", "apkm"])
                                    .pick_files()
                            {
                                self.controller.send(UiCommand::InstallApks {
                                    paths: files,
                                    options: ApkInstallOptions::default(),
                                });
                            }
                        });

                        // Language quick switch
                        if secondary_icon_button(ui, pal, Some(Icon::Globe), lang.code())
                            .on_hover_text(lang.pick("Switch to Tiếng Việt", "Chuyển sang English"))
                            .clicked()
                        {
                            self.state.lang = match self.state.lang {
                                Language::English => Language::Vietnamese,
                                Language::Vietnamese => Language::English,
                            };
                        }

                        // Subtle Expert Mode pill ONLY when Expert Mode is enabled
                        if self.state.safety_mode == SafetyMode::Expert {
                            egui::Frame::new()
                                .fill(pal.warning_soft)
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.label(semibold(
                                        lang.pick("Expert Mode", "Chuyên gia"),
                                        12.5,
                                        pal.warning,
                                    ));
                                });
                        }
                    });
                });
            });

        // 2. Calm Lightweight Activity Strip (for quick tasks: safety check, export, snapshot, Wi-Fi)
        if !self.state.batch_progress.running
            && !self.state.apk_install_running
            && (self.state.dry_run_loading || self.state.active_task.is_some())
        {
            egui::Panel::bottom("active_task_bar")
                .frame(
                    egui::Frame::new()
                        .fill(pal.bg_card)
                        .inner_margin(Margin::symmetric(16, 9))
                        .stroke(Stroke::new(1.0, pal.border)),
                )
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        ui.add(egui::Spinner::new().size(16.0).color(pal.accent));
                        let label = if self.state.dry_run_loading {
                            lang.pick("Checking safety rules...", "Đang kiểm tra an toàn...")
                                .to_string()
                        } else if let Some(ref task) = self.state.active_task {
                            match task.kind {
                                ActiveTaskKind::SavingState => lang
                                    .pick("Saving app state...", "Đang lưu trạng thái ứng dụng...")
                                    .to_string(),
                                ActiveTaskKind::ExportingApk => {
                                    let name = task
                                        .subject
                                        .as_deref()
                                        .map(humanize_package_id)
                                        .unwrap_or_default();
                                    if name.is_empty() {
                                        lang.pick("Exporting APK...", "Đang xuất tệp APK...")
                                            .to_string()
                                    } else {
                                        format!(
                                            "{} {name}...",
                                            lang.pick("Exporting APK for", "Đang xuất APK:")
                                        )
                                    }
                                }
                                ActiveTaskKind::ConnectingWifi => {
                                    let ep = task.subject.as_deref().unwrap_or("");
                                    format!(
                                        "{} {ep}...",
                                        lang.pick("Connecting to", "Đang kết nối tới")
                                    )
                                }
                                ActiveTaskKind::PairingWifi => lang
                                    .pick("Pairing wireless device...", "Đang ghép đôi thiết bị...")
                                    .to_string(),
                                ActiveTaskKind::SyncingDevice => lang
                                    .pick(
                                        "Checking device state...",
                                        "Đang đối chiếu trạng thái thiết bị...",
                                    )
                                    .to_string(),
                            }
                        } else {
                            String::new()
                        };
                        ui.label(semibold(label, 13.5, pal.accent));
                    });
                });
        }

        // 3. Clean 4-Item Apple macOS Sidebar with Official Lucide Icons
        egui::Panel::left("sidebar")
            .resizable(false)
            .exact_size(206.0)
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_sidebar)
                    .inner_margin(Margin::symmetric(12, 16))
                    .stroke(Stroke::new(1.0, pal.border)),
            )
            .show(ui, |ui| {
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(semibold("AppDock", 18.0, pal.text_primary));
                });
                ui.add_space(16.0);

                ui.spacing_mut().item_spacing.y = 4.0;
                let nav_items = [
                    (
                        NavTab::Apps,
                        Icon::LayoutGrid,
                        lang.pick("Apps", "Ứng dụng"),
                    ),
                    (
                        NavTab::Recovery,
                        Icon::RotateCcw,
                        lang.pick("Recovery", "Khôi phục"),
                    ),
                    (
                        NavTab::Profiles,
                        Icon::Layers,
                        lang.pick("Profiles", "Cấu hình"),
                    ),
                    (
                        NavTab::Settings,
                        Icon::Settings,
                        lang.pick("Settings", "Cài đặt"),
                    ),
                ];

                for (tab, ic, label) in nav_items {
                    let selected = self.state.active_tab == tab;
                    if nav_item_button(ui, pal, selected, ic, label).clicked() {
                        self.state.active_tab = tab;
                        self.state.filter_dirty = true;
                        if tab == NavTab::Recovery {
                            self.controller.send(UiCommand::RefreshHistory);
                        }
                    }
                }

                // Calm footer anchored to bottom of sidebar
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(4.0);

                    if let Some(ref dyn_snap) = self.state.dynamic_protections {
                        let ok = dyn_snap.health.all_mandatory_verified();
                        let (ic, col, txt, txt_col) = if ok {
                            (
                                Icon::ShieldCheck,
                                pal.success,
                                lang.pick("Protection Active", "Đang bảo vệ"),
                                pal.text_muted,
                            )
                        } else {
                            (
                                Icon::ShieldAlert,
                                pal.danger,
                                lang.pick("Safety Lock On", "Khóa an toàn"),
                                pal.danger,
                            )
                        };
                        let hover = format!(
                            "{}\nHome: {}\nKeyboard: {}",
                            lang.pick(
                                "Critical system apps are automatically protected.",
                                "Các ứng dụng hệ thống thiết yếu luôn được bảo vệ tự động."
                            ),
                            dyn_snap
                                .active_launcher
                                .as_ref()
                                .map_or("—", |p| p.as_str()),
                            dyn_snap.active_ime.as_ref().map_or("—", |p| p.as_str()),
                        );
                        ui.scope(|ui| {
                            status_icon_row(ui, ic, col, txt, txt_col);
                        })
                        .response
                        .on_hover_text(hover);
                    }

                    if self.state.active_device.is_some() {
                        let txt = format!(
                            "{} {}",
                            self.state.counts.total,
                            lang.pick("apps ready", "ứng dụng")
                        );
                        status_icon_row(ui, Icon::Smartphone, pal.accent, &txt, pal.text_muted);
                    } else {
                        status_icon_row(
                            ui,
                            Icon::Smartphone,
                            pal.text_muted,
                            lang.pick("Waiting for device", "Chờ thiết bị"),
                            pal.text_muted,
                        );
                    }

                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(6.0);
                });
            });

        // 4. TOP-LEVEL Right Inspector Panel (ALWAYS honors `inspector_open` on Apps tab!)
        if self.state.active_tab == NavTab::Apps && self.state.inspector_open {
            let ideal_w = (ui.available_width() * 0.31).clamp(275.0, 360.0);
            egui::Panel::right("package_inspector")
                .resizable(false)
                .exact_size(ideal_w)
                .frame(
                    egui::Frame::new()
                        .fill(pal.bg_card)
                        .inner_margin(Margin::same(18))
                        .stroke(Stroke::new(1.0, pal.border)),
                )
                .show(ui, |ui| {
                    packages::render_inspector(ui, &mut self.state, &self.controller);
                });
        }

        // 5. Main Central Workspace
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(pal.bg_surface)
                    .inner_margin(Margin::symmetric(20, 16)),
            )
            .show(ui, |ui| {
                // Global calm notification banners
                if self.state.unresolved_journal_count > 0 {
                    egui::Frame::new()
                        .fill(pal.warning_soft)
                        .stroke(Stroke::new(1.0, pal.warning.gamma_multiply(0.45)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(semibold(
                                    format!(
                                        "{} ({})",
                                        lang.pick(
                                            "Some previous changes were interrupted.",
                                            "Một số thao tác trước đó bị gián đoạn."
                                        ),
                                        self.state.unresolved_journal_count
                                    ),
                                    13.5,
                                    pal.warning,
                                ));
                                if secondary_icon_button(
                                    ui,
                                    pal,
                                    Some(Icon::RefreshCw),
                                    lang.pick("Check Device", "Kiểm tra máy"),
                                )
                                .clicked()
                                {
                                    self.controller.send(UiCommand::ReconcileJournal);
                                }
                            });
                        });
                    ui.add_space(10.0);
                }

                if let Some(err) = self.state.error_banner.clone() {
                    egui::Frame::new()
                        .fill(pal.danger_soft)
                        .stroke(Stroke::new(1.0, pal.danger.gamma_multiply(0.4)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(err).size(13.5).color(pal.danger));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(icon_text(
                                                    Icon::X,
                                                    14.0,
                                                    pal.danger,
                                                ))
                                                .frame(false),
                                            )
                                            .clicked()
                                        {
                                            self.state.error_banner = None;
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(10.0);
                } else if let Some(msg) = self.state.status_banner.clone() {
                    egui::Frame::new()
                        .fill(pal.accent_soft)
                        .stroke(Stroke::new(1.0, pal.accent.gamma_multiply(0.35)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(msg).size(13.5).color(pal.text_primary),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(icon_text(
                                                    Icon::X,
                                                    14.0,
                                                    pal.text_muted,
                                                ))
                                                .frame(false),
                                            )
                                            .clicked()
                                        {
                                            self.state.status_banner = None;
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(10.0);
                }

                match self.state.active_tab {
                    NavTab::Apps => {
                        packages::render_packages_view(ui, &mut self.state, &self.controller);
                    }
                    NavTab::Recovery => {
                        history::render_history_view(ui, &mut self.state, &self.controller);
                    }
                    NavTab::Profiles => {
                        profiles::render_profiles_view(ui, &mut self.state, &self.controller);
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

        // Review Changes Confirmation Sheet
        dry_run::render_dry_run_modal(&ctx, &mut self.state, &self.controller);

        // Live Step-by-Step Progress Sheet (Batch Execution & APK Installation)
        render_progress_modal(&ctx, &mut self.state, &self.controller);

        // Optional automated screenshot capture
        self.handle_optional_screenshot(&ctx);

        // Optional performance telemetry harness (`--bench-perf <json>`)
        self.handle_bench_perf(&ctx, frame_start.elapsed().as_micros() as u64);
    }
}

impl AppDockApp {
    fn handle_bench_perf(&mut self, ctx: &egui::Context, frame_us: u64) {
        let Some(ref mut b) = self.bench else {
            return;
        };
        if b.first_frame_ms.is_none() {
            b.first_frame_ms = Some(b.process_start.elapsed().as_secs_f64() * 1000.0);
        }
        if self.state.rows.is_empty() {
            return;
        }
        if b.first_packages_ms.is_none() {
            b.first_packages_ms = Some(b.process_start.elapsed().as_secs_f64() * 1000.0);
        }

        if b.frame_times_us.len() < 60 {
            if b.frame_times_us.len() == 10 && b.search_filter_us.is_none() {
                let t = Instant::now();
                self.state.search_query = "android".into();
                self.state.filter_dirty = true;
                self.state.ensure_filtered();
                self.state.search_query.clear();
                self.state.filter_dirty = true;
                self.state.ensure_filtered();
                b.search_filter_us = Some(t.elapsed().as_micros() as u64);
            }
            b.frame_times_us.push(frame_us);
            ctx.request_repaint();
            return;
        }

        if !b.written {
            b.written = true;
            let mut sorted = b.frame_times_us.clone();
            sorted.sort_unstable();
            let pct = |p: usize| -> u64 {
                if sorted.is_empty() {
                    return 0;
                }
                let idx = ((sorted.len() - 1) * p) / 100;
                sorted[idx]
            };
            let metrics = BenchPerfMetrics {
                backend: active_graphics_backend_name(),
                adapter_info: b.adapter_info.clone(),
                process_startup_ms: b.process_startup_ms,
                gfx_init_ms: b.gfx_init_ms,
                first_frame_ms: b.first_frame_ms.unwrap_or(0.0),
                first_packages_ms: b.first_packages_ms.unwrap_or(0.0),
                package_count: self.state.rows.len(),
                frame_samples: sorted.len(),
                frame_p50_us: pct(50),
                frame_p95_us: pct(95),
                frame_p99_us: pct(99),
                search_filter_us: b.search_filter_us.unwrap_or(0),
            };
            if let Ok(json) = serde_json::to_vec_pretty(&metrics) {
                let _ = std::fs::write(&b.out_path, json);
            }
            b.idle_started_at = Some(Instant::now());
            ctx.request_repaint_after(Duration::from_millis(2500));
            return;
        }

        if let Some(t0) = b.idle_started_at
            && t0.elapsed() >= Duration::from_millis(2450)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

const fn active_graphics_backend_name() -> &'static str {
    "glow"
}

fn detect_graphics_adapter(cc: &eframe::CreationContext<'_>) -> String {
    if cc.gl.is_some() {
        return "OpenGL (glow)".to_string();
    }
    "Default".to_string()
}

/// Centered Apple-style Progress Sheet shown while executing batch changes or installing APKs.
/// Displays exact `completed / total` progress bar, active app icon + name, live tally pills,
/// and an immediately responsive Stop button (`controller.cancel_active_batch()`).
fn render_progress_modal(ctx: &egui::Context, state: &mut AppState, controller: &GuiController) {
    let show_batch = state.batch_progress.running;
    let show_install = state.apk_install_running;
    if !show_batch && !show_install {
        return;
    }

    let pal = Palette::for_mode(state.theme);
    let dark = state.theme == ThemeMode::Dark;
    let lang = state.lang;

    let title = if show_install {
        lang.pick("Installing APK", "Đang cài đặt APK")
    } else if state.batch_progress.preparing_snapshot {
        lang.pick("Preparing Changes", "Đang chuẩn bị")
    } else if let Some(act) = state.batch_progress.current_action {
        match act {
            appdock_safety::PackageAction::UninstallForUser { .. } => {
                lang.pick("Removing Apps", "Đang gỡ ứng dụng")
            }
            appdock_safety::PackageAction::Disable => {
                lang.pick("Disabling Apps", "Đang tắt ứng dụng")
            }
            appdock_safety::PackageAction::Enable => {
                lang.pick("Enabling Apps", "Đang bật lại ứng dụng")
            }
            appdock_safety::PackageAction::RestoreExisting => {
                lang.pick("Restoring Apps", "Đang khôi phục ứng dụng")
            }
            appdock_safety::PackageAction::UninstallSystemUpdate => {
                lang.pick("Resetting Updates", "Đang gỡ bản cập nhật")
            }
        }
    } else {
        lang.pick("Applying Changes", "Đang áp dụng thay đổi")
    };

    // Subtle dimmed modal scrim blocking accidental background clicks
    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::unique("progress_modal_scrim"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(72));
        });

    egui::Window::new(title)
        .order(egui::Order::Foreground)
        .fade_in(false)
        .collapsible(false)
        .resizable(false)
        .default_width(440.0)
        .min_width(420.0)
        .max_width(440.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(
            egui::Frame::window(&ctx.global_style())
                .fill(pal.bg_card)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(20)),
        )
        .show(ctx, |ui| {
            if show_install {
                let pkg_name = state.apk_install_label.as_deref().unwrap_or("package.apk");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.add(egui::Spinner::new().size(20.0).color(pal.accent));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(semibold(pkg_name, 14.5, pal.text_primary));
                        let sub = if state.apk_install_splits > 1 {
                            format!(
                                "{} ({} {})",
                                lang.pick(
                                    "Transferring and verifying package...",
                                    "Đang chuyển và xác minh gói cài đặt..."
                                ),
                                state.apk_install_splits,
                                lang.pick("files", "tệp")
                            )
                        } else {
                            lang.pick(
                                "Transferring and verifying package...",
                                "Đang chuyển và xác minh gói cài đặt...",
                            )
                            .to_string()
                        };
                        ui.label(egui::RichText::new(sub).size(12.5).color(pal.text_muted));
                    });
                });
                ui.add_space(12.0);
                ui.add(
                    egui::ProgressBar::new(0.5)
                        .animate(true)
                        .desired_height(7.0)
                        .fill(pal.accent)
                        .corner_radius(CornerRadius::same(4)),
                );
                return;
            }

            let bp = state.batch_progress.clone();
            let total = bp.total_steps.max(1);
            let done = bp.completed_steps.min(total);
            let active_step = bp.current_step.clamp(1, total);

            if bp.preparing_snapshot {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.add(egui::Spinner::new().size(18.0).color(pal.accent));
                    ui.label(semibold(
                        lang.pick(
                            "Saving app state before applying changes...",
                            "Đang lưu trạng thái ứng dụng trước khi thực hiện...",
                        ),
                        14.0,
                        pal.text_primary,
                    ));
                });
                ui.add_space(12.0);
                ui.add(
                    egui::ProgressBar::new(0.15)
                        .animate(true)
                        .desired_height(7.0)
                        .fill(pal.accent)
                        .corner_radius(CornerRadius::same(4)),
                );
            } else {
                let frac = (done as f32 / total as f32).clamp(0.0, 1.0);
                let pct = (frac * 100.0).round() as u32;

                // Top counter row: "Đang xử lý 3 / 14" ... "21%"
                ui.horizontal(|ui| {
                    let verb = bp.current_action.map_or_else(
                        || lang.pick("Processing", "Đang xử lý"),
                        |a| friendly_action_progress_verb(a, lang),
                    );
                    ui.label(semibold(
                        format!("{verb} {active_step} / {total}"),
                        14.5,
                        pal.text_primary,
                    ));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(semibold(format!("{pct}%"), 13.5, pal.accent));
                    });
                });

                ui.add_space(8.0);
                ui.add(
                    egui::ProgressBar::new(frac)
                        .desired_height(8.0)
                        .fill(pal.accent)
                        .corner_radius(CornerRadius::same(4)),
                );

                // Current app tile with icon + name
                if let Some(ref pid) = bp.current_package {
                    ui.add_space(12.0);
                    let friendly = humanize_package_id(pid.as_str());
                    egui::Frame::new()
                        .fill(pal.bg_surface)
                        .stroke(Stroke::new(1.0, pal.border))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(12, 9))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                app_icon(
                                    ui,
                                    pal,
                                    dark,
                                    state.icon_texture(pid),
                                    pid.as_str(),
                                    &friendly,
                                    None,
                                    28.0,
                                );
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.add(
                                        egui::Label::new(semibold(
                                            &friendly,
                                            14.0,
                                            pal.text_primary,
                                        ))
                                        .truncate(),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(pid.as_str())
                                                .size(12.0)
                                                .color(pal.text_muted),
                                        )
                                        .truncate(),
                                    );
                                });
                            });
                        });
                }

                // Live tally + Stop button
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    pill_badge(
                        ui,
                        &format!("{} {}", bp.succeeded, lang.pick("done", "thành công")),
                        pal.success,
                        pal.success_soft,
                    );
                    if bp.failed > 0 {
                        pill_badge(
                            ui,
                            &format!("{} {}", bp.failed, lang.pick("failed", "lỗi")),
                            pal.danger,
                            pal.danger_soft,
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let stopping = bp.cancel_requested;
                        ui.add_enabled_ui(!stopping, |ui| {
                            let lbl = if stopping {
                                lang.pick("Stopping...", "Đang dừng...")
                            } else {
                                lang.pick("Stop", "Dừng lại")
                            };
                            if secondary_icon_button(ui, pal, Some(Icon::X), lbl).clicked() {
                                controller.cancel_active_batch();
                                state.batch_progress.cancel_requested = true;
                            }
                        });
                    });
                });
            }
        });
}
