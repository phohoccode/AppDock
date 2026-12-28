#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use appdock_gui::AppDockApp;
use std::path::PathBuf;

fn parse_screenshot_arg() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--screenshot-out" {
            return args.next().map(PathBuf::from);
        }
    }
    None
}

fn main() -> eframe::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let screenshot_out = parse_screenshot_arg();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("AppDock — Android Package Manager")
            .with_inner_size([1320.0, 820.0])
            .with_min_inner_size([960.0, 620.0]),
        ..eframe::NativeOptions::default()
    };

    eframe::run_native(
        "AppDock",
        options,
        Box::new(move |cc| {
            let app = AppDockApp::new(cc, screenshot_out).map_err(|e| {
                Box::new(std::io::Error::other(e)) as Box<dyn std::error::Error + Send + Sync>
            })?;
            Ok(Box::new(app))
        }),
    )
}
