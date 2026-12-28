#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use appdock_gui::AppDockApp;
use appdock_gui::i18n::Language;
use appdock_gui::state::{CategoryFilter, NavTab};
use appdock_gui::theme::ThemeMode;
use appdock_gui::views::LaunchOptions;
use std::path::PathBuf;
use std::time::Instant;

struct CliLaunchArgs {
    screenshot_out: Option<PathBuf>,
    bench_perf_out: Option<PathBuf>,
    initial_tab: NavTab,
    initial_category: CategoryFilter,
    initial_theme: ThemeMode,
    initial_lang: Language,
    window_size: [f32; 2],
}

fn parse_cli_args() -> CliLaunchArgs {
    let mut out = CliLaunchArgs {
        screenshot_out: None,
        bench_perf_out: None,
        initial_tab: NavTab::Apps,
        initial_category: CategoryFilter::All,
        initial_theme: ThemeMode::Light,
        initial_lang: Language::English,
        window_size: [1280.0, 800.0],
    };

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--screenshot-out" {
            out.screenshot_out = args.next().map(PathBuf::from);
        } else if arg == "--bench-perf" {
            out.bench_perf_out = args.next().map(PathBuf::from);
        } else if arg == "--tab"
            && let Some(t) = args.next()
        {
            match t.as_str() {
                "debloat" | "clean" => {
                    out.initial_tab = NavTab::Apps;
                    out.initial_category = CategoryFilter::SafeToClean;
                }
                "recovery" | "history" => out.initial_tab = NavTab::Recovery,
                "profiles" => out.initial_tab = NavTab::Profiles,
                "settings" | "catalogs" | "wireless" => out.initial_tab = NavTab::Settings,
                _ => out.initial_tab = NavTab::Apps,
            }
        } else if arg == "--theme"
            && let Some(mode) = args.next()
        {
            out.initial_theme = match mode.as_str() {
                "dark" => ThemeMode::Dark,
                _ => ThemeMode::Light,
            };
        } else if arg == "--lang"
            && let Some(l) = args.next()
        {
            out.initial_lang = match l.as_str() {
                "vi" | "vietnamese" => Language::Vietnamese,
                _ => Language::English,
            };
        } else if arg == "--window-size"
            && let Some(sz) = args.next()
            && let Some((w, h)) = sz.split_once('x')
            && let (Ok(wf), Ok(hf)) = (w.parse::<f32>(), h.parse::<f32>())
        {
            out.window_size = [wf.max(920.0), hf.max(620.0)];
        }
    }
    out
}

fn main() -> eframe::Result {
    let process_start = Instant::now();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = parse_cli_args();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("AppDock")
            .with_inner_size(cli.window_size)
            .with_min_inner_size([920.0, 620.0]),
        ..eframe::NativeOptions::default()
    };

    let gfx_init_start = Instant::now();
    eframe::run_native(
        "AppDock",
        options,
        Box::new(move |cc| {
            let app = AppDockApp::new(
                cc,
                LaunchOptions {
                    process_start,
                    gfx_init_start,
                    screenshot_out: cli.screenshot_out,
                    bench_perf_out: cli.bench_perf_out,
                    initial_tab: cli.initial_tab,
                    initial_category: cli.initial_category,
                    initial_theme: cli.initial_theme,
                    initial_lang: cli.initial_lang,
                },
            )
            .map_err(|e| {
                Box::new(std::io::Error::other(e)) as Box<dyn std::error::Error + Send + Sync>
            })?;
            Ok(Box::new(app))
        }),
    )
}
