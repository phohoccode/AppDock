//! Typed Tauri v2 IPC command surface.
//!
//! Every command validates untrusted frontend inputs in Rust before touching `appdock-core`.
//! Mutation commands NEVER accept raw ADB commands or forged plans — only opaque `plan_id`
//! tokens resolved against sealed `ValidatedExecutionPlan` values stored in Rust.

#![allow(clippy::needless_pass_by_value)]

use crate::bridge::{BackendCmd, DesktopController};
use crate::dto::{
    CatalogStatusDto, DryRunReportDto, DryRunRequestInput, EnableTcpipInput, ExecutePlanInput,
    ExportApkInput, ExportProfileInput, InstallApksInput, ProfileEvalDto, SnapshotDiffDto,
    UndoProposalDto, WirelessServiceDto,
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
pub fn clear_icon_cache(ctrl: State<'_, DesktopController>) -> Result<(), String> {
    ctrl.send(BackendCmd::ClearIconCache)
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
pub fn capture_snapshot(ctrl: State<'_, DesktopController>, label: String) -> Result<(), String> {
    ctrl.send(BackendCmd::CaptureSnapshot { label })
}

#[tauri::command]
pub async fn diff_snapshot(
    ctrl: State<'_, DesktopController>,
    snapshot_id: String,
) -> Result<SnapshotDiffDto, String> {
    ctrl.diff_snapshot(snapshot_id).await
}

#[tauri::command]
pub fn export_recovery_scripts(
    ctrl: State<'_, DesktopController>,
    dest_dir: String,
) -> Result<(), String> {
    ctrl.send(BackendCmd::ExportRecoveryScripts {
        dest_dir: PathBuf::from(dest_dir),
    })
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
pub fn export_profile(
    ctrl: State<'_, DesktopController>,
    input: ExportProfileInput,
) -> Result<(), String> {
    ctrl.send(BackendCmd::ExportProfile { input })
}

#[tauri::command]
pub async fn load_profile(
    ctrl: State<'_, DesktopController>,
    path: String,
) -> Result<ProfileEvalDto, String> {
    ctrl.load_profile(PathBuf::from(path)).await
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
pub fn import_uad_catalog(
    ctrl: State<'_, DesktopController>,
    path: String,
    license_acknowledged: bool,
) -> Result<(), String> {
    if !license_acknowledged {
        return Err("Explicit GPL-3.0 consent is required before importing UAD-NG.".into());
    }
    ctrl.send(BackendCmd::ImportExternalUad {
        path: PathBuf::from(path),
        license_acknowledged,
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
pub fn rollback_external_catalog(ctrl: State<'_, DesktopController>) -> Result<(), String> {
    ctrl.send(BackendCmd::RollbackExternalCatalog)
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
pub async fn enable_usb_tcpip(
    ctrl: State<'_, DesktopController>,
    input: EnableTcpipInput,
) -> Result<String, String> {
    if !input.confirmed {
        return Err(
            "Explicit user confirmation is required before enabling ADB over TCP/IP.".into(),
        );
    }
    if input.port == 0 {
        return Err("TCP/IP port must be between 1 and 65535.".into());
    }
    ctrl.enable_usb_tcpip(input.port, input.confirmed).await
}

#[tauri::command]
pub async fn load_storage_overview(
    ctrl: State<'_, DesktopController>,
) -> Result<crate::dto::StorageOverviewDto, String> {
    ctrl.load_storage_overview().await
}

#[tauri::command]
pub async fn load_risk_signals(
    ctrl: State<'_, DesktopController>,
) -> Result<crate::dto::RiskSignalsDto, String> {
    ctrl.load_risk_signals().await
}

#[tauri::command]
pub async fn list_curated_profiles(
    ctrl: State<'_, DesktopController>,
) -> Result<Vec<appdock_core::CuratedProfileSummary>, String> {
    ctrl.list_curated_profiles().await
}

#[tauri::command]
pub async fn preview_curated_profile(
    ctrl: State<'_, DesktopController>,
    profile_id: String,
    mode: String,
    downgrade_system_uninstall: bool,
) -> Result<DryRunReportDto, String> {
    ctrl.preview_curated_profile(profile_id, mode, downgrade_system_uninstall)
        .await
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
    ctrl: State<'_, DesktopController>,
) -> Result<appdock_core::UpdateCheckResult, String> {
    ctrl.check_app_update().await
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
pub async fn capture_device_screenshot(
    ctrl: State<'_, DesktopController>,
    dest_path: String,
) -> Result<u64, String> {
    ctrl.capture_device_screenshot(PathBuf::from(dest_path))
        .await
}

#[tauri::command]
pub async fn read_package_logcat(
    ctrl: State<'_, DesktopController>,
    package_id: String,
    max_lines: u32,
) -> Result<String, String> {
    let pid = PackageId::parse(&package_id).map_err(|e| format!("Invalid package ID: {e}"))?;
    ctrl.read_package_logcat(pid, max_lines).await
}
