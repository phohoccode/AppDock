//! AppDock Desktop v2 — Thin Tauri v2 host over the shared Pure-Rust Core.
//!
//! Security & Architecture Invariants:
//! - Frontend is strictly untrusted: `ValidatedExecutionPlan` stays sealed inside Rust.
//! - Zero generic filesystem, shell, or HTTP plugin permissions exposed to JS.
//! - Custom `appdock-icon://` protocol serves strictly cached `64×64` PNG bytes (no path traversal).

pub mod bridge;
pub mod commands;
pub mod dto;

use bridge::{DesktopController, EventSink};
use std::sync::Arc;
use tauri::http::{Response, StatusCode};
use tauri::{AppHandle, Emitter, Manager};

struct TauriEventSink {
    app: AppHandle,
}

impl EventSink for TauriEventSink {
    fn emit_json(&self, event: &str, payload: serde_json::Value) {
        let _ = self.app.emit(event, payload);
    }
}

/// Starts the Tauri v2 desktop application.
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let res = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol("appdock-icon", |ctx, request, responder| {
            let icon_store = ctx
                .app_handle()
                .try_state::<DesktopController>()
                .map(|c| c.icon_store());
            let raw_path = request.uri().path().to_string();
            std::thread::spawn(move || {
                let resp = match icon_store {
                    Some(store) => match store.read_png_bytes_strict(&raw_path) {
                        Ok(bytes) => Response::builder()
                            .status(StatusCode::OK)
                            .header("Content-Type", "image/png")
                            .header("Cache-Control", "public, max-age=86400, immutable")
                            .body(bytes),
                        Err(403) => Response::builder()
                            .status(StatusCode::FORBIDDEN)
                            .body(Vec::new()),
                        Err(_) => Response::builder()
                            .status(StatusCode::NOT_FOUND)
                            .body(Vec::new()),
                    },
                    None => Response::builder()
                        .status(StatusCode::SERVICE_UNAVAILABLE)
                        .body(Vec::new()),
                };
                if let Ok(r) = resp {
                    responder.respond(r);
                }
            });
        })
        .setup(|app| {
            let sink: Arc<dyn EventSink> = Arc::new(TauriEventSink {
                app: app.handle().clone(),
            });
            let ctrl = DesktopController::spawn_default(sink).map_err(std::io::Error::other)?;
            app.manage(ctrl);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::refresh_devices,
            commands::select_device,
            commands::select_user,
            commands::inspect_package,
            commands::request_package_icon,
            commands::clear_icon_cache,
            commands::build_dry_run,
            commands::execute_plan,
            commands::cancel_active_batch,
            commands::capture_snapshot,
            commands::diff_snapshot,
            commands::export_recovery_scripts,
            commands::reconcile_journal,
            commands::build_undo,
            commands::refresh_history,
            commands::install_apks,
            commands::export_package_apk,
            commands::launch_package,
            commands::force_stop_package,
            commands::export_profile,
            commands::load_profile,
            commands::get_catalog_status,
            commands::download_uad_catalog,
            commands::import_uad_catalog,
            commands::set_external_catalog_enabled,
            commands::rollback_external_catalog,
            commands::remove_external_catalog,
            commands::connect_wifi,
            commands::pair_wireless,
            commands::discover_wireless_devices,
            commands::enable_usb_tcpip,
            commands::load_storage_overview,
            commands::load_risk_signals,
            commands::list_curated_profiles,
            commands::preview_curated_profile,
            commands::build_control_plan,
            commands::execute_control_plan,
            commands::open_app_info,
            commands::check_app_update,
            commands::probe_device_health,
            commands::find_popup_ad_culprit,
            commands::load_running_processes,
            commands::build_tweak_plan,
            commands::execute_tweak_plan,
            commands::batch_restrict_background,
            commands::capture_device_screenshot,
            commands::read_package_logcat,
        ])
        .run(tauri::generate_context!());

    if let Err(err) = res {
        tracing::error!("AppDock Desktop failed to launch: {err}");
    }
}
