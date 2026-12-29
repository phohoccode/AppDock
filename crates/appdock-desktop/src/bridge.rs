//! Secure Tokio backend actor for AppDock Desktop v2.
//!
//! All business logic, ADB smart sockets, Safety Engine planning, sealed
//! `ValidatedExecutionPlan` storage, SQLite WAL journaling, and bounded icon
//! extraction live strictly in Rust — the React frontend is treated as untrusted.

use crate::dto::{
    ActiveTaskDto, AdTrapEventDto, AdTrapHitDto, ApkInstallStatusDto, BatchFinishedDto,
    BatchProgressDto, BatchRestrictErrorDto, BatchRestrictInput, BatchRestrictReportDto,
    CatalogInfoDto, CatalogStatusDto, ControlPlanRequestInput, CountsDto, CoverageDto, DeviceDto,
    DeviceLagAuditDto, DeviceSelectedDto, DevicesUpdatedDto, DryRunReportDto, DryRunRequestInput,
    DynamicProtectionDto, ExecuteControlPlanInput, ExecutePlanInput, ExportApkInput,
    ExportProfileInput, HistoryLoadedDto, HistoryOperationDto, IconEventDto, LagAuditItemDto,
    NoticeDto, OtaDriftDto, OtaDriftItemDto, PackageDeltaDto, PackageDetailsDto, PackageRowDto,
    PackageStoppedDto, PackagesLoadedDto, ProfileEvalDto, QrPairingSessionDto, QrPairingStatusDto,
    RiskSignalsDto, ServerInfoDto, SnapshotDiffDto, SnapshotDto, StorageOverviewDto,
    UndoProposalDto, UserDto, WirelessServiceDto, action_str, humanize_package_id,
    notice_from_export, notice_from_reconcile, notice_from_recovery_scripts, origin_str,
    parse_export_format, parse_package_action, parse_safety_mode, state_str, tier_str,
};
use appdock_adb::{
    AdbClient, AdbConnectionKind, AdbDeviceState, AdbTransport, QrPairingSession, QrPairingStage,
    discover_wireless_services, wait_for_qr_pairing_and_connect,
};
use appdock_android::{
    DeviceFingerprint, DeviceHealthSnapshot, DeviceRiskSignals, ForegroundOverlayReport,
    LogicalDevice, PackageId, PackageInstallState, PackageOrigin, RunningProcessRam,
    ScannedPackage, StandbyBucket, StorageOverview, capture_device_screenshot, deduplicate_devices,
    discover_users, inspect_package_details, probe_device_fingerprint, probe_device_health,
    probe_device_risk_signals, probe_live_foreground_and_overlays, probe_running_ram_processes,
    probe_running_services, probe_storage_overview, read_package_logcat, scan_packages_for_user,
};
use appdock_classify::{
    CatalogManager, ClassificationEngine, ClassificationTier, OFFICIAL_UAD_NG_JSON_URL,
    fetch_bounded_https,
};
use appdock_core::{
    APPDOCK_RELEASES_API_URL, AUTO_ICON_MAX_APK_USB_BYTES, AUTO_ICON_MAX_APK_WIFI_BYTES,
    ApkExporter, ApkInstallOptions, ApkInstallOutcome, ApkInstaller, BatchExecutor,
    CuratedProfileSummary, DeviceLockRegistry, DryRunPlanner, ExecutionOptions,
    ICON_CACHE_MAX_BYTES, ICON_CACHE_MAX_ENTRIES, MANUAL_ICON_MAX_APK_BYTES, ProfileEngine,
    RecoveryEngine, SinglePackageLiveState, SnapshotEngine, StepExecutionOutcome,
    UpdateCheckResult, analyze_app_risk, build_control_preview, build_tweak_preview,
    compute_icon_cache_key_scoped, detect_ota_drift, execute_control_plan, execute_tweak_plan,
    extract_icon_and_label_from_apk_file, extract_icon_from_split_apk_file, force_stop_package,
    launch_package, list_curated_profiles, load_cached_app_label, load_cached_icon_png_bytes,
    open_app_info_settings, parse_release_response_bytes, resolve_curated_profile_candidates,
    verify_device_physical_serial, verify_single_package_state,
};
use appdock_safety::{
    AppOpMode, ControlAcknowledgments, ControlAction, ControlPlanPreview,
    DynamicProtectionSnapshot, ManagedAppOp, OperationTarget, PackageAction, PlanItemRequest,
    PlanRequest, SystemTweakAction, TweakPlanPreview, ValidatedControlPlan, ValidatedExecutionPlan,
    ValidatedTweakPlan, probe_dynamic_protections, validate_control_plan, validate_tweak_plan,
};
use appdock_store::{AppDockStore, IconCacheEntry};
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};
use tokio::sync::{Semaphore, mpsc, oneshot};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

/// Event emitter abstraction so `DesktopController` is 100% testable without a Tauri window.
pub trait EventSink: Send + Sync + 'static {
    fn emit_json(&self, event: &str, payload: serde_json::Value);
}

#[derive(Debug)]
pub struct IconStore {
    icons_dir: Option<PathBuf>,
    /// Strictly maps validated 24-hex cache keys -> verified absolute PNG file paths inside `icons_dir`.
    allowed_files: StdMutex<HashMap<String, PathBuf>>,
}

impl IconStore {
    pub fn new(icons_dir: Option<PathBuf>) -> Self {
        Self {
            icons_dir,
            allowed_files: StdMutex::new(HashMap::new()),
        }
    }

    pub fn register(&self, key: String, path: PathBuf) {
        if !is_valid_icon_cache_key(&key) {
            return;
        }
        if let Some(ref base) = self.icons_dir {
            let expected = base.join(format!("{key}.png"));
            if path != expected {
                return;
            }
        }
        let mut map = self
            .allowed_files
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.insert(key, path);
    }

    pub fn clear(&self) {
        let mut map = self
            .allowed_files
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.clear();
    }

    /// Strict custom-protocol lookup: rejects ANY path traversal, non-hex key, or unregistered path.
    pub fn read_png_bytes_strict(&self, raw_key: &str) -> Result<Vec<u8>, u16> {
        let trimmed = raw_key.trim_start_matches('/');
        if !is_valid_icon_cache_key(trimmed) {
            return Err(403);
        }
        let path = {
            let map = self
                .allowed_files
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            map.get(trimmed).cloned()
        };
        let Some(p) = path else {
            return Err(404);
        };
        // Double-check parent containment inside icons_dir.
        if let Some(ref base) = self.icons_dir
            && p.parent() != Some(base.as_path())
        {
            return Err(403);
        }
        load_cached_icon_png_bytes(&p).ok_or(404)
    }
}

/// Validates that an icon protocol key is strictly 24 lowercase hex characters (zero traversal possible).
pub fn is_valid_icon_cache_key(key: &str) -> bool {
    key.len() == 24
        && key
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(Debug)]
pub enum BackendCmd {
    RefreshDevices,
    SelectDevice {
        physical_serial: String,
    },
    SelectUser {
        user_id: u32,
    },
    InspectPackage {
        package_id: PackageId,
    },
    RequestPackageIcon {
        package_id: PackageId,
        base_apk_path: String,
        force: bool,
    },
    ClearIconCache,
    BuildDryRun {
        input: DryRunRequestInput,
        reply: oneshot::Sender<Result<DryRunReportDto, String>>,
    },
    ExecutePlan {
        input: ExecutePlanInput,
        reply: oneshot::Sender<Result<(), String>>,
    },
    CaptureSnapshot {
        label: String,
    },
    DiffSnapshot {
        snapshot_id: String,
        reply: oneshot::Sender<Result<SnapshotDiffDto, String>>,
    },
    ExportRecoveryScripts {
        dest_dir: PathBuf,
    },
    ReconcileJournal,
    BuildUndo {
        op_id: String,
        reply: oneshot::Sender<Result<UndoProposalDto, String>>,
    },
    RefreshHistory,
    InstallApks {
        paths: Vec<PathBuf>,
        allow_downgrade: bool,
        grant_runtime_permissions: bool,
    },
    ExportApk {
        input: ExportApkInput,
    },
    LaunchPackage {
        package_id: PackageId,
    },
    ForceStopPackage {
        package_id: PackageId,
    },
    ExportProfile {
        input: ExportProfileInput,
    },
    LoadProfile {
        path: PathBuf,
        reply: oneshot::Sender<Result<ProfileEvalDto, String>>,
    },
    DownloadExternalUad {
        consent_acknowledged: bool,
    },
    ImportExternalUad {
        path: PathBuf,
        license_acknowledged: bool,
    },
    SetExternalCatalogEnabled {
        enabled: bool,
    },
    RollbackExternalCatalog,
    RemoveExternalCatalog,
    ConnectWifi {
        endpoint: String,
    },
    PairWireless {
        endpoint: String,
        code: String,
    },
    DiscoverWireless {
        reply: oneshot::Sender<Result<Vec<WirelessServiceDto>, String>>,
    },
    EnableUsbTcpip {
        port: u16,
        confirmed: bool,
        reply: oneshot::Sender<Result<String, String>>,
    },
    GetCatalogStatus {
        reply: oneshot::Sender<CatalogStatusDto>,
    },
    LoadStorageOverview {
        reply: oneshot::Sender<Result<StorageOverviewDto, String>>,
    },
    LoadRiskSignals {
        reply: oneshot::Sender<Result<RiskSignalsDto, String>>,
    },
    ListCuratedProfiles {
        reply: oneshot::Sender<Vec<CuratedProfileSummary>>,
    },
    PreviewCuratedProfile {
        profile_id: String,
        mode: String,
        downgrade_system_uninstall: bool,
        reply: oneshot::Sender<Result<DryRunReportDto, String>>,
    },
    BuildControlPlan {
        input: ControlPlanRequestInput,
        reply: oneshot::Sender<Result<ControlPlanPreview, String>>,
    },
    ExecuteControlPlan {
        input: ExecuteControlPlanInput,
        reply: oneshot::Sender<Result<String, String>>,
    },
    OpenAppInfo {
        package_id: PackageId,
    },
    CheckAppUpdate {
        current_version: String,
        reply: oneshot::Sender<Result<UpdateCheckResult, String>>,
    },
    ProbeDeviceHealth {
        reply: oneshot::Sender<Result<DeviceHealthSnapshot, String>>,
    },
    FindPopupAdCulprit {
        reply: oneshot::Sender<Result<ForegroundOverlayReport, String>>,
    },
    LoadRunningProcesses {
        reply: oneshot::Sender<Result<Vec<RunningProcessRam>, String>>,
    },
    BuildTweakPlan {
        action: SystemTweakAction,
        reply: oneshot::Sender<Result<TweakPlanPreview, String>>,
    },
    ExecuteTweakPlan {
        plan_id: String,
        reply: oneshot::Sender<Result<(), String>>,
    },
    BatchRestrictBackground {
        input: BatchRestrictInput,
        reply: oneshot::Sender<Result<BatchRestrictReportDto, String>>,
    },
    CaptureDeviceScreenshot {
        dest_path: PathBuf,
        reply: oneshot::Sender<Result<u64, String>>,
    },
    ReadPackageLogcat {
        package_id: PackageId,
        max_lines: u32,
        reply: oneshot::Sender<Result<String, String>>,
    },
    RunDeviceAudit {
        reply: oneshot::Sender<Result<DeviceLagAuditDto, String>>,
    },
    StartLiveAdTrap {
        duration_secs: u32,
        reply: oneshot::Sender<Result<(), String>>,
    },
    StopLiveAdTrap,
    StartQrPairing {
        reply: oneshot::Sender<Result<QrPairingSessionDto, String>>,
    },
    CancelQrPairing,
}

pub struct DesktopController {
    cmd_tx: mpsc::UnboundedSender<BackendCmd>,
    active_view_gen: Arc<AtomicU64>,
    active_batch_cancel: Arc<StdMutex<Option<CancellationToken>>>,
    shutdown_cancel: CancellationToken,
    icon_store: Arc<IconStore>,
    _runtime: Option<tokio::runtime::Runtime>,
}

impl Drop for DesktopController {
    fn drop(&mut self) {
        self.shutdown_cancel.cancel();
    }
}

impl std::fmt::Debug for DesktopController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DesktopController")
            .field(
                "active_view_gen",
                &self.active_view_gen.load(Ordering::SeqCst),
            )
            .finish_non_exhaustive()
    }
}

impl DesktopController {
    /// Spawns the production multi-threaded Tokio backend connected to the local ADB smart socket.
    pub fn spawn_default(sink: Arc<dyn EventSink>) -> Result<Self, String> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(|e| format!("Failed to create Tokio runtime: {e}"))?;

        let db_path = appdock_store::default_db_path();
        let store = AppDockStore::open(&db_path)
            .map_err(|e| format!("Failed to open SQLite store '{}': {e}", db_path.display()))?;
        let catalog_mgr = CatalogManager::open_default()
            .map_err(|e| format!("Failed to open catalog manager: {e}"))?;
        let classify = catalog_mgr.build_engine();
        let adb = Arc::new(AdbClient::default());
        let icons_dir = Some(appdock_store::icons_cache_dir());

        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let active_view_gen = Arc::new(AtomicU64::new(0));
        let active_batch_cancel = Arc::new(StdMutex::new(None));
        let shutdown_cancel = CancellationToken::new();
        let icon_store = Arc::new(IconStore::new(icons_dir.clone()));

        let actor = DesktopActor::new(
            adb.clone(),
            Some(Arc::clone(&adb)),
            store,
            Some(db_path),
            icons_dir,
            Arc::clone(&icon_store),
            Some(catalog_mgr),
            classify,
            sink,
            Arc::clone(&active_view_gen),
            Arc::clone(&active_batch_cancel),
            cmd_tx.clone(),
        );
        rt.spawn(actor.run(cmd_rx));
        rt.spawn(run_device_hotplug_tracker(
            adb,
            cmd_tx.clone(),
            shutdown_cancel.clone(),
        ));

        Ok(Self {
            cmd_tx,
            active_view_gen,
            active_batch_cancel,
            shutdown_cancel,
            icon_store,
            _runtime: Some(rt),
        })
    }

    /// Spawns the backend on an existing Tokio runtime with injected `AdbTransport` & `AppDockStore`
    /// for automated IPC security & Mock ADB integration tests.
    pub fn spawn_for_tests(
        transport: Arc<dyn AdbTransport>,
        store: AppDockStore,
        classify: ClassificationEngine,
        icons_dir: Option<PathBuf>,
        sink: Arc<dyn EventSink>,
    ) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let active_view_gen = Arc::new(AtomicU64::new(0));
        let active_batch_cancel = Arc::new(StdMutex::new(None));
        let shutdown_cancel = CancellationToken::new();
        let icon_store = Arc::new(IconStore::new(icons_dir.clone()));

        let actor = DesktopActor::new(
            transport,
            None,
            store,
            None,
            icons_dir,
            Arc::clone(&icon_store),
            None,
            classify,
            sink,
            Arc::clone(&active_view_gen),
            Arc::clone(&active_batch_cancel),
            cmd_tx.clone(),
        );
        tokio::spawn(actor.run(cmd_rx));

        Self {
            cmd_tx,
            active_view_gen,
            active_batch_cancel,
            shutdown_cancel,
            icon_store,
            _runtime: None,
        }
    }

    /// Spawns the backend on an existing Tokio runtime with a concrete [`AdbClient`]
    /// (supporting `track_devices` hotplug, `enable_tcpip`, and wireless commands) for tests.
    pub fn spawn_for_tests_with_adb(
        adb: Arc<AdbClient>,
        store: AppDockStore,
        classify: ClassificationEngine,
        icons_dir: Option<PathBuf>,
        sink: Arc<dyn EventSink>,
        enable_hotplug_tracker: bool,
    ) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let active_view_gen = Arc::new(AtomicU64::new(0));
        let active_batch_cancel = Arc::new(StdMutex::new(None));
        let shutdown_cancel = CancellationToken::new();
        let icon_store = Arc::new(IconStore::new(icons_dir.clone()));

        let actor = DesktopActor::new(
            adb.clone(),
            Some(Arc::clone(&adb)),
            store,
            None,
            icons_dir,
            Arc::clone(&icon_store),
            None,
            classify,
            sink,
            Arc::clone(&active_view_gen),
            Arc::clone(&active_batch_cancel),
            cmd_tx.clone(),
        );
        tokio::spawn(actor.run(cmd_rx));
        if enable_hotplug_tracker {
            tokio::spawn(run_device_hotplug_tracker(
                adb,
                cmd_tx.clone(),
                shutdown_cancel.clone(),
            ));
        }

        Self {
            cmd_tx,
            active_view_gen,
            active_batch_cancel,
            shutdown_cancel,
            icon_store,
            _runtime: None,
        }
    }

    pub fn send(&self, cmd: BackendCmd) -> Result<(), String> {
        self.cmd_tx
            .send(cmd)
            .map_err(|_| "AppDock backend channel closed".to_string())
    }

    /// Immediately signals cooperative cancellation to any in-flight batch/install operation
    /// without waiting behind `cmd_rx`.
    pub fn cancel_active_batch(&self) -> bool {
        let guard = self
            .active_batch_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(ref token) = *guard {
            token.cancel();
            return true;
        }
        false
    }

    pub fn icon_store(&self) -> Arc<IconStore> {
        Arc::clone(&self.icon_store)
    }

    pub fn current_view_gen(&self) -> u64 {
        self.active_view_gen.load(Ordering::SeqCst)
    }

    pub async fn build_dry_run(
        &self,
        input: DryRunRequestInput,
    ) -> Result<DryRunReportDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::BuildDryRun { input, reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before Dry Run finished".to_string())?
    }

    pub async fn execute_plan(&self, input: ExecutePlanInput) -> Result<(), String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::ExecutePlan { input, reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before execution finished".to_string())?
    }

    pub async fn diff_snapshot(&self, snapshot_id: String) -> Result<SnapshotDiffDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::DiffSnapshot {
            snapshot_id,
            reply: tx,
        })?;
        rx.await
            .map_err(|_| "Backend closed before snapshot diff finished".to_string())?
    }

    pub async fn build_undo(&self, op_id: String) -> Result<UndoProposalDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::BuildUndo { op_id, reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before undo proposal finished".to_string())?
    }

    pub async fn load_profile(&self, path: PathBuf) -> Result<ProfileEvalDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::LoadProfile { path, reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before profile load finished".to_string())?
    }

    pub async fn get_catalog_status(&self) -> Result<CatalogStatusDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::GetCatalogStatus { reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before catalog status returned".to_string())
    }

    pub async fn discover_wireless_devices(&self) -> Result<Vec<WirelessServiceDto>, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::DiscoverWireless { reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before wireless discovery finished".to_string())?
    }

    pub async fn enable_usb_tcpip(&self, port: u16, confirmed: bool) -> Result<String, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::EnableUsbTcpip {
            port,
            confirmed,
            reply: tx,
        })?;
        rx.await
            .map_err(|_| "Backend closed before TCP/IP enable finished".to_string())?
    }

    pub async fn load_storage_overview(&self) -> Result<StorageOverviewDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::LoadStorageOverview { reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before storage overview finished".to_string())?
    }

    pub async fn load_risk_signals(&self) -> Result<RiskSignalsDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::LoadRiskSignals { reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before risk scan finished".to_string())?
    }

    pub async fn list_curated_profiles(&self) -> Result<Vec<CuratedProfileSummary>, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::ListCuratedProfiles { reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before curated profiles loaded".to_string())
    }

    pub async fn preview_curated_profile(
        &self,
        profile_id: String,
        mode: String,
        downgrade_system_uninstall: bool,
    ) -> Result<DryRunReportDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::PreviewCuratedProfile {
            profile_id,
            mode,
            downgrade_system_uninstall,
            reply: tx,
        })?;
        rx.await
            .map_err(|_| "Backend closed before profile preview finished".to_string())?
    }

    pub async fn build_control_plan(
        &self,
        input: ControlPlanRequestInput,
    ) -> Result<ControlPlanPreview, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::BuildControlPlan { input, reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before control preview finished".to_string())?
    }

    pub async fn execute_control_plan(
        &self,
        input: ExecuteControlPlanInput,
    ) -> Result<String, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::ExecuteControlPlan { input, reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before control execution finished".to_string())?
    }

    pub async fn check_app_update(
        &self,
        current_version: String,
    ) -> Result<UpdateCheckResult, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::CheckAppUpdate {
            current_version,
            reply: tx,
        })?;
        rx.await
            .map_err(|_| "Backend closed before update check finished".to_string())?
    }

    pub async fn probe_device_health(&self) -> Result<DeviceHealthSnapshot, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::ProbeDeviceHealth { reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before device health probe finished".to_string())?
    }

    pub async fn find_popup_ad_culprit(&self) -> Result<ForegroundOverlayReport, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::FindPopupAdCulprit { reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before foreground probe finished".to_string())?
    }

    pub async fn load_running_processes(&self) -> Result<Vec<RunningProcessRam>, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::LoadRunningProcesses { reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before RAM process probe finished".to_string())?
    }

    pub async fn build_tweak_plan(
        &self,
        action: SystemTweakAction,
    ) -> Result<TweakPlanPreview, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::BuildTweakPlan { action, reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before tweak preview finished".to_string())?
    }

    pub async fn execute_tweak_plan(&self, plan_id: String) -> Result<(), String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::ExecuteTweakPlan { plan_id, reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before tweak execution finished".to_string())?
    }

    pub async fn batch_restrict_background(
        &self,
        input: BatchRestrictInput,
    ) -> Result<BatchRestrictReportDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::BatchRestrictBackground { input, reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before batch restrict finished".to_string())?
    }

    pub async fn capture_device_screenshot(&self, dest_path: PathBuf) -> Result<u64, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::CaptureDeviceScreenshot {
            dest_path,
            reply: tx,
        })?;
        rx.await
            .map_err(|_| "Backend closed before screenshot finished".to_string())?
    }

    pub async fn read_package_logcat(
        &self,
        package_id: PackageId,
        max_lines: u32,
    ) -> Result<String, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::ReadPackageLogcat {
            package_id,
            max_lines,
            reply: tx,
        })?;
        rx.await
            .map_err(|_| "Backend closed before logcat read finished".to_string())?
    }

    pub async fn run_device_audit(&self) -> Result<DeviceLagAuditDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::RunDeviceAudit { reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before device audit finished".to_string())?
    }

    pub async fn start_live_ad_trap(&self, duration_secs: u32) -> Result<(), String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::StartLiveAdTrap {
            duration_secs,
            reply: tx,
        })?;
        rx.await
            .map_err(|_| "Backend closed before ad trap started".to_string())?
    }

    pub fn stop_live_ad_trap(&self) -> Result<(), String> {
        self.send(BackendCmd::StopLiveAdTrap)
    }

    pub async fn start_qr_pairing(&self) -> Result<QrPairingSessionDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::StartQrPairing { reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before QR pairing started".to_string())?
    }

    pub fn cancel_qr_pairing(&self) -> Result<(), String> {
        self.send(BackendCmd::CancelQrPairing)
    }
}

/// Persistent `host:track-devices-l` hotplug watcher that notifies [`DesktopActor`]
/// whenever USB/Wi-Fi devices attach, detach, or change authorization state.
async fn run_device_hotplug_tracker(
    adb: Arc<AdbClient>,
    cmd_tx: mpsc::UnboundedSender<BackendCmd>,
    shutdown: CancellationToken,
) {
    let mut backoff = Duration::from_millis(500);
    let mut last_sig: Option<Vec<(String, AdbDeviceState)>> = None;

    while !shutdown.is_cancelled() {
        if let Ok(mut rx) = adb.track_devices(shutdown.clone()).await {
            backoff = Duration::from_millis(500);
            while !shutdown.is_cancelled() {
                let next = tokio::select! {
                    biased;
                    () = shutdown.cancelled() => break,
                    item = rx.recv() => item,
                };
                match next {
                    Some(Ok(entries)) => {
                        let mut sig: Vec<(String, AdbDeviceState)> =
                            entries.into_iter().map(|e| (e.serial, e.state)).collect();
                        sig.sort_by(|a, b| a.0.cmp(&b.0));
                        let changed = last_sig.as_ref().is_some_and(|prev| prev != &sig);
                        last_sig = Some(sig);
                        if changed && cmd_tx.send(BackendCmd::RefreshDevices).is_err() {
                            return;
                        }
                    }
                    Some(Err(_)) | None => {
                        break;
                    }
                }
            }
        }

        if shutdown.is_cancelled() || cmd_tx.is_closed() {
            break;
        }
        tokio::select! {
            biased;
            () = shutdown.cancelled() => break,
            () = tokio::time::sleep(backoff) => {}
        }
        backoff = (backoff * 2).min(Duration::from_secs(3));
    }
}

struct DesktopActor {
    transport: Arc<dyn AdbTransport>,
    raw_adb: Option<Arc<AdbClient>>,
    store: AppDockStore,
    db_path: Option<PathBuf>,
    icons_dir: Option<PathBuf>,
    icon_store: Arc<IconStore>,
    locks: DeviceLockRegistry,
    catalog_mgr: Option<CatalogManager>,
    classify: ClassificationEngine,
    sink: Arc<dyn EventSink>,
    active_view_gen: Arc<AtomicU64>,
    session_gen: Arc<AtomicU64>,
    inspect_sem: Arc<Semaphore>,
    stat_sem: Arc<Semaphore>,
    icon_sem: Arc<Semaphore>,
    warmup_sem: Arc<Semaphore>,

    devices: Vec<LogicalDevice>,
    selected_device: Option<DeviceFingerprint>,
    selected_user_id: Option<u32>,
    last_dynamic: Option<DynamicProtectionSnapshot>,
    last_packages: Vec<ScannedPackage>,
    /// Resolved real APK labels cached for the active device (`package_id -> label`).
    cached_labels: HashMap<String, String>,
    /// Sealed execution plans live strictly inside Rust — NEVER exposed to frontend JS.
    pending_plans: HashMap<String, ValidatedExecutionPlan>,
    /// Sealed control plans (permissions / AppOps / standby / Clear Cache / Clear Data).
    pending_control_plans: HashMap<String, ValidatedControlPlan>,
    /// Sealed system tweak plans (Private DNS, animation scales, DPI, Safe Reboot).
    pending_tweak_plans: HashMap<String, ValidatedTweakPlan>,
    cached_health: Option<DeviceHealthSnapshot>,
    cached_storage: Option<StorageOverview>,
    cached_risk_signals: Option<DeviceRiskSignals>,
    view_cancel: CancellationToken,
    active_batch_cancel: Arc<StdMutex<Option<CancellationToken>>>,
    self_tx: mpsc::UnboundedSender<BackendCmd>,
    ad_trap_cancel: Option<CancellationToken>,
    qr_pairing_cancel: Option<CancellationToken>,
}

impl DesktopActor {
    #[allow(clippy::too_many_arguments)]
    fn new(
        transport: Arc<dyn AdbTransport>,
        raw_adb: Option<Arc<AdbClient>>,
        store: AppDockStore,
        db_path: Option<PathBuf>,
        icons_dir: Option<PathBuf>,
        icon_store: Arc<IconStore>,
        catalog_mgr: Option<CatalogManager>,
        classify: ClassificationEngine,
        sink: Arc<dyn EventSink>,
        active_view_gen: Arc<AtomicU64>,
        active_batch_cancel: Arc<StdMutex<Option<CancellationToken>>>,
        self_tx: mpsc::UnboundedSender<BackendCmd>,
    ) -> Self {
        Self {
            transport,
            raw_adb,
            store,
            db_path,
            icons_dir,
            icon_store,
            locks: DeviceLockRegistry::default(),
            catalog_mgr,
            classify,
            sink,
            active_view_gen,
            session_gen: Arc::new(AtomicU64::new(1)),
            inspect_sem: Arc::new(Semaphore::new(2)),
            stat_sem: Arc::new(Semaphore::new(6)),
            icon_sem: Arc::new(Semaphore::new(4)),
            warmup_sem: Arc::new(Semaphore::new(1)),
            devices: Vec::new(),
            selected_device: None,
            selected_user_id: None,
            last_dynamic: None,
            last_packages: Vec::new(),
            cached_labels: HashMap::new(),
            pending_plans: HashMap::new(),
            pending_control_plans: HashMap::new(),
            pending_tweak_plans: HashMap::new(),
            cached_health: None,
            cached_storage: None,
            cached_risk_signals: None,
            view_cancel: CancellationToken::new(),
            active_batch_cancel,
            self_tx,
            ad_trap_cancel: None,
            qr_pairing_cancel: None,
        }
    }

    fn resolve_display_name(&self, package_id: &str) -> String {
        if let Some(lbl) = self.cached_labels.get(package_id)
            && !lbl.trim().is_empty()
        {
            return lbl.clone();
        }
        humanize_package_id(package_id)
    }

    fn emit<T: Serialize>(&self, event: &str, payload: &T) {
        if let Ok(val) = serde_json::to_value(payload) {
            self.sink.emit_json(event, val);
        }
    }

    fn set_active_batch_cancel(&self, token: Option<CancellationToken>) {
        let mut guard = self
            .active_batch_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = token;
    }

    fn bump_view_generation(&mut self) -> u64 {
        self.view_cancel.cancel();
        self.view_cancel = CancellationToken::new();
        self.pending_plans.clear();
        self.pending_control_plans.clear();
        self.pending_tweak_plans.clear();
        self.cached_health = None;
        self.cached_storage = None;
        self.cached_risk_signals = None;
        self.active_view_gen.fetch_add(1, Ordering::SeqCst) + 1
    }

    async fn run(mut self, mut cmd_rx: mpsc::UnboundedReceiver<BackendCmd>) {
        self.emit_catalog_status(false);
        while let Some(cmd) = cmd_rx.recv().await {
            self.handle_cmd(cmd).await;
        }
        self.view_cancel.cancel();
        if let Some(bc) = self
            .active_batch_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            bc.cancel();
        }
    }

    async fn handle_cmd(&mut self, cmd: BackendCmd) {
        match cmd {
            BackendCmd::RefreshDevices => self.cmd_refresh_devices().await,
            BackendCmd::SelectDevice { physical_serial } => {
                self.cmd_select_device(&physical_serial).await;
            }
            BackendCmd::SelectUser { user_id } => self.cmd_select_user(user_id).await,
            BackendCmd::InspectPackage { package_id } => self.cmd_inspect_package(package_id),
            BackendCmd::RequestPackageIcon {
                package_id,
                base_apk_path,
                force,
            } => self.cmd_request_icon(package_id, base_apk_path, force),
            BackendCmd::ClearIconCache => self.cmd_clear_icon_cache(),
            BackendCmd::BuildDryRun { input, reply } => {
                let res = self.cmd_build_dry_run(input).await;
                let _ = reply.send(res);
            }
            BackendCmd::ExecutePlan { input, reply } => {
                let res = self.cmd_execute_plan(input).await;
                let _ = reply.send(res);
            }
            BackendCmd::CaptureSnapshot { label } => self.cmd_capture_snapshot(label).await,
            BackendCmd::DiffSnapshot { snapshot_id, reply } => {
                let _ = reply.send(self.cmd_diff_snapshot(&snapshot_id));
            }
            BackendCmd::ExportRecoveryScripts { dest_dir } => {
                self.cmd_export_recovery_scripts(&dest_dir);
            }
            BackendCmd::ReconcileJournal => self.cmd_reconcile_journal().await,
            BackendCmd::BuildUndo { op_id, reply } => {
                let _ = reply.send(self.cmd_build_undo(&op_id));
            }
            BackendCmd::RefreshHistory => self.cmd_refresh_history(),
            BackendCmd::InstallApks {
                paths,
                allow_downgrade,
                grant_runtime_permissions,
            } => {
                self.cmd_install_apks(&paths, allow_downgrade, grant_runtime_permissions)
                    .await;
            }
            BackendCmd::ExportApk { input } => self.cmd_export_apk(input).await,
            BackendCmd::LaunchPackage { package_id } => self.cmd_launch_package(&package_id).await,
            BackendCmd::ForceStopPackage { package_id } => {
                self.cmd_force_stop_package(&package_id).await;
            }
            BackendCmd::ExportProfile { input } => self.cmd_export_profile(input),
            BackendCmd::LoadProfile { path, reply } => {
                let _ = reply.send(self.cmd_load_profile(&path));
            }
            BackendCmd::DownloadExternalUad {
                consent_acknowledged,
            } => self.cmd_download_external_uad(consent_acknowledged).await,
            BackendCmd::ImportExternalUad {
                path,
                license_acknowledged,
            } => self.cmd_import_external_uad(&path, license_acknowledged),
            BackendCmd::SetExternalCatalogEnabled { enabled } => {
                self.cmd_set_external_enabled(enabled);
            }
            BackendCmd::RollbackExternalCatalog => self.cmd_rollback_external(),
            BackendCmd::RemoveExternalCatalog => self.cmd_remove_external(),
            BackendCmd::ConnectWifi { endpoint } => self.cmd_connect_wifi(&endpoint).await,
            BackendCmd::PairWireless { endpoint, code } => {
                self.cmd_pair_wireless(&endpoint, &code).await;
            }
            BackendCmd::DiscoverWireless { reply } => {
                tokio::spawn(async move {
                    let services = discover_wireless_services(Duration::from_millis(2500)).await;
                    let dtos = services.iter().map(WirelessServiceDto::from).collect();
                    let _ = reply.send(Ok(dtos));
                });
            }
            BackendCmd::EnableUsbTcpip {
                port,
                confirmed,
                reply,
            } => {
                let _ = reply.send(self.cmd_enable_usb_tcpip(port, confirmed).await);
            }
            BackendCmd::GetCatalogStatus { reply } => {
                let _ = reply.send(self.current_catalog_status(false));
            }
            BackendCmd::LoadStorageOverview { reply } => {
                let res = self.cmd_load_storage_overview().await;
                let _ = reply.send(res);
            }
            BackendCmd::LoadRiskSignals { reply } => {
                let res = self.cmd_load_risk_signals().await;
                let _ = reply.send(res);
            }
            BackendCmd::ListCuratedProfiles { reply } => {
                let list =
                    list_curated_profiles(self.selected_device.as_ref(), &self.last_packages);
                let _ = reply.send(list);
            }
            BackendCmd::PreviewCuratedProfile {
                profile_id,
                mode,
                downgrade_system_uninstall,
                reply,
            } => {
                let res = self
                    .cmd_preview_curated_profile(&profile_id, &mode, downgrade_system_uninstall)
                    .await;
                let _ = reply.send(res);
            }
            BackendCmd::BuildControlPlan { input, reply } => {
                let res = self.cmd_build_control_plan(input).await;
                let _ = reply.send(res);
            }
            BackendCmd::ExecuteControlPlan { input, reply } => {
                let res = self.cmd_execute_control_plan(input).await;
                let _ = reply.send(res);
            }
            BackendCmd::OpenAppInfo { package_id } => {
                self.cmd_open_app_info(&package_id).await;
            }
            BackendCmd::CheckAppUpdate {
                current_version,
                reply,
            } => {
                tokio::spawn(async move {
                    let res = tokio::task::spawn_blocking(move || {
                        let bytes = fetch_bounded_https(APPDOCK_RELEASES_API_URL, 256 * 1024)
                            .map_err(|e| format!("Could not check updates: {e}"))?;
                        parse_release_response_bytes(&current_version, &bytes)
                    })
                    .await
                    .unwrap_or_else(|e| Err(format!("Update check task failed: {e}")));
                    let _ = reply.send(res);
                });
            }
            BackendCmd::ProbeDeviceHealth { reply } => {
                let res = self.cmd_probe_device_health().await;
                let _ = reply.send(res);
            }
            BackendCmd::FindPopupAdCulprit { reply } => {
                let res = self.cmd_find_popup_ad_culprit().await;
                let _ = reply.send(res);
            }
            BackendCmd::LoadRunningProcesses { reply } => {
                let res = self.cmd_load_running_processes().await;
                let _ = reply.send(res);
            }
            BackendCmd::BuildTweakPlan { action, reply } => {
                let res = self.cmd_build_tweak_plan(action);
                let _ = reply.send(res);
            }
            BackendCmd::ExecuteTweakPlan { plan_id, reply } => {
                let res = self.cmd_execute_tweak_plan(&plan_id).await;
                let _ = reply.send(res);
            }
            BackendCmd::BatchRestrictBackground { input, reply } => {
                let res = self.cmd_batch_restrict_background(input).await;
                let _ = reply.send(res);
            }
            BackendCmd::CaptureDeviceScreenshot { dest_path, reply } => {
                let res = self.cmd_capture_device_screenshot(&dest_path).await;
                let _ = reply.send(res);
            }
            BackendCmd::ReadPackageLogcat {
                package_id,
                max_lines,
                reply,
            } => {
                let res = self.cmd_read_package_logcat(&package_id, max_lines).await;
                let _ = reply.send(res);
            }
            BackendCmd::RunDeviceAudit { reply } => {
                let res = self.cmd_run_device_audit().await;
                let _ = reply.send(res);
            }
            BackendCmd::StartLiveAdTrap {
                duration_secs,
                reply,
            } => {
                let res = self.cmd_start_live_ad_trap(duration_secs);
                let _ = reply.send(res);
            }
            BackendCmd::StopLiveAdTrap => {
                if let Some(tok) = self.ad_trap_cancel.take() {
                    tok.cancel();
                }
            }
            BackendCmd::StartQrPairing { reply } => {
                let res = self.cmd_start_qr_pairing();
                let _ = reply.send(res);
            }
            BackendCmd::CancelQrPairing => {
                if let Some(tok) = self.qr_pairing_cancel.take() {
                    tok.cancel();
                }
            }
        }
    }

    async fn cmd_run_device_audit(&mut self) -> Result<DeviceLagAuditDto, String> {
        let Some(dev) = self.selected_device.clone() else {
            return Err("Connect a device first.".into());
        };
        let cancel = self.view_cancel.clone();
        let serial = dev.transport_serial.clone();
        let uid = self.selected_user_id.unwrap_or(0);

        let (health_res, procs_res, services_res, risk_res) = tokio::join!(
            probe_device_health(self.transport.as_ref(), &serial, cancel.clone()),
            probe_running_ram_processes(self.transport.as_ref(), &serial, cancel.clone()),
            probe_running_services(self.transport.as_ref(), &serial, cancel.clone()),
            probe_device_risk_signals(self.transport.as_ref(), &serial, uid, dev.sdk_int, cancel),
        );

        let health = health_res.map_err(|e| format!("Device health scan failed: {e}"))?;
        self.cached_health = Some(health.clone());
        let procs = procs_res.unwrap_or_default();
        let services = services_res.unwrap_or_default();
        let risk_signals = risk_res.unwrap_or_default();
        self.cached_risk_signals = Some(risk_signals.clone());

        let ram_by_pkg: HashMap<&str, &RunningProcessRam> =
            procs.iter().map(|p| (p.package_id.as_str(), p)).collect();

        let mut bloat_ram_hogs = Vec::new();
        let mut adware_suspects = Vec::new();
        let mut background_drainers = Vec::new();

        for pkg in &self.last_packages {
            if pkg.state != PackageInstallState::Enabled {
                continue;
            }
            let pid = pkg.package_id.as_str();
            let cls = self
                .classify
                .classify(&pkg.package_id, &dev, self.last_dynamic.as_ref());
            if cls.safety_locked || cls.tier == ClassificationTier::Unsafe {
                continue;
            }

            let proc_info = ram_by_pkg.get(pid).copied();
            let pss_kb = proc_info.map_or(0, |p| p.pss_kb);
            let has_service = services.contains(pid);
            let friendly_name = self.resolve_display_name(pid);

            // Group 1: Safe/Optional preinstalled/system bloat actively consuming RAM or running a service.
            if matches!(
                cls.tier,
                ClassificationTier::Recommended | ClassificationTier::Optional
            ) && (pss_kb >= 4 * 1024 || has_service)
            {
                let (reason_en, reason_vi) = if pss_kb > 0 && has_service {
                    (
                        format!(
                            "Using {:.0} MB RAM while running in the background",
                            pss_kb as f64 / 1024.0
                        ),
                        format!(
                            "Đang ngốn {:.0} MB RAM và tự chạy nền",
                            pss_kb as f64 / 1024.0
                        ),
                    )
                } else if pss_kb > 0 {
                    (
                        format!("Using {:.0} MB RAM right now", pss_kb as f64 / 1024.0),
                        format!("Đang chiếm {:.0} MB RAM", pss_kb as f64 / 1024.0),
                    )
                } else {
                    (
                        "Always running in the background".into(),
                        "Đang tự chạy nền liên tục".into(),
                    )
                };
                bloat_ram_hogs.push(LagAuditItemDto {
                    package_id: pid.to_string(),
                    friendly_name,
                    tier: tier_str(cls.tier),
                    pss_kb,
                    has_background_service: has_service,
                    recommended_action: "disable",
                    reason_en,
                    reason_vi,
                });
                continue;
            }

            // Group 2: User-installed hidden or high-privilege suspect apps (common popup-ad culprits).
            let has_risk_signal = risk_signals.accessibility_packages.contains(pid)
                || risk_signals.device_admin_packages.contains(pid);
            if pkg.origin == PackageOrigin::User
                && ((!pkg.has_launcher && (pss_kb > 0 || has_service)) || has_risk_signal)
            {
                let (reason_en, reason_vi) = if pkg.has_launcher {
                    (
                        "Has Accessibility or Device Admin access".into(),
                        "Đang có quyền Trợ năng hoặc Quản trị thiết bị".into(),
                    )
                } else {
                    (
                        "Hidden icon app running in the background (common ad source)".into(),
                        "Ứng dụng bị ẩn biểu tượng nhưng vẫn chạy nền (dễ gây quảng cáo)".into(),
                    )
                };
                adware_suspects.push(LagAuditItemDto {
                    package_id: pid.to_string(),
                    friendly_name,
                    tier: tier_str(cls.tier),
                    pss_kb,
                    has_background_service: has_service,
                    recommended_action: "remove",
                    reason_en,
                    reason_vi,
                });
                continue;
            }

            // Group 3: Heavy user apps eating >= 30 MB in background -> recommend Restrict Background (not uninstall!).
            let is_foreground = proc_info.is_some_and(|p| {
                let c = p.category.to_ascii_lowercase();
                c.contains("foreground") || c.contains("visible")
            });
            if pkg.origin == PackageOrigin::User
                && !is_foreground
                && (pss_kb >= 30 * 1024 || (has_service && pss_kb >= 15 * 1024))
            {
                let mb = pss_kb as f64 / 1024.0;
                background_drainers.push(LagAuditItemDto {
                    package_id: pid.to_string(),
                    friendly_name,
                    tier: tier_str(cls.tier),
                    pss_kb,
                    has_background_service: has_service,
                    recommended_action: "restrict",
                    reason_en: format!("Using {mb:.0} MB RAM in the background — restrict to save RAM while keeping the app"),
                    reason_vi: format!("Đang chiếm {mb:.0} MB RAM dù không mở — nên chặn chạy nền để giữ lại ứng dụng"),
                });
            }
        }

        bloat_ram_hogs.sort_by_key(|b| std::cmp::Reverse(b.pss_kb));
        bloat_ram_hogs.truncate(20);
        adware_suspects.sort_by_key(|b| std::cmp::Reverse(b.pss_kb));
        adware_suspects.truncate(12);
        background_drainers.sort_by_key(|b| std::cmp::Reverse(b.pss_kb));
        background_drainers.truncate(12);

        let total_reclaimable_kb: u64 = bloat_ram_hogs.iter().map(|i| i.pss_kb).sum();

        Ok(DeviceLagAuditDto {
            mem_total_kb: health.mem_total_kb,
            mem_available_kb: health.mem_available_kb,
            active_services_count: services.len(),
            total_reclaimable_kb,
            bloat_ram_hogs,
            adware_suspects,
            background_drainers,
        })
    }

    fn cmd_start_live_ad_trap(&mut self, duration_secs: u32) -> Result<(), String> {
        let Some(dev) = self.selected_device.clone() else {
            return Err("Connect a device first.".into());
        };
        if let Some(prev) = self.ad_trap_cancel.take() {
            prev.cancel();
        }
        let secs = duration_secs.clamp(5, 60);
        let cancel = self.view_cancel.child_token();
        self.ad_trap_cancel = Some(cancel.clone());

        let transport = Arc::clone(&self.transport);
        let sink = Arc::clone(&self.sink);
        let serial = dev.transport_serial.clone();
        let labels = self.cached_labels.clone();
        let locked_pkgs: BTreeSet<String> = self
            .last_packages
            .iter()
            .filter(|p| {
                self.classify
                    .classify(&p.package_id, &dev, self.last_dynamic.as_ref())
                    .safety_locked
            })
            .map(|p| p.package_id.as_str().to_string())
            .collect();

        tokio::spawn(async move {
            let started = Instant::now();
            let total = Duration::from_secs(u64::from(secs));
            let mut last_focused: Option<String> = None;
            let mut seen_overlays: BTreeSet<String> = BTreeSet::new();

            let emit_ev = |ev: &AdTrapEventDto| {
                if let Ok(v) = serde_json::to_value(ev) {
                    sink.emit_json("appdock://ad-trap-event", v);
                }
            };

            emit_ev(&AdTrapEventDto {
                running: true,
                remaining_secs: secs,
                hit: None,
            });

            while !cancel.is_cancelled() && started.elapsed() < total {
                let remaining = total
                    .saturating_sub(started.elapsed())
                    .as_secs()
                    .try_into()
                    .unwrap_or(0);

                if let Ok(rep) =
                    probe_live_foreground_and_overlays(transport.as_ref(), &serial, cancel.clone())
                        .await
                {
                    let now_ts = jiff::Timestamp::now().to_string();
                    let short_time = now_ts
                        .split('T')
                        .nth(1)
                        .and_then(|t| t.get(0..8))
                        .unwrap_or("00:00:00")
                        .to_string();

                    for ov in rep.overlay_windows {
                        if seen_overlays.insert(ov.package_id.clone()) {
                            let fname = labels
                                .get(&ov.package_id)
                                .cloned()
                                .unwrap_or_else(|| humanize_package_id(&ov.package_id));
                            emit_ev(&AdTrapEventDto {
                                running: true,
                                remaining_secs: remaining,
                                hit: Some(AdTrapHitDto {
                                    timestamp: short_time.clone(),
                                    safety_locked: locked_pkgs.contains(&ov.package_id),
                                    package_id: ov.package_id,
                                    friendly_name: fname,
                                    kind: "overlay",
                                    detail: ov.window_type,
                                }),
                            });
                        }
                    }

                    if let Some(fg) = rep.focused_package
                        && last_focused.as_deref() != Some(fg.as_str())
                    {
                        last_focused = Some(fg.clone());
                        let fname = labels
                            .get(&fg)
                            .cloned()
                            .unwrap_or_else(|| humanize_package_id(&fg));
                        emit_ev(&AdTrapEventDto {
                            running: true,
                            remaining_secs: remaining,
                            hit: Some(AdTrapHitDto {
                                timestamp: short_time,
                                safety_locked: locked_pkgs.contains(&fg),
                                package_id: fg,
                                friendly_name: fname,
                                kind: "foreground",
                                detail: rep.focused_activity.unwrap_or_default(),
                            }),
                        });
                    } else {
                        emit_ev(&AdTrapEventDto {
                            running: true,
                            remaining_secs: remaining,
                            hit: None,
                        });
                    }
                }

                tokio::select! {
                    () = cancel.cancelled() => break,
                    () = tokio::time::sleep(Duration::from_millis(850)) => {}
                }
            }

            emit_ev(&AdTrapEventDto {
                running: false,
                remaining_secs: 0,
                hit: None,
            });
        });

        Ok(())
    }

    fn cmd_start_qr_pairing(&mut self) -> Result<QrPairingSessionDto, String> {
        let Some(ref adb) = self.raw_adb else {
            return Err("ADB client unavailable in current session.".into());
        };
        if let Some(prev) = self.qr_pairing_cancel.take() {
            prev.cancel();
        }
        let session = QrPairingSession::generate();
        let timeout_secs: u32 = 120;
        let cancel = CancellationToken::new();
        self.qr_pairing_cancel = Some(cancel.clone());

        let dto = QrPairingSessionDto {
            qr_text: session.qr_text.clone(),
            service_name: session.service_name.clone(),
            timeout_secs,
        };

        let adb_clone = Arc::clone(adb);
        let sink = Arc::clone(&self.sink);
        let self_tx = self.self_tx.clone();
        tokio::spawn(async move {
            let final_stage = wait_for_qr_pairing_and_connect(
                adb_clone,
                session,
                Duration::from_secs(u64::from(timeout_secs)),
                cancel,
                move |stage| {
                    let payload = match stage {
                        QrPairingStage::WaitingForScan => QrPairingStatusDto {
                            stage: "waiting",
                            endpoint: None,
                            message_en: "Open Developer Options → Wireless Debugging → Pair device with QR code and scan.".into(),
                            message_vi: "Mở Tùy chọn nhà phát triển → Gỡ lỗi không dây → Ghép đôi thiết bị bằng mã QR để quét.".into(),
                        },
                        QrPairingStage::Pairing { endpoint } => QrPairingStatusDto {
                            stage: "pairing",
                            endpoint: Some(endpoint.clone()),
                            message_en: format!("Phone detected ({endpoint}). Authenticating..."),
                            message_vi: format!("Đã thấy điện thoại ({endpoint}). Đang ghép đôi..."),
                        },
                        QrPairingStage::Connecting { ip } => QrPairingStatusDto {
                            stage: "connecting",
                            endpoint: Some(ip.clone()),
                            message_en: format!("Paired! Connecting to {ip}..."),
                            message_vi: format!("Ghép đôi thành công! Đang kết nối tới {ip}..."),
                        },
                        QrPairingStage::Connected { endpoint } => QrPairingStatusDto {
                            stage: "connected",
                            endpoint: Some(endpoint.clone()),
                            message_en: format!("Connected wirelessly ({endpoint})!"),
                            message_vi: format!("Đã kết nối không dây thành công ({endpoint})!"),
                        },
                        QrPairingStage::PairedOnly { endpoint } => QrPairingStatusDto {
                            stage: "pairedOnly",
                            endpoint: Some(endpoint.clone()),
                            message_en: format!("Paired ({endpoint}). Click Refresh if the phone does not appear automatically."),
                            message_vi: format!("Đã ghép đôi ({endpoint}). Bấm Làm mới nếu thiết bị chưa tự hiện."),
                        },
                        QrPairingStage::Cancelled => QrPairingStatusDto {
                            stage: "cancelled",
                            endpoint: None,
                            message_en: "QR pairing cancelled.".into(),
                            message_vi: "Đã hủy ghép đôi QR.".into(),
                        },
                        QrPairingStage::Failed { message } => QrPairingStatusDto {
                            stage: "failed",
                            endpoint: None,
                            message_en: message.clone(),
                            message_vi: message,
                        },
                    };
                    if let Ok(v) = serde_json::to_value(&payload) {
                        sink.emit_json("appdock://qr-pairing-status", v);
                    }
                },
            )
            .await;

            if matches!(
                final_stage,
                QrPairingStage::Connected { .. } | QrPairingStage::PairedOnly { .. }
            ) {
                let _ = self_tx.send(BackendCmd::RefreshDevices);
            }
        });

        Ok(dto)
    }

    async fn cmd_probe_device_health(&mut self) -> Result<DeviceHealthSnapshot, String> {
        let Some(dev) = self.selected_device.clone() else {
            return Err("Connect a device first.".into());
        };
        let snap = probe_device_health(
            self.transport.as_ref(),
            &dev.transport_serial,
            self.view_cancel.clone(),
        )
        .await
        .map_err(|e| format!("Device health scan failed: {e}"))?;
        self.cached_health = Some(snap.clone());
        Ok(snap)
    }

    async fn cmd_find_popup_ad_culprit(&mut self) -> Result<ForegroundOverlayReport, String> {
        let Some(dev) = self.selected_device.clone() else {
            return Err("Connect a device first.".into());
        };
        probe_live_foreground_and_overlays(
            self.transport.as_ref(),
            &dev.transport_serial,
            self.view_cancel.clone(),
        )
        .await
        .map_err(|e| format!("Foreground/overlay scan failed: {e}"))
    }

    async fn cmd_load_running_processes(&mut self) -> Result<Vec<RunningProcessRam>, String> {
        let Some(dev) = self.selected_device.clone() else {
            return Err("Connect a device first.".into());
        };
        probe_running_ram_processes(
            self.transport.as_ref(),
            &dev.transport_serial,
            self.view_cancel.clone(),
        )
        .await
        .map_err(|e| format!("RAM process scan failed: {e}"))
    }

    fn cmd_build_tweak_plan(
        &mut self,
        action: SystemTweakAction,
    ) -> Result<TweakPlanPreview, String> {
        let Some(dev) = self.selected_device.clone() else {
            return Err("Connect a device first.".into());
        };
        let uid = self.selected_user_id.unwrap_or(0);
        let prev = self.cached_health.as_ref().map(|h| match &action {
            SystemTweakAction::SetPrivateDns { .. } => format!(
                "mode={}, host={}",
                h.private_dns_mode.as_deref().unwrap_or("default"),
                h.private_dns_specifier.as_deref().unwrap_or("none")
            ),
            SystemTweakAction::SetAnimationScales { .. } => format!(
                "{:.2}/{:.2}/{:.2}",
                h.window_animation_scale.unwrap_or(1.0),
                h.transition_animation_scale.unwrap_or(1.0),
                h.animator_duration_scale.unwrap_or(1.0)
            ),
            SystemTweakAction::SetDisplayDensity { .. }
            | SystemTweakAction::ResetDisplayOverrides => format!(
                "physical={:?}, override={:?}",
                h.wm_physical_density, h.wm_override_density
            ),
            SystemTweakAction::SafeReboot { .. } => "online".to_string(),
        });
        let target = OperationTarget {
            physical_serial: dev.physical_serial.clone(),
            transport_serial: dev.transport_serial.clone(),
            session_generation: self.session_gen.load(Ordering::SeqCst),
            user_id: uid,
        };
        let plan = validate_tweak_plan(target, &dev, action, prev, jiff::Timestamp::now())
            .map_err(|e| e.to_string())?;
        let preview = build_tweak_preview(&plan, &dev.display_name);
        self.pending_tweak_plans
            .insert(plan.plan_id().to_string(), plan);
        Ok(preview)
    }

    async fn cmd_execute_tweak_plan(&mut self, plan_id: &str) -> Result<(), String> {
        let Some(plan) = self.pending_tweak_plans.remove(plan_id) else {
            return Err("Tweak plan not found or already executed. Please preview again.".into());
        };
        let Some(dev) = self.selected_device.clone() else {
            return Err("No active device connected.".into());
        };
        let cur_sess = self.session_gen.load(Ordering::SeqCst);
        let (done_en, done_vi) = match plan.action() {
            SystemTweakAction::SetPrivateDns {
                mode: appdock_safety::PrivateDnsMode::Hostname,
                hostname: Some(host),
            } => (
                format!("Private DNS set to {host}."),
                format!("Đã bật DNS chặn quảng cáo ({host})."),
            ),
            SystemTweakAction::SetPrivateDns {
                mode: appdock_safety::PrivateDnsMode::Opportunistic,
                ..
            } => (
                "Private DNS switched to Automatic.".to_string(),
                "Đã chuyển Private DNS sang Tự động.".to_string(),
            ),
            SystemTweakAction::SetPrivateDns { .. } => (
                "Private DNS turned off.".to_string(),
                "Đã tắt Private DNS.".to_string(),
            ),
            SystemTweakAction::SetAnimationScales { window, .. } => (
                format!("Screen animation speed set to {window:.1}×."),
                format!("Đã đổi tốc độ hiệu ứng màn hình sang {window:.1}×."),
            ),
            SystemTweakAction::SafeReboot { .. } => (
                "Reboot command sent to your phone.".to_string(),
                "Đã gửi lệnh khởi động lại điện thoại.".to_string(),
            ),
            _ => (
                "System setting updated.".to_string(),
                "Đã áp dụng tinh chỉnh hệ thống.".to_string(),
            ),
        };
        execute_tweak_plan(
            self.transport.as_ref(),
            &mut self.store,
            &self.locks,
            &plan,
            &dev.display_name,
            cur_sess,
            Duration::from_secs(15),
        )
        .await
        .map_err(|e| e.to_string())?;
        self.emit("appdock://notice", &NoticeDto::success(done_en, done_vi));
        self.cmd_refresh_history();
        Ok(())
    }

    async fn cmd_batch_restrict_background(
        &mut self,
        input: BatchRestrictInput,
    ) -> Result<BatchRestrictReportDto, String> {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return Err("Connect a device and profile first.".into());
        };
        if input.package_ids.is_empty() {
            return Err("Select at least one app first.".into());
        }
        let mode = parse_safety_mode(&input.mode)?;
        let dynamic = match probe_dynamic_protections(
            self.transport.as_ref(),
            &dev.transport_serial,
            uid,
            dev.sdk_int,
            self.view_cancel.clone(),
        )
        .await
        {
            Ok(d) if d.health.all_mandatory_verified() => {
                self.last_dynamic = Some(d.clone());
                d
            }
            Ok(d) => {
                if let Some(cached) = self
                    .last_dynamic
                    .as_ref()
                    .filter(|c| c.user_id == uid && c.health.all_mandatory_verified())
                {
                    warn!(
                        unverified = ?d.health.unverified_domains(),
                        "Fresh dynamic probe was partial during batch_restrict_background; reusing verified snapshot for active user"
                    );
                    cached.clone()
                } else {
                    d
                }
            }
            Err(e) => {
                if let Some(cached) = self
                    .last_dynamic
                    .as_ref()
                    .filter(|c| c.user_id == uid && c.health.all_mandatory_verified())
                {
                    warn!(
                        error = %e,
                        "Fresh dynamic probe errored during batch_restrict_background; reusing verified snapshot for active user"
                    );
                    cached.clone()
                } else {
                    return Err(format!("Dynamic safety check failed: {e}"));
                }
            }
        };

        let cur_sess = self.session_gen.load(Ordering::SeqCst);
        let mut succeeded = Vec::new();
        let mut standby_only_count = 0usize;
        let mut blocked = Vec::new();
        let mut failed = Vec::new();

        for raw_pid in input.package_ids.into_iter().take(60) {
            let Ok(pid) = PackageId::parse(&raw_pid) else {
                blocked.push(BatchRestrictErrorDto {
                    package_id: raw_pid,
                    reason: "Invalid package ID".into(),
                });
                continue;
            };
            let Some(live_pkg) = self
                .last_packages
                .iter()
                .find(|p| p.package_id == pid)
                .cloned()
            else {
                blocked.push(BatchRestrictErrorDto {
                    package_id: raw_pid,
                    reason: "Not found on active profile".into(),
                });
                continue;
            };
            let target = OperationTarget {
                physical_serial: dev.physical_serial.clone(),
                transport_serial: dev.transport_serial.clone(),
                session_generation: cur_sess,
                user_id: uid,
            };
            // Step 1: RUN_ANY_IN_BACKGROUND = ignore (strictly safety-gated!)
            let op_plan = match validate_control_plan(
                &target,
                mode,
                &dev,
                &live_pkg,
                None,
                &dynamic,
                ControlAction::SetAppOp {
                    op: ManagedAppOp::RunAnyInBackground,
                    mode: AppOpMode::Ignore,
                },
                jiff::Timestamp::now(),
            ) {
                Ok(p) => p,
                Err(e) => {
                    warn!(pkg = %raw_pid, reason = %e, "batch_restrict_background blocked by safety engine");
                    blocked.push(BatchRestrictErrorDto {
                        package_id: raw_pid,
                        reason: e.to_string(),
                    });
                    continue;
                }
            };
            let ack = ControlAcknowledgments {
                data_loss_acknowledged: false,
                expert_acknowledged: true,
            };
            let appops_res = execute_control_plan(
                self.transport.as_ref(),
                &mut self.store,
                &self.locks,
                &op_plan,
                &ack,
                cur_sess,
                Duration::from_secs(12),
            )
            .await;

            // Step 2: Standby Bucket = Restricted (Android 9+, strictly safety-gated).
            // Runs even when OEM blocks `appops set` (e.g. ColorOS MANAGE_APP_OPS_MODES),
            // so background execution is still throttled via Standby Bucket when permitted.
            let standby_res = if dev.sdk_int == 0 || dev.sdk_int >= 28 {
                match validate_control_plan(
                    &target,
                    mode,
                    &dev,
                    &live_pkg,
                    None,
                    &dynamic,
                    ControlAction::SetStandbyBucket {
                        bucket: StandbyBucket::Restricted,
                    },
                    jiff::Timestamp::now(),
                ) {
                    Ok(sb_plan) => Some(
                        execute_control_plan(
                            self.transport.as_ref(),
                            &mut self.store,
                            &self.locks,
                            &sb_plan,
                            &ack,
                            cur_sess,
                            Duration::from_secs(12),
                        )
                        .await,
                    ),
                    Err(e) => {
                        warn!(pkg = %raw_pid, reason = %e, "standby bucket restriction skipped by safety engine");
                        None
                    }
                }
            } else {
                None
            };

            match (appops_res, standby_res) {
                (Ok(_), _) => {
                    succeeded.push(raw_pid);
                }
                (Err(op_err), Some(Ok(_))) => {
                    warn!(
                        pkg = %raw_pid,
                        appops_error = %op_err,
                        "appops blocked by OEM; verified Standby Bucket Restricted fallback succeeded"
                    );
                    standby_only_count += 1;
                    succeeded.push(raw_pid);
                }
                (Err(op_err), Some(Err(sb_err))) => {
                    let op_s = op_err.to_string();
                    let sb_s = sb_err.to_string();
                    warn!(
                        pkg = %raw_pid,
                        appops_error = %op_s,
                        standby_error = %sb_s,
                        "batch_restrict_background failed both AppOps and Standby Bucket"
                    );
                    let combined_reason = if op_s.contains("MANAGE_APP_OPS_MODES")
                        && sb_s.contains("STANDBY_EXEMPTED")
                    {
                        "MANAGE_APP_OPS_MODES|STANDBY_EXEMPTED".to_string()
                    } else if op_s.contains("MANAGE_APP_OPS_MODES") {
                        format!("MANAGE_APP_OPS_MODES|{sb_s}")
                    } else {
                        sb_s
                    };
                    failed.push(BatchRestrictErrorDto {
                        package_id: raw_pid,
                        reason: combined_reason,
                    });
                }
                (Err(op_err), None) => {
                    warn!(pkg = %raw_pid, error = %op_err, "batch_restrict_background execution failed");
                    failed.push(BatchRestrictErrorDto {
                        package_id: raw_pid,
                        reason: op_err.to_string(),
                    });
                }
            }
        }

        let display_name_for = |pid: &str| -> String {
            self.cached_labels
                .get(pid)
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map_or_else(|| crate::dto::humanize_package_id(pid), ToString::to_string)
        };

        let ok_n = succeeded.len();
        let blk_n = blocked.len();
        let err_n = failed.len();

        let format_fail_en = |f: &BatchRestrictErrorDto| -> String {
            let name = display_name_for(&f.package_id);
            if f.reason == "MANAGE_APP_OPS_MODES|STANDBY_EXEMPTED" {
                format!(
                    "{name}: Your phone blocked background limits (enable \"Disable permission monitoring\" in Developer Options), and Android gives this app system priority."
                )
            } else if f.reason.starts_with("MANAGE_APP_OPS_MODES") {
                format!(
                    "{name}: Your phone blocked background limits. Open Developer Options and enable \"Disable permission monitoring\"."
                )
            } else if f.reason.contains("STANDBY_EXEMPTED") {
                format!(
                    "{name}: Android gives this app system priority and won't limit its background activity."
                )
            } else {
                format!("{name}: {}", f.reason)
            }
        };

        let format_fail_vi = |f: &BatchRestrictErrorDto| -> String {
            let name = display_name_for(&f.package_id);
            if f.reason == "MANAGE_APP_OPS_MODES|STANDBY_EXEMPTED" {
                format!(
                    "{name}: Điện thoại đang chặn quyền hạn chế chạy nền (hãy bật \"Tắt giám sát quyền\" trong Tùy chọn nhà phát triển), đồng thời ứng dụng này được Android ưu tiên miễn trừ."
                )
            } else if f.reason.starts_with("MANAGE_APP_OPS_MODES") {
                format!(
                    "{name}: Điện thoại đang chặn quyền hạn chế chạy nền. Hãy mở Tùy chọn nhà phát triển → bật \"Tắt giám sát quyền\" rồi thử lại."
                )
            } else if f.reason.contains("STANDBY_EXEMPTED") {
                format!(
                    "{name}: Ứng dụng này được Android ưu tiên hệ thống nên không thể hạn chế chạy nền."
                )
            } else {
                format!("{name}: {}", f.reason)
            }
        };

        let notice = if ok_n == 0 && err_n > 0 {
            let en_detail = failed.first().map(format_fail_en).unwrap_or_default();
            let vi_detail = failed.first().map(format_fail_vi).unwrap_or_default();
            if err_n == 1 {
                NoticeDto::error(
                    format!("Could not restrict {en_detail}"),
                    format!("Không thể chặn chạy ngầm {vi_detail}"),
                )
            } else {
                NoticeDto::error(
                    format!("Could not restrict {err_n} app(s). First issue: {en_detail}"),
                    format!(
                        "Không thể chặn chạy ngầm {err_n} ứng dụng. Lý do đầu tiên: {vi_detail}"
                    ),
                )
            }
        } else if ok_n == 0 && blk_n > 0 {
            let first = blocked.first();
            let en_detail = first
                .map(|b| format!("{}: {}", display_name_for(&b.package_id), b.reason))
                .unwrap_or_default();
            let vi_detail = first
                .map(|b| format!("{}: {}", display_name_for(&b.package_id), b.reason))
                .unwrap_or_default();
            NoticeDto::info(
                format!("Protected/skipped: {en_detail}"),
                format!("Không thể chặn chạy ngầm (được bảo vệ): {vi_detail}"),
            )
        } else if standby_only_count > 0 {
            let names_en = if ok_n == 1 {
                display_name_for(&succeeded[0])
            } else {
                format!("{ok_n} app(s)")
            };
            let names_vi = if ok_n == 1 {
                display_name_for(&succeeded[0])
            } else {
                format!("{ok_n} ứng dụng")
            };
            let extra_en = if err_n > 0 || blk_n > 0 {
                format!(" ({blk_n} protected, {err_n} could not be restricted)")
            } else {
                String::new()
            };
            let extra_vi = if err_n > 0 || blk_n > 0 {
                format!(" ({blk_n} được bảo vệ, {err_n} không chặn được)")
            } else {
                String::new()
            };
            NoticeDto::success(
                format!(
                    "Moved {names_en} to Restricted Standby{extra_en}. Enable \"Disable permission monitoring\" in Developer Options to also enforce AppOps."
                ),
                format!(
                    "Đã đưa {names_vi} về mức chờ Hạn chế{extra_vi}. Bật \"Tắt giám sát quyền\" trong Tùy chọn nhà phát triển để chặn sâu cả AppOps."
                ),
            )
        } else if blk_n == 0 && err_n == 0 {
            if ok_n == 1 {
                let name = display_name_for(&succeeded[0]);
                NoticeDto::success(
                    format!("Restricted background activity for {name}."),
                    format!("Đã chặn chạy ngầm thành công cho {name}."),
                )
            } else {
                NoticeDto::success(
                    format!("Restricted background activity for {ok_n} app(s)."),
                    format!("Đã chặn chạy ngầm thành công cho {ok_n} ứng dụng."),
                )
            }
        } else {
            let fail_hint_en = failed
                .first()
                .map(|f| format!(" · Failed: {}", format_fail_en(f)))
                .unwrap_or_default();
            let fail_hint_vi = failed
                .first()
                .map(|f| format!(" · Không chặn được: {}", format_fail_vi(f)))
                .unwrap_or_default();
            NoticeDto::success(
                format!(
                    "Restricted {ok_n} app(s) ({blk_n} protected, {err_n} failed){fail_hint_en}"
                ),
                format!(
                    "Đã chặn chạy ngầm {ok_n} ứng dụng ({blk_n} được bảo vệ, {err_n} không chặn được){fail_hint_vi}"
                ),
            )
        };
        self.emit("appdock://notice", &notice);
        self.cmd_refresh_history();
        Ok(BatchRestrictReportDto {
            succeeded,
            blocked,
            failed,
        })
    }

    async fn cmd_capture_device_screenshot(&mut self, dest_path: &Path) -> Result<u64, String> {
        let Some(dev) = self.selected_device.clone() else {
            return Err("Connect a device first.".into());
        };
        let bytes = capture_device_screenshot(
            self.transport.as_ref(),
            &dev.transport_serial,
            dest_path,
            self.view_cancel.clone(),
        )
        .await
        .map_err(|e| format!("Screenshot failed: {e}"))?;
        self.emit(
            "appdock://notice",
            &NoticeDto::success(
                format!("Saved phone screenshot to {}", dest_path.display()),
                format!(
                    "Đã lưu ảnh chụp màn hình điện thoại tại {}",
                    dest_path.display()
                ),
            ),
        );
        Ok(bytes)
    }

    async fn cmd_read_package_logcat(
        &mut self,
        package_id: &PackageId,
        max_lines: u32,
    ) -> Result<String, String> {
        let Some(dev) = self.selected_device.clone() else {
            return Err("Connect a device first.".into());
        };
        read_package_logcat(
            self.transport.as_ref(),
            &dev.transport_serial,
            package_id,
            max_lines,
            self.view_cancel.clone(),
        )
        .await
        .map_err(|e| format!("Could not read logcat: {e}"))
    }

    async fn cmd_load_storage_overview(&mut self) -> Result<StorageOverviewDto, String> {
        let Some(dev) = self.selected_device.clone() else {
            return Err("Connect a device first.".into());
        };
        let ov = probe_storage_overview(
            self.transport.as_ref(),
            &dev.transport_serial,
            self.view_cancel.clone(),
        )
        .await
        .map_err(|e| format!("Storage scan failed: {e}"))?;
        self.cached_storage = Some(ov.clone());
        Ok(StorageOverviewDto::from(ov))
    }

    async fn cmd_load_risk_signals(&mut self) -> Result<RiskSignalsDto, String> {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return Err("Connect a device first.".into());
        };
        let sig = probe_device_risk_signals(
            self.transport.as_ref(),
            &dev.transport_serial,
            uid,
            dev.sdk_int,
            self.view_cancel.clone(),
        )
        .await
        .map_err(|e| format!("Risk signal scan failed: {e}"))?;
        let dto = RiskSignalsDto::from(&sig);
        self.cached_risk_signals = Some(sig);
        Ok(dto)
    }

    async fn cmd_preview_curated_profile(
        &mut self,
        profile_id: &str,
        mode: &str,
        downgrade_system_uninstall: bool,
    ) -> Result<DryRunReportDto, String> {
        let cands = resolve_curated_profile_candidates(profile_id, &self.last_packages)?;
        if cands.is_empty() {
            return Err(
                "No matching enabled apps from this profile were found on this device.".into(),
            );
        }
        let items = cands
            .into_iter()
            .map(|(pid, act)| crate::dto::ActionItemInput {
                package_id: pid.as_str().to_string(),
                action: match act {
                    PackageAction::Enable => "enable",
                    PackageAction::UninstallForUser { keep_data: true } => "removeKeepData",
                    PackageAction::UninstallForUser { keep_data: false } => "remove",
                    PackageAction::RestoreExisting => "restore",
                    PackageAction::UninstallSystemUpdate => "resetUpdates",
                    PackageAction::Disable => "disable",
                }
                .to_string(),
            })
            .collect();
        self.cmd_build_dry_run(DryRunRequestInput {
            items,
            mode: mode.to_string(),
            downgrade_system_uninstall,
        })
        .await
    }

    async fn cmd_build_control_plan(
        &mut self,
        input: ControlPlanRequestInput,
    ) -> Result<ControlPlanPreview, String> {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return Err("Select a device and profile first.".into());
        };
        let mode = parse_safety_mode(&input.mode)?;
        let pid =
            PackageId::parse(&input.package_id).map_err(|e| format!("Invalid package ID: {e}"))?;
        let live_pkg = self
            .last_packages
            .iter()
            .find(|p| p.package_id == pid)
            .cloned()
            .ok_or_else(|| format!("Package '{}' not found on active profile.", pid.as_str()))?;
        let dynamic = probe_dynamic_protections(
            self.transport.as_ref(),
            &dev.transport_serial,
            uid,
            dev.sdk_int,
            self.view_cancel.clone(),
        )
        .await
        .map_err(|e| format!("Dynamic safety check failed: {e}"))?;
        let mut details = inspect_package_details(
            self.transport.as_ref(),
            &dev.transport_serial,
            &pid,
            uid,
            dev.sdk_int,
            self.view_cancel.clone(),
        )
        .await
        .ok();
        if let Some(ref mut d) = details
            && let Some(ref ov) = self.cached_storage
        {
            d.storage_bytes = ov.packages.get(pid.as_str()).copied();
        }
        let target = OperationTarget {
            physical_serial: dev.physical_serial.clone(),
            transport_serial: dev.transport_serial.clone(),
            session_generation: self.session_gen.load(Ordering::SeqCst),
            user_id: uid,
        };
        let plan = validate_control_plan(
            &target,
            mode,
            &dev,
            &live_pkg,
            details.as_ref(),
            &dynamic,
            input.action,
            jiff::Timestamp::now(),
        )
        .map_err(|e| e.to_string())?;
        let preview = build_control_preview(&plan);
        self.pending_control_plans
            .insert(preview.plan_id.clone(), plan);
        Ok(preview)
    }

    async fn cmd_execute_control_plan(
        &mut self,
        input: ExecuteControlPlanInput,
    ) -> Result<String, String> {
        let Some(plan) = self.pending_control_plans.remove(&input.plan_id) else {
            return Err("Control preview expired or already used. Please review again.".into());
        };
        let ack = ControlAcknowledgments {
            data_loss_acknowledged: input.data_loss_acknowledged,
            expert_acknowledged: input.expert_acknowledged,
        };
        let sess = self.session_gen.load(Ordering::SeqCst);
        let pid = plan.package_id().clone();
        let display = self.resolve_display_name(pid.as_str());
        let (done_en, done_vi) = match plan.action() {
            ControlAction::ClearCache => (
                format!("Cleared cache for {display}."),
                format!("Đã xóa bộ nhớ tạm của {display}."),
            ),
            ControlAction::ClearData => (
                format!("Cleared all data for {display}."),
                format!("Đã xóa toàn bộ dữ liệu của {display}."),
            ),
            ControlAction::GrantRuntimePermission { .. } => (
                format!("Allowed permission for {display}."),
                format!("Đã cấp quyền cho {display}."),
            ),
            ControlAction::RevokeRuntimePermission { .. } => (
                format!("Turned off permission for {display}."),
                format!("Đã tắt quyền của {display}."),
            ),
            _ => (
                format!("Updated {display}."),
                format!("Đã cập nhật {display} thành công."),
            ),
        };
        let res = execute_control_plan(
            self.transport.as_ref(),
            &mut self.store,
            &self.locks,
            &plan,
            &ack,
            sess,
            Duration::from_secs(20),
        )
        .await
        .map_err(|e| e.to_string())?;
        self.emit("appdock://notice", &NoticeDto::success(done_en, done_vi));
        self.cmd_inspect_package(pid);
        self.cmd_refresh_history();
        Ok(res)
    }

    async fn cmd_open_app_info(&mut self, package_id: &PackageId) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        let display = self.resolve_display_name(package_id.as_str());
        match open_app_info_settings(
            self.transport.as_ref(),
            &dev.transport_serial,
            package_id,
            uid,
            dev.sdk_int,
            self.view_cancel.clone(),
        )
        .await
        {
            Ok(()) => self.emit(
                "appdock://notice",
                &NoticeDto::info(
                    format!("Opened {display} settings on device."),
                    format!("Đã mở cài đặt của {display} trên điện thoại."),
                ),
            ),
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error(
                    format!("Could not open app settings: {e}"),
                    format!("Không thể mở cài đặt ứng dụng: {e}"),
                ),
            ),
        }
    }

    async fn cmd_refresh_devices(&mut self) {
        match self.transport.ensure_server_ready().await {
            Ok(info) => self.emit("appdock://server-ready", &ServerInfoDto::from(&info)),
            Err(e) => {
                self.emit(
                    "appdock://notice",
                    &NoticeDto::error(
                        format!("ADB server error: {e}"),
                        format!("Lỗi ADB server: {e}"),
                    ),
                );
                return;
            }
        }

        let entries = match self.transport.list_devices().await {
            Ok(e) => e,
            Err(e) => {
                self.emit(
                    "appdock://notice",
                    &NoticeDto::error(
                        format!("Failed to list devices: {e}"),
                        format!("Không thể liệt kê thiết bị: {e}"),
                    ),
                );
                return;
            }
        };

        let unauthorized: Vec<String> = entries
            .iter()
            .filter(|e| e.state == AdbDeviceState::Unauthorized)
            .map(|e| e.serial.clone())
            .collect();

        let mut probed = Vec::new();
        for entry in entries.iter().filter(|e| e.state == AdbDeviceState::Device) {
            match probe_device_fingerprint(self.transport.as_ref(), entry, CancellationToken::new())
                .await
            {
                Ok(fp) => probed.push(fp),
                Err(e) => warn!(serial = %entry.serial, error = %e, "Skipping unprobeable device"),
            }
        }

        let logical = deduplicate_devices(probed);
        self.devices.clone_from(&logical);
        self.emit(
            "appdock://devices-updated",
            &DevicesUpdatedDto {
                devices: logical.iter().map(DeviceDto::from).collect(),
                unauthorized_serials: unauthorized,
            },
        );

        if let Some(cur) = self.selected_device.as_ref() {
            let cur_serial = cur.physical_serial.clone();
            if let Some(updated) = logical
                .iter()
                .find(|d| d.primary.physical_serial == cur_serial)
            {
                if updated.primary.transport_serial != cur.transport_serial {
                    self.session_gen.fetch_add(1, Ordering::SeqCst);
                }
                self.selected_device = Some(updated.primary.clone());
                if let Some(uid) = self.selected_user_id {
                    let view_gen = self.bump_view_generation();
                    self.load_packages_for_current_view(view_gen, uid).await;
                    self.cmd_refresh_history();
                }
            } else {
                self.bump_view_generation();
                self.selected_device = None;
                self.selected_user_id = None;
                self.last_dynamic = None;
                self.last_packages.clear();
                if let Some(first) = logical.first() {
                    self.cmd_select_device(&first.primary.physical_serial).await;
                } else {
                    self.emit("appdock://device-disconnected", &serde_json::json!({}));
                }
            }
        } else if let Some(first) = logical.first() {
            self.cmd_select_device(&first.primary.physical_serial).await;
        }
    }

    async fn cmd_select_device(&mut self, physical_serial: &str) {
        let Some(dev) = self
            .devices
            .iter()
            .find(|d| d.primary.physical_serial == physical_serial)
            .map(|d| d.primary.clone())
        else {
            self.emit(
                "appdock://notice",
                &NoticeDto::error(
                    format!("Device '{physical_serial}' is no longer connected."),
                    format!("Thiết bị '{physical_serial}' đã ngắt kết nối."),
                ),
            );
            return;
        };

        let view_gen = self.bump_view_generation();
        let sess_gen = self.session_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.selected_device = Some(dev.clone());
        self.selected_user_id = None;
        self.last_dynamic = None;

        let users_report = match discover_users(
            self.transport.as_ref(),
            &dev.transport_serial,
            dev.sdk_int,
            self.view_cancel.clone(),
        )
        .await
        {
            Ok(r) => r,
            Err(e) => {
                self.emit(
                    "appdock://notice",
                    &NoticeDto::error(
                        format!("Failed to discover Android users: {e}"),
                        format!("Không thể đọc danh sách hồ sơ Android: {e}"),
                    ),
                );
                return;
            }
        };

        let preferred_uid = users_report.preferred_user().map(|u| u.id);
        let unresolved_count = self
            .store
            .find_items_requiring_reconciliation(&dev.physical_serial)
            .ok()
            .map_or(0, |v| v.len());

        self.emit(
            "appdock://device-selected",
            &DeviceSelectedDto {
                view_gen,
                session_gen: sess_gen,
                device: DeviceDto::from(&dev),
                users: users_report.users.iter().map(UserDto::from).collect(),
                preferred_user_id: preferred_uid,
                unresolved_journal_count: unresolved_count,
            },
        );

        self.cmd_refresh_history();

        if let Some(uid) = preferred_uid {
            self.selected_user_id = Some(uid);
            self.load_packages_for_current_view(view_gen, uid).await;
        }
    }

    async fn cmd_select_user(&mut self, user_id: u32) {
        if self.selected_device.is_none() {
            return;
        }
        let view_gen = self.bump_view_generation();
        self.selected_user_id = Some(user_id);
        self.load_packages_for_current_view(view_gen, user_id).await;
        self.cmd_refresh_history();
    }

    async fn load_packages_for_current_view(&mut self, view_gen: u64, user_id: u32) {
        let Some(dev) = self.selected_device.clone() else {
            return;
        };
        let cancel = self.view_cancel.clone();
        let t0 = Instant::now();

        let (scan_res, dyn_res) = tokio::join!(
            scan_packages_for_user(
                self.transport.as_ref(),
                &dev.transport_serial,
                user_id,
                dev.sdk_int,
                false,
                cancel.clone(),
            ),
            probe_dynamic_protections(
                self.transport.as_ref(),
                &dev.transport_serial,
                user_id,
                dev.sdk_int,
                cancel.clone(),
            ),
        );

        if cancel.is_cancelled() || self.active_view_gen.load(Ordering::SeqCst) != view_gen {
            return;
        }

        let scan = match scan_res {
            Ok(s) => s,
            Err(e) => {
                self.emit(
                    "appdock://notice",
                    &NoticeDto::error(
                        format!("Package scan failed: {e}"),
                        format!("Quét danh sách ứng dụng thất bại: {e}"),
                    ),
                );
                return;
            }
        };

        let dynamic = match dyn_res {
            Ok(d) => d,
            Err(e) => {
                warn!(error = %e, "Dynamic protection probe failed; activating fail-closed");
                DynamicProtectionSnapshot::default()
            }
        };

        self.last_dynamic = Some(dynamic.clone());
        self.last_packages.clone_from(&scan.packages);

        // Hydrate cached real Android APK labels & icons from SQLite (<2ms, auto-invalidated if APK path changed).
        self.cached_labels.clear();
        let mut instant_icon_events: Vec<IconEventDto> = Vec::new();
        let mut hydrated_icon_pkgs: std::collections::HashSet<String> =
            std::collections::HashSet::new();
        if let Ok(db_visuals) = self
            .store
            .load_cached_visuals_for_device(&dev.physical_serial)
        {
            for pkg in &scan.packages {
                let Some((cached_path, lbl_opt, key_opt, size_opt)) =
                    db_visuals.get(pkg.package_id.as_str())
                else {
                    continue;
                };
                if cached_path != &pkg.base_apk_path {
                    continue;
                }
                if let Some(lbl) = lbl_opt {
                    self.cached_labels
                        .insert(pkg.package_id.as_str().to_string(), lbl.clone());
                }
                if let Some(key) = key_opt
                    && let Some(ref dir) = self.icons_dir
                {
                    let png_path = dir.join(format!("{key}.png"));
                    if png_path.exists() {
                        self.icon_store.register(key.clone(), png_path);
                        hydrated_icon_pkgs.insert(pkg.package_id.as_str().to_string());
                        instant_icon_events.push(IconEventDto {
                            view_gen,
                            package_id: pkg.package_id.as_str().to_string(),
                            status: "ready",
                            cache_key: Some(key.clone()),
                            size_bytes: *size_opt,
                            app_label: lbl_opt.clone(),
                        });
                    }
                }
            }
        }

        let mut rows = Vec::with_capacity(scan.packages.len());
        let mut cls_only = Vec::with_capacity(scan.packages.len());
        let mut warmup_targets: Vec<(PackageId, String)> = Vec::new();
        for pkg in &scan.packages {
            let cls = self
                .classify
                .classify(&pkg.package_id, &dev, Some(&dynamic));
            let cached_lbl = self
                .cached_labels
                .get(pkg.package_id.as_str())
                .map(String::as_str);
            rows.push(PackageRowDto::from_scanned_with_label(
                pkg, &cls, cached_lbl,
            ));
            cls_only.push(cls);

            // Queue low-priority background warmup ONLY for Home Screen / User apps missing a cached icon
            // (runs on separate 1-permit warmup semaphore so visible UI rows are never starved!).
            if (pkg.has_launcher || pkg.origin == PackageOrigin::User)
                && !pkg.base_apk_path.is_empty()
                && !hydrated_icon_pkgs.contains(pkg.package_id.as_str())
            {
                warmup_targets.push((pkg.package_id.clone(), pkg.base_apk_path.clone()));
            }
        }
        let coverage = ClassificationEngine::summarize_coverage(&cls_only, dev.rom_family);

        self.emit(
            "appdock://packages-loaded",
            &PackagesLoadedDto {
                view_gen,
                user_id,
                rows,
                counts: CountsDto::from(&scan.counts),
                dynamic: DynamicProtectionDto::from(&dynamic),
                coverage: CoverageDto::from(&coverage),
                elapsed_ms: u64::try_from(t0.elapsed().as_millis()).unwrap_or(u64::MAX),
                round_trips: scan.round_trips,
            },
        );

        // OTA Bloatware Drift Guard: detect previously disabled/removed packages that are now Enabled again.
        let drift_raw =
            detect_ota_drift(&self.store, &dev.physical_serial, user_id, &scan.packages);
        let drift_items: Vec<OtaDriftItemDto> = drift_raw
            .into_iter()
            .filter_map(|it| {
                let pid = PackageId::parse(&it.package_id).ok()?;
                let cls = self.classify.classify(&pid, &dev, Some(&dynamic));
                if cls.safety_locked {
                    return None;
                }
                Some(OtaDriftItemDto {
                    friendly_name: self.resolve_display_name(&it.package_id),
                    package_id: it.package_id,
                    previous_action: it.previous_action,
                    acted_at: it.acted_at,
                })
            })
            .collect();
        self.emit(
            "appdock://ota-drift",
            &OtaDriftDto {
                view_gen,
                items: drift_items,
            },
        );

        // Emit all disk-cached icons immediately (0 ADB round-trips!).
        for ev in instant_icon_events {
            self.emit("appdock://icon-event", &ev);
        }

        // Warm up remaining uncached Home Screen + User apps at low background priority
        // (automatically cancelled on device/user switch or rescan).
        for (pkg_id, apk_path) in warmup_targets {
            self.spawn_icon_task(pkg_id, apk_path, false, true);
        }
    }

    fn cmd_inspect_package(&self, package_id: PackageId) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        let view_gen = self.active_view_gen.load(Ordering::SeqCst);
        let cancel = self.view_cancel.clone();
        let transport = Arc::clone(&self.transport);
        let sem = Arc::clone(&self.inspect_sem);
        let sink = Arc::clone(&self.sink);
        let active_gen = Arc::clone(&self.active_view_gen);
        let scanned_opt = self
            .last_packages
            .iter()
            .find(|p| p.package_id == package_id)
            .cloned();
        let cached_storage = self
            .cached_storage
            .as_ref()
            .and_then(|ov| ov.packages.get(package_id.as_str()).copied());
        let cached_signals = self.cached_risk_signals.clone();

        tokio::spawn(async move {
            let Ok(_permit) = sem.acquire_owned().await else {
                return;
            };
            if cancel.is_cancelled() || active_gen.load(Ordering::SeqCst) != view_gen {
                return;
            }
            match inspect_package_details(
                transport.as_ref(),
                &dev.transport_serial,
                &package_id,
                uid,
                dev.sdk_int,
                cancel.clone(),
            )
            .await
            {
                Ok(mut details) => {
                    details.storage_bytes = cached_storage;
                    let risk = scanned_opt.as_ref().map(|sp| {
                        analyze_app_risk(sp, Some(&details), cached_signals.as_ref(), None)
                    });
                    if !cancel.is_cancelled()
                        && active_gen.load(Ordering::SeqCst) == view_gen
                        && let Ok(val) = serde_json::to_value(serde_json::json!({
                            "viewGen": view_gen,
                            "details": PackageDetailsDto::from_details(&details, dev.sdk_int, risk),
                        }))
                    {
                        sink.emit_json("appdock://package-details", val);
                    }
                }
                Err(err) => {
                    if !cancel.is_cancelled()
                        && active_gen.load(Ordering::SeqCst) == view_gen
                        && let Ok(val) = serde_json::to_value(serde_json::json!({
                            "viewGen": view_gen,
                            "packageId": package_id.as_str(),
                            "error": err.to_string(),
                        }))
                    {
                        sink.emit_json("appdock://package-details-error", val);
                    }
                }
            }
        });
    }

    fn cmd_request_icon(&self, package_id: PackageId, base_apk_path: String, force: bool) {
        self.spawn_icon_task(package_id, base_apk_path, force, false);
    }

    fn spawn_icon_task(
        &self,
        package_id: PackageId,
        base_apk_path: String,
        force: bool,
        is_background_warmup: bool,
    ) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        if base_apk_path.is_empty() {
            return;
        }
        let view_gen = self.active_view_gen.load(Ordering::SeqCst);
        let cancel = self.view_cancel.clone();
        let transport = Arc::clone(&self.transport);
        let stat_sem = Arc::clone(&self.stat_sem);
        let sem = if is_background_warmup {
            Arc::clone(&self.warmup_sem)
        } else {
            Arc::clone(&self.icon_sem)
        };
        let sink = Arc::clone(&self.sink);
        let active_gen = Arc::clone(&self.active_view_gen);
        let db_path = self.db_path.clone();
        let icons_dir = self.icons_dir.clone();
        let icon_store = Arc::clone(&self.icon_store);

        let max_apk_bytes = if force {
            MANUAL_ICON_MAX_APK_BYTES
        } else {
            match dev.connection {
                AdbConnectionKind::Usb => AUTO_ICON_MAX_APK_USB_BYTES,
                AdbConnectionKind::WifiTcpIp | AdbConnectionKind::WifiTls => {
                    AUTO_ICON_MAX_APK_WIFI_BYTES
                }
            }
        };

        tokio::spawn(async move {
            if cancel.is_cancelled() || active_gen.load(Ordering::SeqCst) != view_gen {
                return;
            }
            let emit_icon = |dto: IconEventDto| {
                if !cancel.is_cancelled()
                    && active_gen.load(Ordering::SeqCst) == view_gen
                    && let Ok(val) = serde_json::to_value(&dto)
                {
                    sink.emit_json("appdock://icon-event", val);
                }
            };

            // Fast phase: stat + local disk cache check (never blocked behind slow APK pulls!)
            let stat = {
                let Ok(_stat_permit) = stat_sem.acquire_owned().await else {
                    return;
                };
                if cancel.is_cancelled() || active_gen.load(Ordering::SeqCst) != view_gen {
                    return;
                }
                match transport
                    .sync_stat(&dev.transport_serial, &base_apk_path)
                    .await
                {
                    Ok(Some(st)) if st.size > 0 => st,
                    _ => {
                        emit_icon(IconEventDto {
                            view_gen,
                            package_id: package_id.as_str().to_string(),
                            status: "unavailable",
                            cache_key: None,
                            size_bytes: None,
                            app_label: None,
                        });
                        return;
                    }
                }
            };
            let apk_size = stat.size;
            let cache_key = compute_icon_cache_key_scoped(
                &dev.physical_serial,
                uid,
                package_id.as_str(),
                apk_size,
                stat.mtime,
                "",
            );
            let rel_png = format!("{cache_key}.png");
            let rel_none = format!("{cache_key}.none");
            let rel_label = format!("{cache_key}.label");

            // 1. Check disk/SQLite LRU cache first (0 APK transfer, never waits for download permits!)
            if let Some(ref dir) = icons_dir {
                let png_path = dir.join(&rel_png);
                let none_path = dir.join(&rel_none);
                let label_path = dir.join(&rel_label);
                let cached_label = load_cached_app_label(&label_path);
                if png_path.exists() {
                    let png_bg = png_path.clone();
                    let db_bg = db_path.clone();
                    let key_bg = cache_key.clone();
                    let ok = tokio::task::spawn_blocking(move || {
                        let valid = load_cached_icon_png_bytes(&png_bg).is_some();
                        if valid
                            && let Some(p) = db_bg
                            && let Ok(mut s) = AppDockStore::open(&p)
                        {
                            let _ = s.touch_icon_cache_entry(&key_bg);
                        }
                        valid
                    })
                    .await
                    .unwrap_or(false);

                    if ok {
                        icon_store.register(cache_key.clone(), png_path);
                        emit_icon(IconEventDto {
                            view_gen,
                            package_id: package_id.as_str().to_string(),
                            status: "ready",
                            cache_key: Some(cache_key),
                            size_bytes: Some(apk_size),
                            app_label: cached_label,
                        });
                        return;
                    }
                } else if none_path.exists() {
                    emit_icon(IconEventDto {
                        view_gen,
                        package_id: package_id.as_str().to_string(),
                        status: "unavailable",
                        cache_key: None,
                        size_bytes: Some(apk_size),
                        app_label: cached_label,
                    });
                    return;
                }
            }

            // Slow phase: acquire bounded download permit only when pulling an uncached APK over ADB
            let Ok(_permit) = sem.acquire_owned().await else {
                return;
            };
            if cancel.is_cancelled() || active_gen.load(Ordering::SeqCst) != view_gen {
                return;
            }

            // Helper to try lightweight sibling density split APKs (`split_config.*dpi.apk`,
            // typically 100 KB - 4 MB) so Play Store Split APKs & heavy apps (>60 MB base.apk)
            // still resolve real icons automatically without pulling a huge base.apk!
            let max_split_dpi_apk_bytes: u64 = 16 * 1024 * 1024;
            let parent_dir = base_apk_path.rsplit_once('/').map(|(d, _)| d.to_string());
            let try_split_dpi_icon = |preferred_paths: Vec<String>| {
                let transport = Arc::clone(&transport);
                let serial = dev.transport_serial.clone();
                let cancel = cancel.clone();
                let parent_dir = parent_dir.clone();
                async move {
                    let dir = parent_dir?;
                    for name in [
                        "split_config.xxhdpi.apk",
                        "split_config.xxxhdpi.apk",
                        "split_config.xhdpi.apk",
                        "split_config.hdpi.apk",
                    ] {
                        if cancel.is_cancelled() {
                            return None;
                        }
                        let candidate = format!("{dir}/{name}");
                        let Ok(Some(st)) = transport.sync_stat(&serial, &candidate).await else {
                            continue;
                        };
                        if st.size == 0 || st.size > max_split_dpi_apk_bytes {
                            continue;
                        }
                        let Ok(tmp) = tempfile::NamedTempFile::new() else {
                            return None;
                        };
                        let tmp_path = tmp.path().to_path_buf();
                        if transport
                            .sync_recv_file(&serial, &candidate, &tmp_path, cancel.clone())
                            .await
                            .is_err()
                        {
                            continue;
                        }
                        let paths_bg = preferred_paths.clone();
                        let decoded = tokio::task::spawn_blocking(move || {
                            let res = extract_icon_from_split_apk_file(&tmp_path, &paths_bg);
                            drop(tmp);
                            res
                        })
                        .await
                        .ok()
                        .flatten();
                        if decoded.is_some() {
                            return decoded;
                        }
                    }
                    None
                }
            };

            // 2. Enforce transport-aware size cap before pulling base.apk (try tiny split DPI APK first!)
            if apk_size > max_apk_bytes {
                if let Some(dec) = try_split_dpi_icon(Vec::new()).await {
                    let icons_dir_bg = icons_dir.clone();
                    let db_bg = db_path.clone();
                    let key_bg = cache_key.clone();
                    let rel_png_bg = rel_png.clone();
                    let serial_bg = dev.physical_serial.clone();
                    let pkg_bg = package_id.as_str().to_string();
                    let apk_path_bg = base_apk_path.clone();
                    let saved_dest = tokio::task::spawn_blocking(move || {
                        let dir = icons_dir_bg?;
                        let _ = std::fs::create_dir_all(&dir);
                        let dest = dir.join(&rel_png_bg);
                        if appdock_store::atomic_write_file(&dest, &dec.png_bytes).is_ok() {
                            if let Some(ref db_p) = db_bg
                                && let Ok(mut s) = AppDockStore::open(db_p)
                            {
                                let _ = s.upsert_icon_cache_entry(&IconCacheEntry {
                                    cache_key: key_bg.clone(),
                                    file_rel_path: rel_png_bg,
                                    size_bytes: dec.png_bytes.len() as u64,
                                    width: dec.width,
                                    height: dec.height,
                                });
                                let _ = s.upsert_package_visuals(
                                    &serial_bg,
                                    &pkg_bg,
                                    &apk_path_bg,
                                    "vi:v2",
                                    None,
                                    Some(key_bg.as_str()),
                                    Some(apk_size),
                                );
                            }
                            return Some(dest);
                        }
                        None
                    })
                    .await
                    .ok()
                    .flatten();

                    if let Some(dest) = saved_dest {
                        icon_store.register(cache_key.clone(), dest);
                        emit_icon(IconEventDto {
                            view_gen,
                            package_id: package_id.as_str().to_string(),
                            status: "ready",
                            cache_key: Some(cache_key),
                            size_bytes: Some(apk_size),
                            app_label: None,
                        });
                        return;
                    }
                }

                emit_icon(IconEventDto {
                    view_gen,
                    package_id: package_id.as_str().to_string(),
                    status: "tooLarge",
                    cache_key: None,
                    size_bytes: Some(apk_size),
                    app_label: None,
                });
                return;
            }

            // 3. Stream APK via ADB SYNC RECV to temporary file, extract 64x64 PNG + real label, save to LRU
            let Ok(tmp) = tempfile::NamedTempFile::new() else {
                return;
            };
            let tmp_path = tmp.path().to_path_buf();
            if transport
                .sync_recv_file(
                    &dev.transport_serial,
                    &base_apk_path,
                    &tmp_path,
                    cancel.clone(),
                )
                .await
                .is_err()
            {
                emit_icon(IconEventDto {
                    view_gen,
                    package_id: package_id.as_str().to_string(),
                    status: "unavailable",
                    cache_key: None,
                    size_bytes: Some(apk_size),
                    app_label: None,
                });
                return;
            }

            let mut visuals = tokio::task::spawn_blocking(move || {
                let v = extract_icon_and_label_from_apk_file(&tmp_path, "vi");
                drop(tmp);
                v
            })
            .await
            .unwrap_or_default();

            // If base.apk had no raster icon (common for Play Store Split APKs where mipmaps live
            // in split_config.*dpi.apk), check sibling density splits using exact resolved ARSC paths!
            if visuals.icon.is_none() {
                visuals.icon = try_split_dpi_icon(visuals.resolved_icon_paths.clone()).await;
            }

            let icons_dir_bg = icons_dir.clone();
            let db_bg = db_path.clone();
            let key_bg = cache_key.clone();
            let serial_bg = dev.physical_serial.clone();
            let pkg_bg = package_id.as_str().to_string();
            let apk_path_bg = base_apk_path.clone();
            let (saved_dest, extracted_label) = tokio::task::spawn_blocking(move || {
                let Some(dir) = icons_dir_bg else {
                    return (None, visuals.app_label);
                };
                let _ = std::fs::create_dir_all(&dir);

                if let Some(ref lbl) = visuals.app_label {
                    let _ = appdock_store::atomic_write_file(&dir.join(&rel_label), lbl.as_bytes());
                }

                let mut icon_dest: Option<PathBuf> = None;
                if let Some(dec) = visuals.icon {
                    let dest = dir.join(&rel_png);
                    if appdock_store::atomic_write_file(&dest, &dec.png_bytes).is_ok() {
                        if let Some(ref db_p) = db_bg
                            && let Ok(mut s) = AppDockStore::open(db_p)
                        {
                            let _ = s.upsert_icon_cache_entry(&IconCacheEntry {
                                cache_key: key_bg.clone(),
                                file_rel_path: rel_png,
                                size_bytes: dec.png_bytes.len() as u64,
                                width: dec.width,
                                height: dec.height,
                            });
                            if let Ok(evicted) =
                                s.evict_icons_lru(ICON_CACHE_MAX_BYTES, ICON_CACHE_MAX_ENTRIES)
                            {
                                for old_rel in evicted.evicted_rel_paths {
                                    let _ = std::fs::remove_file(dir.join(old_rel));
                                }
                            }
                        }
                        icon_dest = Some(dest);
                    }
                } else {
                    let _ = std::fs::write(dir.join(&rel_none), b"");
                }

                if (visuals.app_label.is_some() || icon_dest.is_some())
                    && let Some(ref db_p) = db_bg
                    && let Ok(mut s) = AppDockStore::open(db_p)
                {
                    let _ = s.upsert_package_visuals(
                        &serial_bg,
                        &pkg_bg,
                        &apk_path_bg,
                        "vi:v2",
                        visuals.app_label.as_deref(),
                        icon_dest.as_ref().map(|_| key_bg.as_str()),
                        Some(apk_size),
                    );
                }

                (icon_dest, visuals.app_label)
            })
            .await
            .unwrap_or((None, None));

            if let Some(dest) = saved_dest {
                icon_store.register(cache_key.clone(), dest);
                emit_icon(IconEventDto {
                    view_gen,
                    package_id: package_id.as_str().to_string(),
                    status: "ready",
                    cache_key: Some(cache_key),
                    size_bytes: Some(apk_size),
                    app_label: extracted_label,
                });
            } else {
                emit_icon(IconEventDto {
                    view_gen,
                    package_id: package_id.as_str().to_string(),
                    status: "unavailable",
                    cache_key: None,
                    size_bytes: Some(apk_size),
                    app_label: extracted_label,
                });
            }
        });
    }

    fn cmd_clear_icon_cache(&mut self) {
        let mut removed = 0usize;
        if let Some(ref dir) = self.icons_dir
            && let Ok(entries) = std::fs::read_dir(dir)
        {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().is_some_and(|e| e == "png" || e == "none")
                    && std::fs::remove_file(&p).is_ok()
                {
                    removed += 1;
                }
            }
        }
        let _ = self.store.evict_icons_lru(0, 0);
        self.icon_store.clear();
        self.emit("appdock://icon-cache-cleared", &serde_json::json!({}));
        self.emit(
            "appdock://notice",
            &NoticeDto::success(
                format!("Cleared {removed} cached app icon(s)."),
                format!("Đã dọn {removed} biểu tượng lưu tạm."),
            ),
        );
    }

    async fn cmd_build_dry_run(
        &mut self,
        input: DryRunRequestInput,
    ) -> Result<DryRunReportDto, String> {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return Err("Select an Android device and profile first.".into());
        };
        let mode = parse_safety_mode(&input.mode)?;
        if input.items.is_empty() {
            return Err("No apps selected for Dry Run.".into());
        }

        let mut items = Vec::with_capacity(input.items.len());
        for raw in &input.items {
            let package_id = PackageId::parse(&raw.package_id)
                .map_err(|e| format!("Invalid package ID '{}': {e}", raw.package_id))?;
            let action = parse_package_action(&raw.action)?;
            let cls = self
                .classify
                .classify(&package_id, &dev, self.last_dynamic.as_ref());
            items.push(PlanItemRequest {
                package_id,
                action,
                known_needed_by: cls.needed_by,
            });
        }

        let req = PlanRequest {
            target: OperationTarget {
                physical_serial: dev.physical_serial.clone(),
                transport_serial: dev.transport_serial.clone(),
                session_generation: self.session_gen.load(Ordering::SeqCst),
                user_id: uid,
            },
            mode,
            downgrade_system_uninstall_to_disable: input.downgrade_system_uninstall,
            max_plan_age_secs: Some(300),
            items,
        };

        let out = DryRunPlanner::build_plan(
            self.transport.as_ref(),
            &dev,
            &req,
            self.view_cancel.clone(),
        )
        .await
        .map_err(|e| format!("Dry Run failed: {e}"))?;

        let dto = DryRunReportDto::from_with_labels(&out.report, &self.cached_labels);
        // Keep the sealed ValidatedExecutionPlan strictly inside Rust!
        self.pending_plans
            .insert(out.plan.plan_id().to_string(), out.plan);
        Ok(dto)
    }

    async fn cmd_execute_plan(&mut self, input: ExecutePlanInput) -> Result<(), String> {
        // Atomic take enforces single-use anti-replay protection!
        let Some(plan) = self.pending_plans.remove(&input.plan_id) else {
            return Err(
                "Execution rejected: Dry Run plan is missing, already used, or expired. Review changes again."
                    .into(),
            );
        };

        let Some(dev) = self.selected_device.clone() else {
            return Err("No active device selected.".into());
        };

        let ack = input.to_acks();
        // Fast fail-early validation before capturing snapshot or running batch
        plan.check_freshness(jiff::Timestamp::now())
            .map_err(|e| format!("Plan expired: {e}"))?;
        plan.check_acknowledgments(&ack)
            .map_err(|e| format!("Safety acknowledgment required: {e}"))?;

        let total_steps = plan.steps().len();
        self.emit(
            "appdock://batch-progress",
            &BatchProgressDto::preparing(total_steps, input.capture_snapshot_first),
        );

        let snapshot_id = if input.capture_snapshot_first {
            match SnapshotEngine::capture_snapshot(
                self.transport.as_ref(),
                &mut self.store,
                &dev,
                plan.target().user_id,
                format!("Auto pre-operation ({})", plan.plan_id()),
                CancellationToken::new(),
            )
            .await
            {
                Ok(snap) => Some(snap.snapshot_id),
                Err(e) => {
                    let unresolved = self
                        .store
                        .find_items_requiring_reconciliation(&dev.physical_serial)
                        .map_or(0, |v| v.len());
                    self.emit(
                        "appdock://batch-finished",
                        &BatchFinishedDto {
                            op_id: plan.plan_id().to_string(),
                            status: "interrupted",
                            total: total_steps,
                            succeeded: 0,
                            failed: total_steps,
                            unresolved_journal_count: unresolved,
                            completed_items: Vec::new(),
                            failures: Vec::new(),
                        },
                    );
                    return Err(format!(
                        "Pre-operation snapshot failed; aborting for safety: {e}"
                    ));
                }
            }
        } else {
            None
        };

        let batch_cancel = CancellationToken::new();
        self.set_active_batch_cancel(Some(batch_cancel.clone()));

        let pre_view_gen = self.active_view_gen.load(Ordering::SeqCst);
        let pre_session_gen = self.session_gen.load(Ordering::SeqCst);
        let sess_gen = Arc::clone(&self.session_gen);
        let prog_sink = Arc::clone(&self.sink);
        let progress_labels = self.cached_labels.clone();
        let actions_by_pkg: HashMap<String, &'static str> = plan
            .steps()
            .iter()
            .map(|s| {
                (
                    s.package_id.as_str().to_string(),
                    action_str(s.effective_action),
                )
            })
            .collect();
        let exec_res = BatchExecutor::execute_with_progress(
            self.transport.as_ref(),
            &mut self.store,
            &self.locks,
            &plan,
            ack,
            ExecutionOptions {
                snapshot_id,
                ..ExecutionOptions::default()
            },
            move || sess_gen.load(Ordering::SeqCst),
            batch_cancel,
            move |upd| {
                if let Ok(val) = serde_json::to_value(BatchProgressDto::from_update_with_labels(
                    &upd,
                    &progress_labels,
                )) {
                    prog_sink.emit_json("appdock://batch-progress", val);
                }
            },
        )
        .await;
        self.set_active_batch_cancel(None);

        let unresolved = self
            .store
            .find_items_requiring_reconciliation(&dev.physical_serial)
            .map_or(0, |v| v.len());

        match exec_res {
            Ok(report) => {
                let view_gen = self.active_view_gen.load(Ordering::SeqCst);
                let target_still_active = view_gen == pre_view_gen
                    && self.session_gen.load(Ordering::SeqCst) == pre_session_gen
                    && self
                        .selected_device
                        .as_ref()
                        .is_some_and(|d| d.physical_serial == plan.target().physical_serial)
                    && self.selected_user_id == Some(plan.target().user_id);

                // Authoritative state sync: ONLY mutate `self.last_packages` from live-verified
                // device state (never synthesize state on disconnect/timeout/uncertain), and
                // ALWAYS update `self.last_packages` BEFORE emitting `appdock://package-delta`.
                if target_still_active {
                    for rec in &report.records {
                        if rec.outcome == StepExecutionOutcome::Skipped {
                            continue;
                        }
                        if let Ok(live_state) = verify_single_package_state(
                            self.transport.as_ref(),
                            &plan.target().transport_serial,
                            &rec.package_id,
                            plan.target().user_id,
                            plan.device_sdk(),
                            Duration::from_secs(8),
                            CancellationToken::new(),
                        )
                        .await
                        {
                            self.apply_verified_package_delta(&rec.package_id, &live_state);
                            let delta = package_delta_dto(view_gen, &rec.package_id, &live_state);
                            self.emit("appdock://package-delta", &delta);
                        }
                    }
                }
                let finished = BatchFinishedDto::from_report_with_actions(
                    &report,
                    unresolved,
                    &self.cached_labels,
                    &actions_by_pkg,
                );
                self.emit("appdock://batch-finished", &finished);
                self.cmd_refresh_history();
                Ok(())
            }
            Err(e) => {
                self.emit(
                    "appdock://batch-finished",
                    &BatchFinishedDto {
                        op_id: plan.plan_id().to_string(),
                        status: "interrupted",
                        total: total_steps,
                        succeeded: 0,
                        failed: total_steps,
                        unresolved_journal_count: unresolved,
                        completed_items: Vec::new(),
                        failures: Vec::new(),
                    },
                );
                Err(format!("Execution blocked/failed: {e}"))
            }
        }
    }

    /// Synchronizes authoritative `self.last_packages` strictly from a live-verified
    /// [`SinglePackageLiveState`] (never fabricates unverified state).
    fn apply_verified_package_delta(
        &mut self,
        package_id: &PackageId,
        live_state: &SinglePackageLiveState,
    ) {
        match live_state {
            SinglePackageLiveState::Absent => {
                self.last_packages.retain(|p| p.package_id != *package_id);
            }
            SinglePackageLiveState::Present {
                origin,
                state,
                base_apk_path,
            } => {
                if let Some(existing) = self
                    .last_packages
                    .iter_mut()
                    .find(|p| p.package_id == *package_id)
                {
                    existing.origin = *origin;
                    existing.state = *state;
                    if !base_apk_path.is_empty() {
                        existing.base_apk_path.clone_from(base_apk_path);
                    }
                } else {
                    self.last_packages.push(ScannedPackage {
                        package_id: package_id.clone(),
                        origin: *origin,
                        state: *state,
                        base_apk_path: base_apk_path.clone(),
                        apk_size_bytes: None,
                        has_launcher: false,
                    });
                }
            }
        }
    }

    async fn cmd_capture_snapshot(&mut self, label: String) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "savingState",
                subject: None,
                busy: true,
            },
        );
        let res = SnapshotEngine::capture_snapshot(
            self.transport.as_ref(),
            &mut self.store,
            &dev,
            uid,
            label,
            self.view_cancel.clone(),
        )
        .await;
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "savingState",
                subject: None,
                busy: false,
            },
        );
        match res {
            Ok(snap) => {
                let n = snap.packages.len();
                self.emit(
                    "appdock://notice",
                    &NoticeDto::success(
                        format!("Saved state for {n} apps (app data is not included)."),
                        format!("Đã lưu trạng thái của {n} ứng dụng (không gồm dữ liệu app)."),
                    ),
                );
                self.cmd_refresh_history();
            }
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error(
                    format!("Snapshot failed: {e}"),
                    format!("Lưu trạng thái thất bại: {e}"),
                ),
            ),
        }
    }

    fn cmd_diff_snapshot(&self, snapshot_id: &str) -> Result<SnapshotDiffDto, String> {
        let snap = self
            .store
            .load_snapshot(snapshot_id)
            .map_err(|e| format!("Snapshot load failed: {e}"))?
            .ok_or_else(|| format!("Snapshot '{snapshot_id}' not found."))?;
        let diff = SnapshotEngine::diff_snapshot(&snap, &self.last_packages);
        Ok(SnapshotDiffDto::from(&diff))
    }

    fn cmd_export_recovery_scripts(&self, dest_dir: &Path) {
        let (Some(dev), Some(uid)) = (self.selected_device.as_ref(), self.selected_user_id) else {
            return;
        };
        match RecoveryEngine::write_recovery_scripts(dest_dir, dev, uid, &self.last_packages) {
            Ok(w) => self.emit("appdock://notice", &notice_from_recovery_scripts(&w)),
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error(
                    format!("Recovery script export failed: {e}"),
                    format!("Xuất script khôi phục thất bại: {e}"),
                ),
            ),
        }
    }

    async fn cmd_reconcile_journal(&mut self) {
        let Some(dev) = self.selected_device.clone() else {
            return;
        };
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "syncingDevice",
                subject: None,
                busy: true,
            },
        );
        let res = RecoveryEngine::reconcile_device_journal(
            self.transport.as_ref(),
            &mut self.store,
            &dev,
            self.view_cancel.clone(),
        )
        .await;
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "syncingDevice",
                subject: None,
                busy: false,
            },
        );
        match res {
            Ok(rep) => {
                let view_gen = self.active_view_gen.load(Ordering::SeqCst);
                let active_uid = self.selected_user_id;
                let still_same_device = self
                    .selected_device
                    .as_ref()
                    .is_some_and(|d| d.physical_serial == dev.physical_serial);
                if still_same_device && let Some(uid) = active_uid {
                    for item in &rep.reconciled_items {
                        if item.user_id != uid {
                            continue;
                        }
                        if let Ok(pkg_id) = PackageId::parse(&item.package_id)
                            && let Ok(live_state) = verify_single_package_state(
                                self.transport.as_ref(),
                                &dev.transport_serial,
                                &pkg_id,
                                uid,
                                dev.sdk_int,
                                Duration::from_secs(8),
                                self.view_cancel.clone(),
                            )
                            .await
                        {
                            self.apply_verified_package_delta(&pkg_id, &live_state);
                            let delta = package_delta_dto(view_gen, &pkg_id, &live_state);
                            self.emit("appdock://package-delta", &delta);
                        }
                    }
                }
                let remaining = self
                    .store
                    .find_items_requiring_reconciliation(&dev.physical_serial)
                    .map_or(0, |v| v.len());
                self.emit(
                    "appdock://journal-reconciled",
                    &serde_json::json!({ "unresolvedCount": remaining }),
                );
                self.emit("appdock://notice", &notice_from_reconcile(&rep));
                self.cmd_refresh_history();
            }
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error(
                    format!("Device sync failed: {e}"),
                    format!("Kiểm tra thiết bị thất bại: {e}"),
                ),
            ),
        }
    }

    fn cmd_build_undo(&self, op_id: &str) -> Result<UndoProposalDto, String> {
        let prop = RecoveryEngine::build_undo_proposal(&self.store, op_id)
            .map_err(|e| format!("Undo proposal failed: {e}"))?;
        Ok(UndoProposalDto::from(&prop))
    }

    fn cmd_refresh_history(&self) {
        let Some(dev) = self.selected_device.as_ref() else {
            return;
        };
        let snap_ids = self
            .store
            .list_snapshots_for_device(&dev.physical_serial, self.selected_user_id)
            .unwrap_or_default();
        let mut snapshots = Vec::new();
        for id in snap_ids.into_iter().take(20) {
            if let Ok(Some(s)) = self.store.load_snapshot(&id) {
                snapshots.push(SnapshotDto::from(&s));
            }
        }

        let mut operations = Vec::new();
        if let Ok(ops) = self.store.list_recent_operations(&dev.physical_serial, 30) {
            for op in ops {
                let items = self
                    .store
                    .list_operation_items(&op.op_id)
                    .unwrap_or_default();
                operations.push(HistoryOperationDto::from_records(&op, &items));
            }
        }

        self.emit(
            "appdock://history-loaded",
            &HistoryLoadedDto {
                operations,
                snapshots,
            },
        );
    }

    async fn cmd_install_apks(
        &mut self,
        paths: &[PathBuf],
        allow_downgrade: bool,
        grant_runtime_permissions: bool,
    ) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        let bundle = match ApkInstaller::prepare_and_validate(paths) {
            Ok(b) => b,
            Err(e) => {
                self.emit(
                    "appdock://notice",
                    &NoticeDto::error(
                        format!("APK validation failed: {e}"),
                        format!("Kiểm tra tệp APK thất bại: {e}"),
                    ),
                );
                return;
            }
        };

        let source_label = bundle.source_label.clone();
        let split_count = bundle.splits.len();
        self.emit(
            "appdock://apk-install",
            &ApkInstallStatusDto::started(source_label.clone(), split_count),
        );
        let cancel = CancellationToken::new();
        self.set_active_batch_cancel(Some(cancel.clone()));
        let res = ApkInstaller::install(
            self.transport.as_ref(),
            &mut self.store,
            &self.locks,
            &dev,
            uid,
            &bundle,
            ApkInstallOptions {
                allow_downgrade,
                grant_runtime_permissions,
                ..ApkInstallOptions::default()
            },
            cancel,
        )
        .await;
        self.set_active_batch_cancel(None);

        match res {
            Ok(rep) => {
                let ok = rep.outcome == ApkInstallOutcome::Succeeded;
                self.emit(
                    "appdock://apk-install",
                    &ApkInstallStatusDto::finished(&rep),
                );
                self.cmd_refresh_history();
                if ok {
                    let view_gen = self.bump_view_generation();
                    self.load_packages_for_current_view(view_gen, uid).await;
                }
            }
            Err(e) => {
                // Emit ONLY `appdock://apk-install` (frontend `onApkInstall` surfaces a single
                // localized error toast; never emit a duplicate `appdock://notice`).
                self.emit(
                    "appdock://apk-install",
                    &ApkInstallStatusDto {
                        running: false,
                        label: Some(source_label),
                        split_count,
                        outcome: Some("failed"),
                        detail: Some(e.to_string()),
                    },
                );
            }
        }
    }

    async fn cmd_export_apk(&mut self, input: ExportApkInput) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        let Ok(package_id) = PackageId::parse(&input.package_id) else {
            return;
        };
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "exportingApk",
                subject: Some(package_id.as_str().to_string()),
                busy: true,
            },
        );
        let res = ApkExporter::export_package(
            self.transport.as_ref(),
            &dev,
            uid,
            &package_id,
            Path::new(&input.dest_dir),
            parse_export_format(input.split_folder),
            self.view_cancel.clone(),
        )
        .await;
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "exportingApk",
                subject: None,
                busy: false,
            },
        );
        match res {
            Ok(rep) => {
                let display = self.resolve_display_name(&rep.package_id);
                self.emit("appdock://notice", &notice_from_export(&rep, &display));
            }
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error(
                    format!("APK export failed: {e}"),
                    format!("Xuất APK thất bại: {e}"),
                ),
            ),
        }
    }

    async fn cmd_launch_package(&mut self, package_id: &PackageId) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        let display = self.resolve_display_name(package_id.as_str());
        match launch_package(
            self.transport.as_ref(),
            &dev,
            uid,
            package_id,
            self.view_cancel.clone(),
        )
        .await
        {
            Ok(_raw_stdout) => self.emit(
                "appdock://notice",
                &NoticeDto::success(
                    format!("Opened {display} on device."),
                    format!("Đã mở {display} trên điện thoại."),
                ),
            ),
            Err(e) => {
                let msg = e.to_string();
                let no_launcher = msg.contains("No launcher")
                    || msg.contains("no launchable")
                    || msg.contains("resolve-activity");
                if no_launcher {
                    self.emit(
                        "appdock://notice",
                        &NoticeDto::info(
                            format!("{display} runs in the background and has no screen to open."),
                            format!("{display} chạy nền và không có giao diện để mở."),
                        ),
                    );
                } else {
                    self.emit(
                        "appdock://notice",
                        &NoticeDto::error(
                            format!("Could not open {display}."),
                            format!("Không thể mở {display} trên điện thoại."),
                        ),
                    );
                }
            }
        }
    }

    async fn cmd_force_stop_package(&mut self, package_id: &PackageId) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        let display = self.resolve_display_name(package_id.as_str());
        match force_stop_package(
            self.transport.as_ref(),
            &dev,
            uid,
            package_id,
            self.view_cancel.clone(),
        )
        .await
        {
            Ok(()) => {
                let view_gen = self.active_view_gen.load(Ordering::SeqCst);
                self.emit(
                    "appdock://package-stopped",
                    &PackageStoppedDto {
                        view_gen,
                        package_id: package_id.as_str().to_string(),
                    },
                );
                self.emit(
                    "appdock://notice",
                    &NoticeDto::success(
                        format!("Stopped {display}."),
                        format!("Đã buộc dừng {display}."),
                    ),
                );
            }
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error(
                    format!("Could not stop {display}: {e}"),
                    format!("Không thể buộc dừng {display}: {e}"),
                ),
            ),
        }
    }

    fn cmd_export_profile(&self, input: ExportProfileInput) {
        let Some(dev) = self.selected_device.as_ref() else {
            return;
        };
        let selected_set: Option<BTreeSet<PackageId>> = input.selected_only.map(|list| {
            list.into_iter()
                .filter_map(|s| PackageId::parse(&s).ok())
                .collect()
        });
        let dest = PathBuf::from(&input.dest_path);
        match ProfileEngine::export_from_device_packages(
            &input.name,
            &input.description,
            dev,
            &self.last_packages,
            selected_set.as_ref(),
            PackageAction::Disable,
        )
        .and_then(|profile| {
            let count = profile.entries.len();
            ProfileEngine::save_to_file(&dest, &profile)?;
            Ok(count)
        }) {
            Ok(count) => self.emit(
                "appdock://notice",
                &NoticeDto::success(
                    format!("Saved profile '{}' ({count} apps).", input.name),
                    format!("Đã lưu cấu hình '{}' ({count} ứng dụng).", input.name),
                ),
            ),
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error(
                    format!("Profile save failed: {e}"),
                    format!("Lưu cấu hình thất bại: {e}"),
                ),
            ),
        }
    }

    fn cmd_load_profile(&self, path: &Path) -> Result<ProfileEvalDto, String> {
        let Some(dev) = self.selected_device.as_ref() else {
            return Err("Connect a device first.".into());
        };
        let eval = ProfileEngine::load_from_file(path)
            .and_then(|p| ProfileEngine::evaluate_for_device(&p, dev, &self.last_packages))
            .map_err(|e| format!("Profile load failed: {e}"))?;
        Ok(ProfileEvalDto::from(&eval))
    }

    fn current_catalog_status(&self, updating: bool) -> CatalogStatusDto {
        let installed = self
            .catalog_mgr
            .as_ref()
            .map(CatalogManager::installed_catalogs)
            .unwrap_or_default()
            .iter()
            .map(CatalogInfoDto::from)
            .collect();
        CatalogStatusDto {
            installed_catalogs: installed,
            updating,
        }
    }

    fn emit_catalog_status(&self, updating: bool) {
        self.emit(
            "appdock://catalog-status",
            &self.current_catalog_status(updating),
        );
    }

    fn reclassify_in_memory(&self) {
        let Some(dev) = self.selected_device.as_ref() else {
            return;
        };
        if self.last_packages.is_empty() {
            return;
        }
        let view_gen = self.active_view_gen.load(Ordering::SeqCst);
        let mut rows = Vec::with_capacity(self.last_packages.len());
        let mut cls_only = Vec::with_capacity(self.last_packages.len());
        for pkg in &self.last_packages {
            let cls = self
                .classify
                .classify(&pkg.package_id, dev, self.last_dynamic.as_ref());
            let cached_lbl = self
                .cached_labels
                .get(pkg.package_id.as_str())
                .map(String::as_str);
            rows.push(PackageRowDto::from_scanned_with_label(
                pkg, &cls, cached_lbl,
            ));
            cls_only.push(cls);
        }
        let coverage = ClassificationEngine::summarize_coverage(&cls_only, dev.rom_family);
        self.emit(
            "appdock://packages-reclassified",
            &serde_json::json!({
                "viewGen": view_gen,
                "rows": rows,
                "coverage": CoverageDto::from(&coverage),
            }),
        );
    }

    async fn cmd_download_external_uad(&mut self, consent_acknowledged: bool) {
        let Some(ref mgr) = self.catalog_mgr else {
            return;
        };
        let root_dir = mgr.root_dir().to_path_buf();
        self.emit_catalog_status(true);
        let res = tokio::task::spawn_blocking(move || {
            let mut m = CatalogManager::open(root_dir)?;
            let info =
                m.download_external_uad_https(OFFICIAL_UAD_NG_JSON_URL, consent_acknowledged)?;
            Ok::<_, appdock_classify::ClassifyError>((m, info))
        })
        .await;
        match res {
            Ok(Ok((updated, info))) => {
                self.classify = updated.build_engine();
                self.catalog_mgr = Some(updated);
                self.emit_catalog_status(false);
                self.reclassify_in_memory();
                self.emit(
                    "appdock://notice",
                    &NoticeDto::success(
                        format!("Updated community database ({} apps).", info.entry_count),
                        format!(
                            "Đã cập nhật cơ sở dữ liệu cộng đồng ({} ứng dụng).",
                            info.entry_count
                        ),
                    ),
                );
            }
            Ok(Err(e)) => {
                self.emit_catalog_status(false);
                self.emit(
                    "appdock://notice",
                    &NoticeDto::error(
                        format!("Download failed: {e}"),
                        format!("Tải xuống thất bại: {e}"),
                    ),
                );
            }
            Err(e) => {
                self.emit_catalog_status(false);
                self.emit(
                    "appdock://notice",
                    &NoticeDto::error(format!("Worker error: {e}"), format!("Lỗi tác vụ: {e}")),
                );
            }
        }
    }

    fn cmd_import_external_uad(&mut self, path: &Path, license_acknowledged: bool) {
        let Some(ref mut mgr) = self.catalog_mgr else {
            return;
        };
        match mgr.import_external_uad_file(path, license_acknowledged) {
            Ok(info) => {
                self.classify = mgr.build_engine();
                self.emit_catalog_status(false);
                self.reclassify_in_memory();
                self.emit(
                    "appdock://notice",
                    &NoticeDto::success(
                        format!("Imported community database ({} apps).", info.entry_count),
                        format!(
                            "Đã nhập cơ sở dữ liệu cộng đồng ({} ứng dụng).",
                            info.entry_count
                        ),
                    ),
                );
            }
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error(
                    format!("Import failed: {e}"),
                    format!("Nhập tệp thất bại: {e}"),
                ),
            ),
        }
    }

    fn cmd_set_external_enabled(&mut self, enabled: bool) {
        if let Some(ref mut mgr) = self.catalog_mgr {
            if let Err(e) = mgr.set_external_enabled(enabled) {
                self.emit(
                    "appdock://notice",
                    &NoticeDto::error(format!("Failed: {e}"), format!("Thất bại: {e}")),
                );
                return;
            }
            self.classify = mgr.build_engine();
        } else {
            self.classify.set_external_enabled(enabled);
        }
        self.emit_catalog_status(false);
        self.reclassify_in_memory();
    }

    fn cmd_rollback_external(&mut self) {
        let Some(ref mut mgr) = self.catalog_mgr else {
            return;
        };
        match mgr.rollback_external_uad() {
            Ok(info) => {
                self.classify = mgr.build_engine();
                self.emit_catalog_status(false);
                self.reclassify_in_memory();
                self.emit(
                    "appdock://notice",
                    &NoticeDto::success(
                        format!("Rolled back database ({} apps).", info.entry_count),
                        format!(
                            "Đã quay lại phiên bản trước ({} ứng dụng).",
                            info.entry_count
                        ),
                    ),
                );
            }
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error(
                    format!("Rollback failed: {e}"),
                    format!("Quay lại bản trước thất bại: {e}"),
                ),
            ),
        }
    }

    fn cmd_remove_external(&mut self) {
        let Some(ref mut mgr) = self.catalog_mgr else {
            return;
        };
        match mgr.remove_external_uad() {
            Ok(()) => {
                self.classify = mgr.build_engine();
                self.emit_catalog_status(false);
                self.reclassify_in_memory();
                self.emit(
                    "appdock://notice",
                    &NoticeDto::info(
                        "Removed community database; using built-in database only.",
                        "Đã xóa cơ sở dữ liệu cộng đồng; chỉ dùng cơ sở dữ liệu mặc định.",
                    ),
                );
            }
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error(format!("Remove failed: {e}"), format!("Xóa thất bại: {e}")),
            ),
        }
    }

    async fn cmd_connect_wifi(&mut self, endpoint: &str) {
        let Some(ref adb) = self.raw_adb else {
            return;
        };
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "connectingWifi",
                subject: Some(endpoint.to_string()),
                busy: true,
            },
        );
        let res = adb.connect_wifi(endpoint).await;
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "connectingWifi",
                subject: None,
                busy: false,
            },
        );
        match res {
            Ok(msg) => {
                info!(endpoint, msg, "Wireless ADB connected");
                self.emit(
                    "appdock://notice",
                    &NoticeDto::success(
                        format!("Connected over Wi-Fi ({endpoint})."),
                        format!("Đã kết nối qua Wi-Fi ({endpoint})."),
                    ),
                );
                self.cmd_refresh_devices().await;
            }
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error(
                    format!("Wi-Fi connection failed: {e}"),
                    format!("Kết nối Wi-Fi thất bại: {e}"),
                ),
            ),
        }
    }

    async fn cmd_pair_wireless(&mut self, endpoint: &str, code: &str) {
        let Some(ref adb) = self.raw_adb else {
            return;
        };
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "pairingWifi",
                subject: Some(endpoint.to_string()),
                busy: true,
            },
        );
        let res = adb.pair_wireless(endpoint, code).await;
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "pairingWifi",
                subject: None,
                busy: false,
            },
        );
        match res {
            Ok(msg) => {
                info!(endpoint, msg, "Wireless Debugging paired");
                self.emit(
                    "appdock://notice",
                    &NoticeDto::success(
                        format!("Paired wireless device ({endpoint})."),
                        format!("Đã ghép đôi thiết bị không dây ({endpoint})."),
                    ),
                );
            }
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error(
                    format!("Wireless pairing failed: {e}"),
                    format!("Ghép đôi thất bại: {e}"),
                ),
            ),
        }
    }

    async fn cmd_enable_usb_tcpip(&mut self, port: u16, confirmed: bool) -> Result<String, String> {
        if !confirmed {
            return Err(
                "Explicit user confirmation is required before enabling ADB over TCP/IP.".into(),
            );
        }
        if port == 0 {
            return Err("TCP/IP port must be non-zero.".into());
        }
        let Some(ref adb) = self.raw_adb else {
            return Err("ADB client unavailable in current session.".into());
        };
        let Some(dev) = self.selected_device.clone() else {
            return Err("Connect a USB Android device first.".into());
        };
        if dev.connection != AdbConnectionKind::Usb {
            return Err(
                "Active device is not connected over USB. Plug in USB to enable TCP/IP mode."
                    .into(),
            );
        }
        let live_serial = verify_device_physical_serial(
            self.transport.as_ref(),
            &dev.transport_serial,
            Duration::from_secs(8),
            CancellationToken::new(),
        )
        .await
        .map_err(|e| format!("Failed to verify device identity before enabling TCP/IP: {e}"))?;
        if live_serial != dev.physical_serial {
            return Err(format!(
                "Device identity mismatch: expected '{}', got '{}'. Aborted.",
                dev.physical_serial, live_serial
            ));
        }

        let reply = adb
            .enable_tcpip(&dev.transport_serial, port)
            .await
            .map_err(|e| format!("Failed to enable TCP/IP on port {port}: {e}"))?;
        let summary = if reply.is_empty() {
            format!(
                "Enabled ADB TCP/IP on port {port} for {}.",
                dev.display_name
            )
        } else {
            reply
        };
        self.emit(
            "appdock://notice",
            &NoticeDto::success(
                summary.clone(),
                format!(
                    "Đã bật kết nối Wi-Fi (cổng {port}) trên {}.",
                    dev.display_name
                ),
            ),
        );
        Ok(summary)
    }
}

fn package_delta_dto(
    view_gen: u64,
    package_id: &PackageId,
    live_state: &SinglePackageLiveState,
) -> PackageDeltaDto {
    match live_state {
        SinglePackageLiveState::Absent => PackageDeltaDto {
            view_gen,
            package_id: package_id.as_str().to_string(),
            present: false,
            origin: None,
            state: None,
        },
        SinglePackageLiveState::Present { origin, state, .. } => PackageDeltaDto {
            view_gen,
            package_id: package_id.as_str().to_string(),
            present: true,
            origin: Some(origin_str(*origin)),
            state: Some(state_str(*state)),
        },
    }
}
