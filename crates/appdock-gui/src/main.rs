#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use appdock_gui::AppDockApp;
use appdock_gui::state::NavTab;
use appdock_gui::views::LaunchOptions;
use std::path::PathBuf;
use std::time::Instant;

fn parse_cli_args() -> (Option<PathBuf>, Option<PathBuf>, NavTab) {
    let mut screenshot_out = None;
    let mut bench_perf_out = None;
    let mut initial_tab = NavTab::Applications;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--screenshot-out" {
            screenshot_out = args.next().map(PathBuf::from);
        } else if arg == "--bench-perf" {
            bench_perf_out = args.next().map(PathBuf::from);
        } else if arg == "--tab"
            && let Some(t) = args.next()
        {
            initial_tab = match t.as_str() {
                "catalogs" => NavTab::Catalogs,
                "profiles" => NavTab::Profiles,
                "history" => NavTab::History,
                "debloat" => NavTab::Debloat,
                "wireless" => NavTab::Wireless,
                "settings" => NavTab::Settings,
                _ => NavTab::Applications,
            };
        }
    }
    (screenshot_out, bench_perf_out, initial_tab)
}

fn main() -> eframe::Result {
    let process_start = Instant::now();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let (screenshot_out, bench_perf_out, initial_tab) = parse_cli_args();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("AppDock — Android Package Manager")
            .with_inner_size([1320.0, 820.0])
            .with_min_inner_size([960.0, 620.0]),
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
                    screenshot_out,
                    bench_perf_out,
                    initial_tab,
                },
            )
            .map_err(|e| {
                Box::new(std::io::Error::other(e)) as Box<dyn std::error::Error + Send + Sync>
            })?;
            Ok(Box::new(app))
        }),
    )
}
