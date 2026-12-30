//! Typed Tauri v2 IPC command surface.
//!
//! Every command validates untrusted frontend inputs in Rust before touching `appdock-core`.
//! Mutation commands NEVER accept raw ADB commands or forged plans — only opaque `plan_id`
//! tokens resolved against sealed `ValidatedExecutionPlan` values stored in Rust.

#![allow(clippy::needless_pass_by_value)]

use crate::bridge::{BackendCmd, DesktopController};
use crate::dto::{
    ApkPreInstallCheckDto, CatalogStatusDto, DryRunReportDto, DryRunRequestInput, ExecutePlanInput,
    ExportApkInput, InstallApksInput, UndoProposalDto, WirelessServiceDto,
};
use appdock_android::PackageId;
use std::path::PathBuf;
use tauri::State;

#[tauri::command]
pub fn refresh_devices(ctrl: State<'_, DesktopController>) -> Result<(), String> {
    ctrl.send(BackendCmd::RefreshDevices)
}

#[tauri::command]
pub fn select_device(
    ctrl: State<'_, DesktopController>,
    physical_serial: String,
) -> Result<(), String> {
    ctrl.send(BackendCmd::SelectDevice { physical_serial })
}

#[tauri::command]
pub fn select_user(ctrl: State<'_, DesktopController>, user_id: u32) -> Result<(), String> {
    ctrl.send(BackendCmd::SelectUser { user_id })
}

#[tauri::command]
pub fn inspect_package(
    ctrl: State<'_, DesktopController>,
    package_id: String,
) -> Result<(), String> {
    let pid = PackageId::parse(&package_id).map_err(|e| format!("Invalid package ID: {e}"))?;
    ctrl.send(BackendCmd::InspectPackage { package_id: pid })
}

#[tauri::command]
pub fn request_package_icon(
    ctrl: State<'_, DesktopController>,
    package_id: String,
    base_apk_path: String,
    force: bool,
) -> Result<(), String> {
    let pid = PackageId::parse(&package_id).map_err(|e| format!("Invalid package ID: {e}"))?;
    ctrl.send(BackendCmd::RequestPackageIcon {
        package_id: pid,
        base_apk_path,
        force,
    })
}

#[tauri::command]
pub async fn build_dry_run(
    ctrl: State<'_, DesktopController>,
    input: DryRunRequestInput,
) -> Result<DryRunReportDto, String> {
    ctrl.build_dry_run(input).await
}

#[tauri::command]
pub async fn execute_plan(
    ctrl: State<'_, DesktopController>,
    input: ExecutePlanInput,
) -> Result<(), String> {
    ctrl.execute_plan(input).await
}

#[tauri::command]
pub fn cancel_active_batch(ctrl: State<'_, DesktopController>) -> bool {
    ctrl.cancel_active_batch()
}

#[tauri::command]
pub fn reconcile_journal(ctrl: State<'_, DesktopController>) -> Result<(), String> {
    ctrl.send(BackendCmd::ReconcileJournal)
}

#[tauri::command]
pub async fn build_undo(
    ctrl: State<'_, DesktopController>,
    op_id: String,
) -> Result<UndoProposalDto, String> {
    ctrl.build_undo(op_id).await
}

#[tauri::command]
pub fn refresh_history(ctrl: State<'_, DesktopController>) -> Result<(), String> {
    ctrl.send(BackendCmd::RefreshHistory)
}

#[tauri::command]
pub async fn inspect_apk_for_install(
    ctrl: State<'_, DesktopController>,
    paths: Vec<String>,
) -> Result<ApkPreInstallCheckDto, String> {
    if paths.is_empty() {
        return Err("No APK files selected.".into());
    }
    ctrl.inspect_apk_for_install(paths.into_iter().map(PathBuf::from).collect())
        .await
}

#[tauri::command]
pub fn install_apks(
    ctrl: State<'_, DesktopController>,
    input: InstallApksInput,
) -> Result<(), String> {
    if input.paths.is_empty() {
        return Err("No APK files selected.".into());
    }
    ctrl.send(BackendCmd::InstallApks {
        paths: input.paths.into_iter().map(PathBuf::from).collect(),
        allow_downgrade: input.allow_downgrade,
        grant_runtime_permissions: input.grant_runtime_permissions,
    })
}

#[tauri::command]
pub fn export_package_apk(
    ctrl: State<'_, DesktopController>,
    input: ExportApkInput,
) -> Result<(), String> {
    let _ = PackageId::parse(&input.package_id).map_err(|e| format!("Invalid package ID: {e}"))?;
    ctrl.send(BackendCmd::ExportApk { input })
}

#[tauri::command]
pub fn launch_package(
    ctrl: State<'_, DesktopController>,
    package_id: String,
) -> Result<(), String> {
    let pid = PackageId::parse(&package_id).map_err(|e| format!("Invalid package ID: {e}"))?;
    ctrl.send(BackendCmd::LaunchPackage { package_id: pid })
}

#[tauri::command]
pub fn force_stop_package(
    ctrl: State<'_, DesktopController>,
    package_id: String,
) -> Result<(), String> {
    let pid = PackageId::parse(&package_id).map_err(|e| format!("Invalid package ID: {e}"))?;
    ctrl.send(BackendCmd::ForceStopPackage { package_id: pid })
}

#[tauri::command]
pub async fn get_catalog_status(
    ctrl: State<'_, DesktopController>,
) -> Result<CatalogStatusDto, String> {
    ctrl.get_catalog_status().await
}

#[tauri::command]
pub fn download_uad_catalog(
    ctrl: State<'_, DesktopController>,
    consent_acknowledged: bool,
) -> Result<(), String> {
    if !consent_acknowledged {
        return Err("Explicit GPL-3.0 consent is required before downloading UAD-NG.".into());
    }
    ctrl.send(BackendCmd::DownloadExternalUad {
        consent_acknowledged,
    })
}

#[tauri::command]
pub fn set_external_catalog_enabled(
    ctrl: State<'_, DesktopController>,
    enabled: bool,
) -> Result<(), String> {
    ctrl.send(BackendCmd::SetExternalCatalogEnabled { enabled })
}

#[tauri::command]
pub fn remove_external_catalog(ctrl: State<'_, DesktopController>) -> Result<(), String> {
    ctrl.send(BackendCmd::RemoveExternalCatalog)
}

#[tauri::command]
pub fn connect_wifi(ctrl: State<'_, DesktopController>, endpoint: String) -> Result<(), String> {
    let ep = endpoint.trim().to_string();
    if ep.is_empty() {
        return Err("Enter an IP:Port endpoint (for example 192.168.1.42:5555).".into());
    }
    ctrl.send(BackendCmd::ConnectWifi { endpoint: ep })
}

#[tauri::command]
pub fn pair_wireless(
    ctrl: State<'_, DesktopController>,
    endpoint: String,
    code: String,
) -> Result<(), String> {
    let ep = endpoint.trim().to_string();
    let c = code.trim().to_string();
    if ep.is_empty() || c.is_empty() {
        return Err("Enter both the pairing IP:Port and 6-digit pairing code.".into());
    }
    ctrl.send(BackendCmd::PairWireless {
        endpoint: ep,
        code: c,
    })
}

#[tauri::command]
pub async fn discover_wireless_devices(
    ctrl: State<'_, DesktopController>,
) -> Result<Vec<WirelessServiceDto>, String> {
    ctrl.discover_wireless_devices().await
}

#[tauri::command]
pub async fn build_control_plan(
    ctrl: State<'_, DesktopController>,
    input: crate::dto::ControlPlanRequestInput,
) -> Result<appdock_safety::ControlPlanPreview, String> {
    ctrl.build_control_plan(input).await
}

#[tauri::command]
pub async fn execute_control_plan(
    ctrl: State<'_, DesktopController>,
    input: crate::dto::ExecuteControlPlanInput,
) -> Result<String, String> {
    ctrl.execute_control_plan(input).await
}

#[tauri::command]
pub fn open_app_info(ctrl: State<'_, DesktopController>, package_id: String) -> Result<(), String> {
    let pid = PackageId::parse(&package_id).map_err(|e| format!("Invalid package ID: {e}"))?;
    ctrl.send(BackendCmd::OpenAppInfo { package_id: pid })
}

#[tauri::command]
pub async fn check_app_update(
    app: tauri::AppHandle,
    ctrl: State<'_, DesktopController>,
) -> Result<appdock_core::UpdateCheckResult, String> {
    let current_version = app.package_info().version.to_string();
    ctrl.check_app_update(current_version).await
}

/// Strictly allowlisted browser opener restricted to AppDock's official GitHub repository.
#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    const ALLOWED_BASE: &str = "https://github.com/phohoccode/AppDock";
    let trimmed = url.trim();
    let allowed = trimmed == ALLOWED_BASE || trimmed.starts_with(&format!("{ALLOWED_BASE}/"));
    let safe_chars = !trimmed.is_empty()
        && trimmed.len() <= 256
        && trimmed.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(
                    b,
                    b':' | b'/' | b'.' | b'-' | b'_' | b'~' | b'?' | b'=' | b'&' | b'#' | b'%'
                )
        });
    if !allowed || !safe_chars || trimmed.contains("..") {
        return Err("Refusing to open disallowed external URL.".to_string());
    }

    #[cfg(target_os = "windows")]
    let spawn_res = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", trimmed])
        .spawn();

    #[cfg(target_os = "macos")]
    let spawn_res = std::process::Command::new("open").arg(trimmed).spawn();

    #[cfg(all(unix, not(target_os = "macos")))]
    let spawn_res = std::process::Command::new("xdg-open").arg(trimmed).spawn();

    spawn_res
        .map(|_| ())
        .map_err(|e| format!("Failed to open browser: {e}"))
}

#[tauri::command]
pub async fn probe_device_health(
    ctrl: State<'_, DesktopController>,
) -> Result<appdock_android::DeviceHealthSnapshot, String> {
    ctrl.probe_device_health().await
}

#[tauri::command]
pub async fn find_popup_ad_culprit(
    ctrl: State<'_, DesktopController>,
) -> Result<appdock_android::ForegroundOverlayReport, String> {
    ctrl.find_popup_ad_culprit().await
}

#[tauri::command]
pub async fn load_running_processes(
    ctrl: State<'_, DesktopController>,
) -> Result<Vec<appdock_android::RunningProcessRam>, String> {
    ctrl.load_running_processes().await
}

#[tauri::command]
pub async fn build_tweak_plan(
    ctrl: State<'_, DesktopController>,
    action: appdock_safety::SystemTweakAction,
) -> Result<appdock_safety::TweakPlanPreview, String> {
    ctrl.build_tweak_plan(action).await
}

#[tauri::command]
pub async fn execute_tweak_plan(
    ctrl: State<'_, DesktopController>,
    plan_id: String,
) -> Result<(), String> {
    ctrl.execute_tweak_plan(plan_id).await
}

#[tauri::command]
pub async fn batch_restrict_background(
    ctrl: State<'_, DesktopController>,
    input: crate::dto::BatchRestrictInput,
) -> Result<crate::dto::BatchRestrictReportDto, String> {
    ctrl.batch_restrict_background(input).await
}

#[tauri::command]
pub async fn run_device_audit(
    ctrl: State<'_, DesktopController>,
) -> Result<crate::dto::DeviceLagAuditDto, String> {
    ctrl.run_device_audit().await
}

#[tauri::command]
pub async fn start_live_ad_trap(
    ctrl: State<'_, DesktopController>,
    duration_secs: Option<u32>,
) -> Result<(), String> {
    ctrl.start_live_ad_trap(duration_secs.unwrap_or(30)).await
}

#[tauri::command]
pub fn stop_live_ad_trap(ctrl: State<'_, DesktopController>) -> Result<(), String> {
    ctrl.stop_live_ad_trap()
}

#[tauri::command]
pub async fn start_qr_pairing(
    ctrl: State<'_, DesktopController>,
) -> Result<crate::dto::QrPairingSessionDto, String> {
    ctrl.start_qr_pairing().await
}

#[tauri::command]
pub fn cancel_qr_pairing(ctrl: State<'_, DesktopController>) -> Result<(), String> {
    ctrl.cancel_qr_pairing()
}

#[tauri::command]
pub async fn preview_tame_packages(
    ctrl: State<'_, DesktopController>,
    input: crate::dto::TamePackagesInput,
) -> Result<crate::dto::TamePreviewDto, String> {
    ctrl.preview_tame_packages(input).await
}

#[tauri::command]
pub async fn apply_tame_packages(
    ctrl: State<'_, DesktopController>,
    input: crate::dto::TamePackagesInput,
) -> Result<crate::dto::TameBatchReportDto, String> {
    ctrl.apply_tame_packages(input).await
}

#[tauri::command]
pub async fn untame_packages(
    ctrl: State<'_, DesktopController>,
    input: crate::dto::UntamePackagesInput,
) -> Result<crate::dto::UntameBatchReportDto, String> {
    ctrl.untame_packages(input).await
}

#[tauri::command]
pub async fn get_oem_assistant_report(
    ctrl: State<'_, DesktopController>,
) -> Result<appdock_core::OemAssistantReport, String> {
    ctrl.get_oem_assistant_report().await
}

#[tauri::command]
pub async fn run_post_debloat_health_check(
    ctrl: State<'_, DesktopController>,
) -> Result<appdock_core::PostDebloatHealthReport, String> {
    ctrl.run_post_debloat_health_check().await
}

#[tauri::command]
pub async fn start_culprit_bisect(
    ctrl: State<'_, DesktopController>,
    op_id: String,
) -> Result<crate::dto::BisectViewDto, String> {
    ctrl.start_culprit_bisect(op_id).await
}

#[tauri::command]
pub async fn advance_culprit_bisect(
    ctrl: State<'_, DesktopController>,
    session_id: String,
    verdict: String,
    note: Option<String>,
) -> Result<crate::dto::BisectViewDto, String> {
    ctrl.advance_culprit_bisect(session_id, verdict, note).await
}

#[tauri::command]
pub async fn continue_culprit_bisect_multi(
    ctrl: State<'_, DesktopController>,
    session_id: String,
) -> Result<crate::dto::BisectViewDto, String> {
    ctrl.continue_culprit_bisect_multi(session_id).await
}

#[tauri::command]
pub async fn cancel_culprit_bisect(
    ctrl: State<'_, DesktopController>,
    session_id: String,
) -> Result<crate::dto::BisectViewDto, String> {
    ctrl.cancel_culprit_bisect(session_id).await
}

#[tauri::command]
pub async fn resume_culprit_bisect(
    ctrl: State<'_, DesktopController>,
    session_id: String,
) -> Result<crate::dto::BisectViewDto, String> {
    ctrl.resume_culprit_bisect(session_id).await
}

#[tauri::command]
pub async fn list_culprit_bisect_sessions(
    ctrl: State<'_, DesktopController>,
) -> Result<Vec<crate::dto::BisectViewDto>, String> {
    ctrl.list_culprit_bisect_sessions().await
}

#[tauri::command]
pub async fn prepare_pre_ota_restore(
    ctrl: State<'_, DesktopController>,
    restore_mode: String,
    safety_mode: String,
) -> Result<crate::dto::PreOtaBackupDryRunDto, String> {
    ctrl.prepare_pre_ota_restore(restore_mode, safety_mode)
        .await
}

#[tauri::command]
pub async fn preview_post_ota_reapply(
    ctrl: State<'_, DesktopController>,
    snapshot_id: String,
    safety_mode: String,
    downgrade_system_uninstall: bool,
) -> Result<crate::dto::PostOtaReapplyDryRunDto, String> {
    ctrl.preview_post_ota_reapply(snapshot_id, safety_mode, downgrade_system_uninstall)
        .await
}

#[tauri::command]
pub async fn list_pre_ota_snapshots(
    ctrl: State<'_, DesktopController>,
) -> Result<Vec<crate::dto::SnapshotDto>, String> {
    ctrl.list_pre_ota_snapshots().await
}

#[tauri::command]
pub async fn run_multi_profile_audit(
    ctrl: State<'_, DesktopController>,
) -> Result<appdock_core::MultiProfileAuditReport, String> {
    ctrl.run_multi_profile_audit().await
}

#[tauri::command]
pub async fn inspect_tv_launcher_wizard(
    ctrl: State<'_, DesktopController>,
) -> Result<appdock_core::TvLauncherWizardReport, String> {
    ctrl.inspect_tv_launcher_wizard().await
}
