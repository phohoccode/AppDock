//! Secure Tokio backend actor for AppDock Desktop v2.
//!
//! All business logic, ADB smart sockets, Safety Engine planning, sealed
//! `ValidatedExecutionPlan` storage, SQLite WAL journaling, and bounded icon
//! extraction live strictly in Rust — the React frontend is treated as untrusted.

mod apk_and_profile;
mod catalog;
mod device_scan;
mod execution;
mod icon_store;
mod recovery;
mod system_tools;
mod wireless;

pub use icon_store::{IconStore, is_valid_icon_cache_key};

use crate::dto::{
    ApkPreInstallCheckDto, BatchRestrictInput, BatchRestrictReportDto, BisectViewDto,
    CatalogStatusDto, ControlPlanRequestInput, DeviceLagAuditDto, DryRunReportDto,
    DryRunRequestInput, ExecuteControlPlanInput, ExecutePlanInput, ExportApkInput,
    ExportProfileInput, PostOtaReapplyDryRunDto, PreOtaBackupDryRunDto, ProfileEvalDto,
    QrPairingSessionDto, RiskSignalsDto, SnapshotDiffDto, SnapshotDto, StorageOverviewDto,
    TameBatchReportDto, TamePackagesInput, TamePreviewDto, UndoProposalDto, UntameBatchReportDto,
    UntamePackagesInput, WirelessServiceDto, humanize_package_id,
};
use appdock_adb::{AdbClient, AdbTransport, discover_wireless_services};
use appdock_android::{
    DeviceFingerprint, DeviceHealthSnapshot, DeviceRiskSignals, ForegroundOverlayReport,
    LogicalDevice, PackageDetails, PackageId, RunningProcessRam, ScannedPackage, StorageOverview,
};
use appdock_classify::{CatalogManager, ClassificationEngine, fetch_bounded_https};
use appdock_core::{
    APPDOCK_RELEASES_API_URL, CuratedProfileSummary, DeviceLockRegistry, UpdateCheckResult,
    list_curated_profiles, parse_release_response_bytes,
};
use appdock_safety::{
    ControlPlanPreview, DynamicProtectionSnapshot, SystemTweakAction, TweakPlanPreview,
    ValidatedControlPlan, ValidatedExecutionPlan, ValidatedTweakPlan,
};
use appdock_store::AppDockStore;
use device_scan::run_device_hotplug_tracker;
use icon_store::IconDbWorker;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;
use tokio::sync::{Semaphore, mpsc, oneshot};
use tokio_util::sync::CancellationToken;

/// Event emitter abstraction so `DesktopController` is 100% testable without a Tauri window.
pub trait EventSink: Send + Sync + 'static {
    fn emit_json(&self, event: &str, payload: serde_json::Value);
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
    InspectApkForInstall {
        paths: Vec<PathBuf>,
        reply: oneshot::Sender<Result<ApkPreInstallCheckDto, String>>,
    },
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
    CachePackageDetails {
        view_gen: u64,
        package_id: String,
        details: Box<PackageDetails>,
    },
    PreviewTamePackages {
        input: TamePackagesInput,
        reply: oneshot::Sender<Result<TamePreviewDto, String>>,
    },
    ApplyTamePackages {
        input: TamePackagesInput,
        reply: oneshot::Sender<Result<TameBatchReportDto, String>>,
    },
    UntamePackages {
        input: UntamePackagesInput,
        reply: oneshot::Sender<Result<UntameBatchReportDto, String>>,
    },
    GetOemAssistantReport {
        reply: oneshot::Sender<Result<appdock_core::OemAssistantReport, String>>,
    },
    RunPostDebloatHealthCheck {
        reply: oneshot::Sender<Result<appdock_core::PostDebloatHealthReport, String>>,
    },
    StartCulpritBisect {
        op_id: String,
        reply: oneshot::Sender<Result<BisectViewDto, String>>,
    },
    AdvanceCulpritBisect {
        session_id: String,
        verdict: String,
        note: Option<String>,
        reply: oneshot::Sender<Result<BisectViewDto, String>>,
    },
    ContinueCulpritBisectMulti {
        session_id: String,
        reply: oneshot::Sender<Result<BisectViewDto, String>>,
    },
    CancelCulpritBisect {
        session_id: String,
        reply: oneshot::Sender<Result<BisectViewDto, String>>,
    },
    ResumeCulpritBisect {
        session_id: String,
        reply: oneshot::Sender<Result<BisectViewDto, String>>,
    },
    ListCulpritBisectSessions {
        reply: oneshot::Sender<Result<Vec<BisectViewDto>, String>>,
    },
    PreparePreOtaRestore {
        restore_mode: String,
        safety_mode: String,
        reply: oneshot::Sender<Result<PreOtaBackupDryRunDto, String>>,
    },
    PreviewPostOtaReapply {
        snapshot_id: String,
        safety_mode: String,
        downgrade_system_uninstall: bool,
        reply: oneshot::Sender<Result<PostOtaReapplyDryRunDto, String>>,
    },
    ListPreOtaSnapshots {
        reply: oneshot::Sender<Result<Vec<SnapshotDto>, String>>,
    },
    RunMultiProfileAudit {
        reply: oneshot::Sender<Result<appdock_core::MultiProfileAuditReport, String>>,
    },
    InspectTvLauncherWizard {
        reply: oneshot::Sender<Result<appdock_core::TvLauncherWizardReport, String>>,
    },
}

pub struct DesktopController {
    cmd_tx: mpsc::UnboundedSender<BackendCmd>,
    active_view_gen: Arc<AtomicU64>,
    active_batch_cancel: Arc<StdMutex<Option<CancellationToken>>>,
    shutdown_cancel: CancellationToken,
    icon_store: Arc<IconStore>,
    icon_db_worker: Option<IconDbWorker>,
    _runtime: Option<tokio::runtime::Runtime>,
}

impl Drop for DesktopController {
    fn drop(&mut self) {
        self.shutdown_cancel.cancel();
        if let Some(worker) = self.icon_db_worker.take() {
            worker.shutdown_and_join();
        }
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
        let icon_db_worker = actor.icon_db_worker.clone();
        rt.spawn(actor.run(cmd_rx, shutdown_cancel.clone()));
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
            icon_db_worker,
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
        tokio::spawn(actor.run(cmd_rx, shutdown_cancel.clone()));

        Self {
            cmd_tx,
            active_view_gen,
            active_batch_cancel,
            shutdown_cancel,
            icon_store,
            icon_db_worker: None,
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
        tokio::spawn(actor.run(cmd_rx, shutdown_cancel.clone()));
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
            icon_db_worker: None,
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

    pub async fn inspect_apk_for_install(
        &self,
        paths: Vec<PathBuf>,
    ) -> Result<ApkPreInstallCheckDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::InspectApkForInstall { paths, reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before APK inspection finished".to_string())?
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

    pub async fn preview_tame_packages(
        &self,
        input: TamePackagesInput,
    ) -> Result<TamePreviewDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::PreviewTamePackages { input, reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before tame preview finished".to_string())?
    }

    pub async fn apply_tame_packages(
        &self,
        input: TamePackagesInput,
    ) -> Result<TameBatchReportDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::ApplyTamePackages { input, reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before tame execution finished".to_string())?
    }

    pub async fn untame_packages(
        &self,
        input: UntamePackagesInput,
    ) -> Result<UntameBatchReportDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::UntamePackages { input, reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before untame finished".to_string())?
    }

    pub async fn get_oem_assistant_report(
        &self,
    ) -> Result<appdock_core::OemAssistantReport, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::GetOemAssistantReport { reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before OEM report returned".to_string())?
    }

    pub async fn run_post_debloat_health_check(
        &self,
    ) -> Result<appdock_core::PostDebloatHealthReport, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::RunPostDebloatHealthCheck { reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before health check finished".to_string())?
    }

    pub async fn start_culprit_bisect(&self, op_id: String) -> Result<BisectViewDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::StartCulpritBisect { op_id, reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before bisect started".to_string())?
    }

    pub async fn advance_culprit_bisect(
        &self,
        session_id: String,
        verdict: String,
        note: Option<String>,
    ) -> Result<BisectViewDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::AdvanceCulpritBisect {
            session_id,
            verdict,
            note,
            reply: tx,
        })?;
        rx.await
            .map_err(|_| "Backend closed before bisect advanced".to_string())?
    }

    pub async fn continue_culprit_bisect_multi(
        &self,
        session_id: String,
    ) -> Result<BisectViewDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::ContinueCulpritBisectMulti {
            session_id,
            reply: tx,
        })?;
        rx.await
            .map_err(|_| "Backend closed before multi-culprit step".to_string())?
    }

    pub async fn cancel_culprit_bisect(&self, session_id: String) -> Result<BisectViewDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::CancelCulpritBisect {
            session_id,
            reply: tx,
        })?;
        rx.await
            .map_err(|_| "Backend closed before bisect cancel".to_string())?
    }

    pub async fn resume_culprit_bisect(&self, session_id: String) -> Result<BisectViewDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::ResumeCulpritBisect {
            session_id,
            reply: tx,
        })?;
        rx.await
            .map_err(|_| "Backend closed before bisect resume".to_string())?
    }

    pub async fn list_culprit_bisect_sessions(&self) -> Result<Vec<BisectViewDto>, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::ListCulpritBisectSessions { reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before bisect list returned".to_string())?
    }

    pub async fn prepare_pre_ota_restore(
        &self,
        restore_mode: String,
        safety_mode: String,
    ) -> Result<PreOtaBackupDryRunDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::PreparePreOtaRestore {
            restore_mode,
            safety_mode,
            reply: tx,
        })?;
        rx.await
            .map_err(|_| "Backend closed before Pre-OTA prepare finished".to_string())?
    }

    pub async fn preview_post_ota_reapply(
        &self,
        snapshot_id: String,
        safety_mode: String,
        downgrade_system_uninstall: bool,
    ) -> Result<PostOtaReapplyDryRunDto, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::PreviewPostOtaReapply {
            snapshot_id,
            safety_mode,
            downgrade_system_uninstall,
            reply: tx,
        })?;
        rx.await
            .map_err(|_| "Backend closed before Post-OTA re-apply preview finished".to_string())?
    }

    pub async fn list_pre_ota_snapshots(&self) -> Result<Vec<SnapshotDto>, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::ListPreOtaSnapshots { reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before Pre-OTA snapshots returned".to_string())?
    }

    pub async fn run_multi_profile_audit(
        &self,
    ) -> Result<appdock_core::MultiProfileAuditReport, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::RunMultiProfileAudit { reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before multi-profile audit finished".to_string())?
    }

    pub async fn inspect_tv_launcher_wizard(
        &self,
    ) -> Result<appdock_core::TvLauncherWizardReport, String> {
        let (tx, rx) = oneshot::channel();
        self.send(BackendCmd::InspectTvLauncherWizard { reply: tx })?;
        rx.await
            .map_err(|_| "Backend closed before TV launcher wizard finished".to_string())?
    }
}

struct DesktopActor {
    transport: Arc<dyn AdbTransport>,
    raw_adb: Option<Arc<AdbClient>>,
    store: AppDockStore,
    icon_db_worker: Option<IconDbWorker>,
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
    pending_icon_tasks: Arc<AtomicUsize>,
    inflight_icons: Arc<StdMutex<HashSet<String>>>,

    devices: Vec<LogicalDevice>,
    /// Session-scoped device fingerprint cache keyed by `transport_serial`, storing
    /// `(transport_id, DeviceFingerprint)` and invalidated on disconnect or `transport_id` change.
    probed_device_cache: HashMap<String, (Option<String>, DeviceFingerprint)>,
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
    cached_details: HashMap<String, PackageDetails>,
    recent_error_notes: Vec<String>,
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
        let icon_db_worker = db_path.map(|p| IconDbWorker::spawn(p, Arc::clone(&icon_store)));
        Self {
            transport,
            raw_adb,
            store,
            icon_db_worker,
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
            pending_icon_tasks: Arc::new(AtomicUsize::new(0)),
            inflight_icons: Arc::new(StdMutex::new(HashSet::new())),
            devices: Vec::new(),
            probed_device_cache: HashMap::new(),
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
            cached_details: HashMap::new(),
            recent_error_notes: Vec::new(),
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
        if let Some(tok) = self.ad_trap_cancel.take() {
            tok.cancel();
        }
        self.pending_plans.clear();
        self.pending_control_plans.clear();
        self.pending_tweak_plans.clear();
        self.cached_health = None;
        self.cached_storage = None;
        self.cached_risk_signals = None;
        self.cached_details.clear();
        self.recent_error_notes.clear();
        self.inflight_icons
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        self.active_view_gen.fetch_add(1, Ordering::SeqCst) + 1
    }

    async fn run(
        mut self,
        mut cmd_rx: mpsc::UnboundedReceiver<BackendCmd>,
        shutdown_cancel: CancellationToken,
    ) {
        self.emit_catalog_status(false);
        loop {
            let cmd = tokio::select! {
                biased;
                () = shutdown_cancel.cancelled() => break,
                next = cmd_rx.recv() => match next {
                    Some(c) => c,
                    None => break,
                },
            };
            self.handle_cmd(cmd).await;
        }
        self.view_cancel.cancel();
        if let Some(tok) = self.ad_trap_cancel.take() {
            tok.cancel();
        }
        if let Some(tok) = self.qr_pairing_cancel.take() {
            tok.cancel();
        }
        if let Some(bc) = self
            .active_batch_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            bc.cancel();
        }
        if let Some(worker) = self.icon_db_worker.take() {
            let _ = tokio::task::spawn_blocking(move || worker.shutdown_and_join()).await;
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
            BackendCmd::InspectApkForInstall { paths, reply } => {
                let _ = reply.send(self.cmd_inspect_apk_for_install(&paths).await);
            }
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
            BackendCmd::CachePackageDetails {
                view_gen,
                package_id,
                details,
            } => {
                if self.active_view_gen.load(Ordering::SeqCst) == view_gen {
                    self.cached_details.insert(package_id, *details);
                }
            }
            BackendCmd::PreviewTamePackages { input, reply } => {
                let res = self.cmd_preview_tame_packages(input);
                let _ = reply.send(res);
            }
            BackendCmd::ApplyTamePackages { input, reply } => {
                let res = self.cmd_apply_tame_packages(input).await;
                let _ = reply.send(res);
            }
            BackendCmd::UntamePackages { input, reply } => {
                let res = self.cmd_untame_packages(input).await;
                let _ = reply.send(res);
            }
            BackendCmd::GetOemAssistantReport { reply } => {
                let res = self.cmd_get_oem_assistant_report();
                let _ = reply.send(res);
            }
            BackendCmd::RunPostDebloatHealthCheck { reply } => {
                let res = self.cmd_run_post_debloat_health_check().await;
                let _ = reply.send(res);
            }
            BackendCmd::StartCulpritBisect { op_id, reply } => {
                let res = self.cmd_start_culprit_bisect(&op_id);
                let _ = reply.send(res);
            }
            BackendCmd::AdvanceCulpritBisect {
                session_id,
                verdict,
                note,
                reply,
            } => {
                let res = self.cmd_advance_culprit_bisect(&session_id, &verdict, note);
                let _ = reply.send(res);
            }
            BackendCmd::ContinueCulpritBisectMulti { session_id, reply } => {
                let res = self.cmd_continue_culprit_bisect_multi(&session_id);
                let _ = reply.send(res);
            }
            BackendCmd::CancelCulpritBisect { session_id, reply } => {
                let res = self.cmd_cancel_culprit_bisect(&session_id);
                let _ = reply.send(res);
            }
            BackendCmd::ResumeCulpritBisect { session_id, reply } => {
                let res = self.cmd_resume_culprit_bisect(&session_id);
                let _ = reply.send(res);
            }
            BackendCmd::ListCulpritBisectSessions { reply } => {
                let res = self.cmd_list_culprit_bisect_sessions();
                let _ = reply.send(res);
            }
            BackendCmd::PreparePreOtaRestore {
                restore_mode,
                safety_mode,
                reply,
            } => {
                let res = self
                    .cmd_prepare_pre_ota_restore(&restore_mode, &safety_mode)
                    .await;
                let _ = reply.send(res);
            }
            BackendCmd::PreviewPostOtaReapply {
                snapshot_id,
                safety_mode,
                downgrade_system_uninstall,
                reply,
            } => {
                let res = self
                    .cmd_preview_post_ota_reapply(
                        &snapshot_id,
                        &safety_mode,
                        downgrade_system_uninstall,
                    )
                    .await;
                let _ = reply.send(res);
            }
            BackendCmd::ListPreOtaSnapshots { reply } => {
                let res = self.cmd_list_pre_ota_snapshots();
                let _ = reply.send(res);
            }
            BackendCmd::RunMultiProfileAudit { reply } => {
                let res = self.cmd_run_multi_profile_audit().await;
                let _ = reply.send(res);
            }
            BackendCmd::InspectTvLauncherWizard { reply } => {
                let res = self.cmd_inspect_tv_launcher_wizard().await;
                let _ = reply.send(res);
            }
        }
    }
}
