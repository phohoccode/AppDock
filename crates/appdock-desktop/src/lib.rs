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
use std::sync::atomic::{AtomicUsize, Ordering};
use tauri::http::{Response, StatusCode};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Semaphore;

const MAX_CONCURRENT_ICON_PROTOCOL_READS: usize = 16;
const MAX_PENDING_ICON_PROTOCOL_READS: usize = 256;

struct PendingProtocolGuard(Arc<AtomicUsize>);
impl Drop for PendingProtocolGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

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

    let protocol_sem = Arc::new(Semaphore::new(MAX_CONCURRENT_ICON_PROTOCOL_READS));
    let pending_protocol_reads = Arc::new(AtomicUsize::new(0));

    let res = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol(
            "appdock-icon",
            move |ctx, request, responder| {
                let icon_store = ctx
                    .app_handle()
                    .try_state::<DesktopController>()
                    .map(|c| c.icon_store());
                let raw_path = request.uri().path().to_string();

                // Backpressure guard: reject excessive queued icon requests instead of unbounded spawning.
                let prev = pending_protocol_reads.fetch_add(1, Ordering::AcqRel);
                if prev >= MAX_PENDING_ICON_PROTOCOL_READS {
                    pending_protocol_reads.fetch_sub(1, Ordering::AcqRel);
                    if let Ok(r) = Response::builder()
                        .status(StatusCode::SERVICE_UNAVAILABLE)
                        .body(Vec::new())
                    {
                        responder.respond(r);
                    }
                    return;
                }
                let guard = PendingProtocolGuard(Arc::clone(&pending_protocol_reads));
                let sem = Arc::clone(&protocol_sem);

                tauri::async_runtime::spawn(async move {
                    let _pending_guard = guard;
                    let resp = match (icon_store, sem.acquire_owned().await) {
                        (Some(store), Ok(_permit)) => {
                            let read_res = tauri::async_runtime::spawn_blocking(move || {
                                store.read_png_bytes_strict(&raw_path)
                            })
                            .await;
                            match read_res {
                                Ok(Ok(bytes)) => Response::builder()
                                    .status(StatusCode::OK)
                                    .header("Content-Type", "image/png")
                                    .header("Cache-Control", "public, max-age=86400, immutable")
                                    .body(bytes),
                                Ok(Err(403)) => Response::builder()
                                    .status(StatusCode::FORBIDDEN)
                                    .body(Vec::new()),
                                Ok(Err(_)) => Response::builder()
                                    .status(StatusCode::NOT_FOUND)
                                    .body(Vec::new()),
                                Err(_) => Response::builder()
                                    .status(StatusCode::SERVICE_UNAVAILABLE)
                                    .body(Vec::new()),
                            }
                        }
                        _ => Response::builder()
                            .status(StatusCode::SERVICE_UNAVAILABLE)
                            .body(Vec::new()),
                    };
                    if let Ok(r) = resp {
                        responder.respond(r);
                    }
                });
            },
        )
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
            commands::build_dry_run,
            commands::execute_plan,
            commands::cancel_active_batch,
            commands::reconcile_journal,
            commands::build_undo,
            commands::refresh_history,
            commands::inspect_apk_for_install,
            commands::install_apks,
            commands::export_package_apk,
            commands::launch_package,
            commands::force_stop_package,
            commands::get_catalog_status,
            commands::download_uad_catalog,
            commands::set_external_catalog_enabled,
            commands::remove_external_catalog,
            commands::connect_wifi,
            commands::pair_wireless,
            commands::discover_wireless_devices,
            commands::build_control_plan,
            commands::execute_control_plan,
            commands::open_app_info,
            commands::check_app_update,
            commands::open_external_url,
            commands::probe_device_health,
            commands::find_popup_ad_culprit,
            commands::load_running_processes,
            commands::build_tweak_plan,
            commands::execute_tweak_plan,
            commands::batch_restrict_background,
            commands::run_device_audit,
            commands::start_live_ad_trap,
            commands::stop_live_ad_trap,
            commands::start_qr_pairing,
            commands::cancel_qr_pairing,
            commands::preview_tame_packages,
            commands::apply_tame_packages,
            commands::untame_packages,
            commands::get_oem_assistant_report,
            commands::run_post_debloat_health_check,
            commands::start_culprit_bisect,
            commands::advance_culprit_bisect,
            commands::continue_culprit_bisect_multi,
            commands::cancel_culprit_bisect,
            commands::resume_culprit_bisect,
            commands::list_culprit_bisect_sessions,
            commands::prepare_pre_ota_restore,
            commands::preview_post_ota_reapply,
            commands::list_pre_ota_snapshots,
            commands::run_multi_profile_audit,
            commands::inspect_tv_launcher_wizard,
        ])
        .run(tauri::generate_context!());

    if let Err(err) = res {
        tracing::error!("AppDock Desktop failed to launch: {err}");
    }
}
