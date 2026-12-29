//! Non-blocking Tokio actor backend bridging `appdock-gui` with `appdock-core`,
//! `appdock-safety`, `appdock-classify`, and `appdock-store`.
//!
//! Security & architecture guarantees:
//! - GUI NEVER calls ADB mutation commands directly.
//! - Sealed `ValidatedExecutionPlan` instances live ONLY inside this backend (keyed by `plan_id`);
//!   the GUI receives only the inspectable `DryRunReport`.
//! - Changing device or Android user immediately cancels the previous view's `CancellationToken`
//!   and bumps `view_generation` so stale background responses are discarded.
//! - Bounded concurrency (`Semaphore`) protects ADB transport from flooding.

use crate::icons::{
    AUTO_ICON_MAX_APK_USB_BYTES, AUTO_ICON_MAX_APK_WIFI_BYTES, ICON_CACHE_MAX_BYTES,
    ICON_CACHE_MAX_ENTRIES, MANUAL_ICON_MAX_APK_BYTES, compute_icon_cache_key,
    extract_icon_from_apk_file, load_cached_icon_png,
};
use appdock_adb::{AdbClient, AdbConnectionKind, AdbDeviceState, AdbServerInfo, AdbTransport};
use appdock_android::{
    AndroidUser, DeviceFingerprint, LogicalDevice, PackageDetails, PackageId, PackageStateCounts,
    ScannedPackage, deduplicate_devices, discover_users, inspect_package_details,
    probe_device_fingerprint, scan_packages_for_user,
};
use appdock_classify::{
    CatalogKind, CatalogManager, ClassificationEngine, ClassificationResult, CoverageSummary,
    InstalledCatalogInfo,
};
use appdock_core::{
    ApkExportFormat, ApkExportReport, ApkExporter, ApkInstallOptions, ApkInstallOutcome,
    ApkInstallReport, ApkInstaller, BatchExecutionReport, BatchExecutor, BatchProgressUpdate,
    DeviceLockRegistry, DryRunPlanner, DryRunReport, ExecutionOptions, ProfileEngine,
    ProfileEvaluation, ReconciliationReport, RecoveryEngine, SinglePackageLiveState, SnapshotDiff,
    SnapshotEngine, UndoPlanProposal, WrittenRecoveryScripts, force_stop_package, launch_package,
    verify_single_package_state,
};
use appdock_safety::{
    DynamicProtectionSnapshot, OperationTarget, PackageAction, PlanItemRequest, PlanRequest,
    SafetyMode, UserAcknowledgments, ValidatedExecutionPlan, probe_dynamic_protections,
};
use appdock_store::{
    AppDockStore, IconCacheEntry, JournalItemRecord, JournalOperationRecord, PackageStateSnapshot,
};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;
use tokio::sync::{Semaphore, mpsc};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

/// View-ready row combining a scanned package with its explainable classification verdict
/// and a precomputed lowercase search haystack (eliminates per-keystroke allocations).
#[derive(Debug, Clone)]
pub struct PackageRowView {
    pub package: ScannedPackage,
    pub classification: ClassificationResult,
    pub search_haystack: String,
}

impl PackageRowView {
    pub fn new(package: ScannedPackage, classification: ClassificationResult) -> Self {
        let search_haystack = format!(
            "{} {} {}",
            package.package_id.as_str(),
            classification.summary_en,
            classification.summary_vi
        )
        .to_ascii_lowercase();
        Self {
            package,
            classification,
            search_haystack,
        }
    }
}

/// Lightweight foreground task indicator for non-batch operations (export, snapshot, Wi-Fi).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTaskKind {
    SavingState,
    ExportingApk,
    ConnectingWifi,
    PairingWifi,
    SyncingDevice,
}

/// Summary of an operation and its journal items for History view.
#[derive(Debug, Clone)]
pub struct OperationHistoryEntry {
    pub operation: JournalOperationRecord,
    pub items: Vec<JournalItemRecord>,
}

/// Commands sent from UI thread (non-blocking `try_send`) to the Tokio backend actor.
#[derive(Debug)]
pub enum UiCommand {
    RefreshDevices,
    SelectDevice {
        physical_serial: String,
    },
    SelectUser {
        user_id: u32,
    },
    RefreshPackages {
        include_sizes: bool,
    },
    InspectPackage {
        package_id: PackageId,
    },
    LoadPackageIcon {
        package_id: PackageId,
        base_apk_path: String,
        force: bool,
    },
    ClearIconCache,
    BuildDryRun {
        mode: SafetyMode,
        downgrade_system_uninstall: bool,
        items: Vec<PlanItemRequest>,
    },
    ExecutePlan {
        plan_id: String,
        ack: UserAcknowledgments,
        capture_snapshot_first: bool,
    },
    CancelActiveBatch,
    CaptureSnapshot {
        label: String,
    },
    DiffSnapshot {
        snapshot_id: String,
    },
    ExportRecoveryScripts {
        dest_dir: PathBuf,
    },
    ReconcileJournal,
    BuildUndoForOperation {
        op_id: String,
    },
    RefreshHistory,
    InstallApks {
        paths: Vec<PathBuf>,
        options: ApkInstallOptions,
    },
    ExportPackageApk {
        package_id: PackageId,
        dest_dir: PathBuf,
        format: ApkExportFormat,
    },
    LaunchPackage {
        package_id: PackageId,
    },
    ForceStopPackage {
        package_id: PackageId,
    },
    ExportDebloatProfile {
        name: String,
        description: String,
        dest_path: PathBuf,
        selected_only: Option<BTreeSet<PackageId>>,
        default_action: PackageAction,
    },
    LoadDebloatProfile {
        path: PathBuf,
    },
    LoadExternalUadFeed {
        path: PathBuf,
        license_acknowledged: bool,
    },
    DownloadExternalUadFeed {
        url: String,
        consent_acknowledged: bool,
    },
    SetExternalCatalogEnabled {
        enabled: bool,
    },
    RollbackExternalCatalog,
    ClearExternalUadFeed,
    ConnectWifi {
        endpoint: String,
    },
    PairWireless {
        endpoint: String,
        code: String,
    },
}

/// Events pushed from Tokio backend back to the UI thread.
#[derive(Debug)]
pub enum UiEvent {
    ServerReady(AdbServerInfo),
    DevicesUpdated {
        devices: Vec<LogicalDevice>,
        unauthorized_serials: Vec<String>,
    },
    DeviceDisconnected,
    DeviceSelected {
        view_gen: u64,
        session_gen: u64,
        device: DeviceFingerprint,
        users: Vec<AndroidUser>,
        preferred_user_id: Option<u32>,
        unresolved_journal_count: usize,
    },
    PackagesLoaded {
        view_gen: u64,
        user_id: u32,
        rows: Vec<PackageRowView>,
        counts: PackageStateCounts,
        dynamic: DynamicProtectionSnapshot,
        elapsed_ms: u64,
        round_trips: u32,
    },
    PackageDetailsLoaded {
        view_gen: u64,
        details: PackageDetails,
    },
    PackageIconLoaded {
        view_gen: u64,
        package_id: PackageId,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
    PackageIconTooLarge {
        view_gen: u64,
        package_id: PackageId,
        size_bytes: u64,
    },
    PackageIconUnavailable {
        view_gen: u64,
        package_id: PackageId,
    },
    IconCacheCleared,
    PackageDeltaUpdated {
        view_gen: u64,
        package_id: PackageId,
        live_state: SinglePackageLiveState,
    },
    DryRunReady {
        view_gen: u64,
        report: DryRunReport,
    },
    BatchPreparing {
        total_steps: usize,
        capturing_snapshot: bool,
    },
    BatchStarted {
        plan_id: String,
        total_steps: usize,
    },
    BatchStepProgress(BatchProgressUpdate),
    BatchFinished {
        report: BatchExecutionReport,
    },
    TaskBusyChanged {
        kind: ActiveTaskKind,
        subject: Option<String>,
        busy: bool,
    },
    SnapshotCaptured(PackageStateSnapshot),
    SnapshotDiffReady {
        view_gen: u64,
        diff: SnapshotDiff,
    },
    RecoveryScriptsWritten(WrittenRecoveryScripts),
    ApkInstallStarted {
        source_label: String,
        split_count: usize,
    },
    ApkInstallFinished(ApkInstallReport),
    ApkExportFinished(ApkExportReport),
    ProfileEvaluated {
        view_gen: u64,
        evaluation: ProfileEvaluation,
    },
    JournalReconciled(ReconciliationReport),
    UndoProposalReady(UndoPlanProposal),
    HistoryLoaded {
        operations: Vec<OperationHistoryEntry>,
        snapshots: Vec<PackageStateSnapshot>,
    },
    CatalogStatusChanged {
        baseline_rules: usize,
        baseline_version: String,
        external_rules: usize,
        external_label: Option<String>,
        installed_catalogs: Vec<InstalledCatalogInfo>,
    },
    CatalogUpdateBusy(bool),
    PackagesReclassified {
        view_gen: u64,
        rows: Vec<PackageRowView>,
        coverage: CoverageSummary,
    },
    StatusNotice(String),
    ErrorNotice(String),
}

/// Testable handle owned by the GUI (or automated tests) communicating over async channels.
#[derive(Debug)]
pub struct GuiController {
    cmd_tx: mpsc::UnboundedSender<UiCommand>,
    evt_rx: mpsc::UnboundedReceiver<UiEvent>,
    active_view_gen: Arc<AtomicU64>,
    active_batch_cancel: Arc<StdMutex<Option<CancellationToken>>>,
    _runtime: Option<tokio::runtime::Runtime>,
}

impl GuiController {
    /// Spawns a production background Tokio runtime talking to the local ADB smart socket.
    pub fn spawn_default(repaint_cb: Arc<dyn Fn() + Send + Sync>) -> Result<Self, String> {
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

        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let (evt_tx, evt_rx) = mpsc::unbounded_channel();
        let active_view_gen = Arc::new(AtomicU64::new(0));
        let active_batch_cancel = Arc::new(StdMutex::new(None));

        let actor = BackendActor::new(
            adb.clone(),
            Some(adb),
            store,
            Some(db_path),
            Some(appdock_store::icons_cache_dir()),
            Some(catalog_mgr),
            classify,
            evt_tx,
            repaint_cb,
            Arc::clone(&active_view_gen),
            Arc::clone(&active_batch_cancel),
        );
        rt.spawn(actor.run(cmd_rx));

        Ok(Self {
            cmd_tx,
            evt_rx,
            active_view_gen,
            active_batch_cancel,
            _runtime: Some(rt),
        })
    }

    /// Spawns the backend actor on an existing Tokio runtime with an injected `AdbTransport`
    /// and `AppDockStore` (used for automated GUI-backend integration tests).
    pub fn spawn_on_current_runtime(
        transport: Arc<dyn AdbTransport>,
        store: AppDockStore,
        classify: ClassificationEngine,
    ) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let (evt_tx, evt_rx) = mpsc::unbounded_channel();
        let active_view_gen = Arc::new(AtomicU64::new(0));
        let active_batch_cancel = Arc::new(StdMutex::new(None));

        let actor = BackendActor::new(
            transport,
            None,
            store,
            None,
            None,
            None,
            classify,
            evt_tx,
            Arc::new(|| {}),
            Arc::clone(&active_view_gen),
            Arc::clone(&active_batch_cancel),
        );
        tokio::spawn(actor.run(cmd_rx));

        Self {
            cmd_tx,
            evt_rx,
            active_view_gen,
            active_batch_cancel,
            _runtime: None,
        }
    }

    pub fn send(&self, cmd: UiCommand) {
        if matches!(cmd, UiCommand::CancelActiveBatch) {
            self.cancel_active_batch();
            return;
        }
        let _ = self.cmd_tx.send(cmd);
    }

    /// Immediately signals cooperative cancellation to any in-flight batch/install operation
    /// without waiting behind `cmd_rx` in the backend actor loop.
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

    pub fn drain_events(&mut self) -> Vec<UiEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.evt_rx.try_recv() {
            out.push(ev);
        }
        out
    }

    pub async fn recv_event(&mut self) -> Option<UiEvent> {
        self.evt_rx.recv().await
    }

    pub fn current_view_gen(&self) -> u64 {
        self.active_view_gen.load(Ordering::SeqCst)
    }
}

struct BackendActor {
    transport: Arc<dyn AdbTransport>,
    raw_adb: Option<Arc<AdbClient>>,
    store: AppDockStore,
    db_path: Option<PathBuf>,
    icons_dir: Option<PathBuf>,
    locks: DeviceLockRegistry,
    catalog_mgr: Option<CatalogManager>,
    classify: ClassificationEngine,
    external_label: Option<String>,
    evt_tx: mpsc::UnboundedSender<UiEvent>,
    repaint_cb: Arc<dyn Fn() + Send + Sync>,
    active_view_gen: Arc<AtomicU64>,
    session_gen: Arc<AtomicU64>,
    inspect_sem: Arc<Semaphore>,
    icon_sem: Arc<Semaphore>,

    devices: Vec<LogicalDevice>,
    selected_device: Option<DeviceFingerprint>,
    selected_user_id: Option<u32>,
    last_dynamic: Option<DynamicProtectionSnapshot>,
    last_packages: Vec<ScannedPackage>,
    /// Sealed execution plans live strictly inside the backend (GUI cannot forge/mutate them).
    pending_plans: HashMap<String, ValidatedExecutionPlan>,
    view_cancel: CancellationToken,
    active_batch_cancel: Arc<StdMutex<Option<CancellationToken>>>,
}

impl BackendActor {
    #[allow(clippy::too_many_arguments)]
    fn new(
        transport: Arc<dyn AdbTransport>,
        raw_adb: Option<Arc<AdbClient>>,
        store: AppDockStore,
        db_path: Option<PathBuf>,
        icons_dir: Option<PathBuf>,
        catalog_mgr: Option<CatalogManager>,
        classify: ClassificationEngine,
        evt_tx: mpsc::UnboundedSender<UiEvent>,
        repaint_cb: Arc<dyn Fn() + Send + Sync>,
        active_view_gen: Arc<AtomicU64>,
        active_batch_cancel: Arc<StdMutex<Option<CancellationToken>>>,
    ) -> Self {
        let external_label = catalog_mgr.as_ref().and_then(|m| {
            m.installed_catalogs()
                .into_iter()
                .find(|c| c.kind == CatalogKind::ExternalCommunityUadNg && c.enabled)
                .map(|c| format!("{} v{}", c.display_name, c.version))
        });
        Self {
            transport,
            raw_adb,
            store,
            db_path,
            icons_dir,
            locks: DeviceLockRegistry::default(),
            catalog_mgr,
            classify,
            external_label,
            evt_tx,
            repaint_cb,
            active_view_gen,
            session_gen: Arc::new(AtomicU64::new(1)),
            inspect_sem: Arc::new(Semaphore::new(2)),
            icon_sem: Arc::new(Semaphore::new(2)),
            devices: Vec::new(),
            selected_device: None,
            selected_user_id: None,
            last_dynamic: None,
            last_packages: Vec::new(),
            pending_plans: HashMap::new(),
            view_cancel: CancellationToken::new(),
            active_batch_cancel,
        }
    }

    fn set_active_batch_cancel(&self, token: Option<CancellationToken>) {
        let mut guard = self
            .active_batch_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = token;
    }

    fn emit(&self, ev: UiEvent) {
        let _ = self.evt_tx.send(ev);
        (self.repaint_cb)();
    }

    fn bump_view_generation(&mut self) -> u64 {
        self.view_cancel.cancel();
        self.view_cancel = CancellationToken::new();
        self.pending_plans.clear();
        self.active_view_gen.fetch_add(1, Ordering::SeqCst) + 1
    }

    async fn run(mut self, mut cmd_rx: mpsc::UnboundedReceiver<UiCommand>) {
        self.emit_catalog_status();
        if let Some(note) = self
            .catalog_mgr
            .as_ref()
            .and_then(CatalogManager::last_recovery_note)
        {
            self.emit(UiEvent::StatusNotice(note.to_string()));
        }

        while let Some(cmd) = cmd_rx.recv().await {
            self.handle_command(cmd).await;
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

    async fn handle_command(&mut self, cmd: UiCommand) {
        match cmd {
            UiCommand::RefreshDevices => self.cmd_refresh_devices().await,
            UiCommand::SelectDevice { physical_serial } => {
                self.cmd_select_device(&physical_serial).await;
            }
            UiCommand::SelectUser { user_id } => self.cmd_select_user(user_id).await,
            UiCommand::RefreshPackages { include_sizes } => {
                self.cmd_refresh_packages(include_sizes).await;
            }
            UiCommand::InspectPackage { package_id } => self.cmd_inspect_package(package_id),
            UiCommand::LoadPackageIcon {
                package_id,
                base_apk_path,
                force,
            } => self.cmd_load_package_icon(package_id, base_apk_path, force),
            UiCommand::ClearIconCache => self.cmd_clear_icon_cache(),
            UiCommand::BuildDryRun {
                mode,
                downgrade_system_uninstall,
                items,
            } => {
                self.cmd_build_dry_run(mode, downgrade_system_uninstall, items)
                    .await;
            }
            UiCommand::ExecutePlan {
                plan_id,
                ack,
                capture_snapshot_first,
            } => {
                self.cmd_execute_plan(&plan_id, ack, capture_snapshot_first)
                    .await;
            }
            UiCommand::CancelActiveBatch => {
                if let Some(ref c) = *self
                    .active_batch_cancel
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                {
                    c.cancel();
                }
            }
            UiCommand::CaptureSnapshot { label } => self.cmd_capture_snapshot(label).await,
            UiCommand::DiffSnapshot { snapshot_id } => self.cmd_diff_snapshot(&snapshot_id),
            UiCommand::ExportRecoveryScripts { dest_dir } => {
                self.cmd_export_recovery_scripts(&dest_dir);
            }
            UiCommand::ReconcileJournal => self.cmd_reconcile_journal().await,
            UiCommand::BuildUndoForOperation { op_id } => self.cmd_build_undo(&op_id),
            UiCommand::RefreshHistory => self.cmd_refresh_history(),
            UiCommand::InstallApks { paths, options } => {
                self.cmd_install_apks(&paths, options).await;
            }
            UiCommand::ExportPackageApk {
                package_id,
                dest_dir,
                format,
            } => {
                self.cmd_export_apk(&package_id, &dest_dir, format).await;
            }
            UiCommand::LaunchPackage { package_id } => self.cmd_launch_package(&package_id).await,
            UiCommand::ForceStopPackage { package_id } => {
                self.cmd_force_stop_package(&package_id).await;
            }
            UiCommand::ExportDebloatProfile {
                name,
                description,
                dest_path,
                selected_only,
                default_action,
            } => {
                self.cmd_export_profile(
                    &name,
                    &description,
                    &dest_path,
                    selected_only.as_ref(),
                    default_action,
                );
            }
            UiCommand::LoadDebloatProfile { path } => self.cmd_load_profile(&path),
            UiCommand::LoadExternalUadFeed {
                path,
                license_acknowledged,
            } => self.cmd_load_external_feed(&path, license_acknowledged),
            UiCommand::DownloadExternalUadFeed {
                url,
                consent_acknowledged,
            } => {
                self.cmd_download_external_feed(&url, consent_acknowledged)
                    .await;
            }
            UiCommand::SetExternalCatalogEnabled { enabled } => {
                self.cmd_set_external_enabled(enabled);
            }
            UiCommand::RollbackExternalCatalog => self.cmd_rollback_external(),
            UiCommand::ClearExternalUadFeed => self.cmd_clear_external_feed(),
            UiCommand::ConnectWifi { endpoint } => self.cmd_connect_wifi(&endpoint).await,
            UiCommand::PairWireless { endpoint, code } => {
                self.cmd_pair_wireless(&endpoint, &code).await;
            }
        }
    }

    async fn cmd_refresh_devices(&mut self) {
        match self.transport.ensure_server_ready().await {
            Ok(info) => self.emit(UiEvent::ServerReady(info)),
            Err(e) => {
                self.emit(UiEvent::ErrorNotice(format!("ADB server error: {e}")));
                return;
            }
        }

        let entries = match self.transport.list_devices().await {
            Ok(e) => e,
            Err(e) => {
                self.emit(UiEvent::ErrorNotice(format!("Failed to list devices: {e}")));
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
                Err(e) => warn!(serial = %entry.serial, error = %e, "Device probe skipped"),
            }
        }

        let logical = deduplicate_devices(probed);
        self.devices.clone_from(&logical);
        self.emit(UiEvent::DevicesUpdated {
            devices: logical.clone(),
            unauthorized_serials: unauthorized,
        });

        // Reconcile active selection: refresh packages if still connected, or switch/clear if unplugged.
        if let Some(ref cur) = self.selected_device.clone() {
            if let Some(updated) = logical
                .iter()
                .find(|d| d.primary.physical_serial == cur.physical_serial)
            {
                self.selected_device = Some(updated.primary.clone());
                if let Some(uid) = self.selected_user_id {
                    let view_gen = self.bump_view_generation();
                    self.load_packages_for_current_view(view_gen, uid, false)
                        .await;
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
                    self.emit(UiEvent::DeviceDisconnected);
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
            self.emit(UiEvent::ErrorNotice(format!(
                "Device '{physical_serial}' is no longer connected."
            )));
            return;
        };

        let view_gen = self.bump_view_generation();
        let sess_gen = self.session_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.selected_device = Some(dev.clone());
        self.selected_user_id = None;
        self.last_dynamic = None;

        let users_res = discover_users(
            self.transport.as_ref(),
            &dev.transport_serial,
            dev.sdk_int,
            self.view_cancel.clone(),
        )
        .await;

        let users_report = match users_res {
            Ok(r) => r,
            Err(e) => {
                self.emit(UiEvent::ErrorNotice(format!(
                    "Failed to discover Android users: {e}"
                )));
                return;
            }
        };

        let preferred_uid = users_report.preferred_user().map(|u| u.id);
        let unresolved_count = self
            .store
            .find_items_requiring_reconciliation(&dev.physical_serial)
            .ok()
            .map_or(0, |v| v.len());

        self.emit(UiEvent::DeviceSelected {
            view_gen,
            session_gen: sess_gen,
            device: dev,
            users: users_report.users,
            preferred_user_id: preferred_uid,
            unresolved_journal_count: unresolved_count,
        });

        self.cmd_refresh_history();

        if let Some(uid) = preferred_uid {
            self.selected_user_id = Some(uid);
            self.load_packages_for_current_view(view_gen, uid, false)
                .await;
        }
    }

    async fn cmd_select_user(&mut self, user_id: u32) {
        if self.selected_device.is_none() {
            return;
        }
        let view_gen = self.bump_view_generation();
        self.selected_user_id = Some(user_id);
        self.last_dynamic = None;
        self.load_packages_for_current_view(view_gen, user_id, false)
            .await;
    }

    async fn cmd_refresh_packages(&mut self, include_sizes: bool) {
        let Some(uid) = self.selected_user_id else {
            return;
        };
        let view_gen = self.bump_view_generation();
        self.load_packages_for_current_view(view_gen, uid, include_sizes)
            .await;
    }

    async fn load_packages_for_current_view(
        &mut self,
        view_gen: u64,
        user_id: u32,
        include_sizes: bool,
    ) {
        let Some(dev) = self.selected_device.clone() else {
            return;
        };
        let cancel = self.view_cancel.clone();

        let scan = match scan_packages_for_user(
            self.transport.as_ref(),
            &dev.transport_serial,
            user_id,
            dev.sdk_int,
            include_sizes,
            cancel.clone(),
        )
        .await
        {
            Ok(s) => s,
            Err(e) => {
                if !cancel.is_cancelled() {
                    self.emit(UiEvent::ErrorNotice(format!("Package scan failed: {e}")));
                }
                return;
            }
        };

        let dynamic = match probe_dynamic_protections(
            self.transport.as_ref(),
            &dev.transport_serial,
            user_id,
            dev.sdk_int,
            cancel.clone(),
        )
        .await
        {
            Ok(d) => d,
            Err(e) => {
                if !cancel.is_cancelled() {
                    self.emit(UiEvent::ErrorNotice(format!(
                        "Dynamic safety probe failed (fail-closed active): {e}"
                    )));
                }
                DynamicProtectionSnapshot {
                    user_id,
                    ..DynamicProtectionSnapshot::default()
                }
            }
        };

        if cancel.is_cancelled() || self.active_view_gen.load(Ordering::SeqCst) != view_gen {
            return;
        }

        self.last_packages.clone_from(&scan.packages);
        let rows: Vec<PackageRowView> = scan
            .packages
            .into_iter()
            .map(|package| {
                let classification =
                    self.classify
                        .classify(&package.package_id, &dev, Some(&dynamic));
                PackageRowView::new(package, classification)
            })
            .collect();

        self.last_dynamic = Some(dynamic.clone());
        self.emit(UiEvent::PackagesLoaded {
            view_gen,
            user_id,
            rows,
            counts: scan.counts,
            dynamic,
            elapsed_ms: scan.elapsed_ms,
            round_trips: scan.round_trips + 1,
        });
    }

    fn cmd_inspect_package(&self, package_id: PackageId) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        let view_gen = self.active_view_gen.load(Ordering::SeqCst);
        let cancel = self.view_cancel.clone();
        let transport = Arc::clone(&self.transport);
        let sem = Arc::clone(&self.inspect_sem);
        let evt_tx = self.evt_tx.clone();
        let repaint = Arc::clone(&self.repaint_cb);
        let active_gen = Arc::clone(&self.active_view_gen);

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
                Ok(details) => {
                    if !cancel.is_cancelled() && active_gen.load(Ordering::SeqCst) == view_gen {
                        let _ = evt_tx.send(UiEvent::PackageDetailsLoaded { view_gen, details });
                        repaint();
                    }
                }
                Err(e) => {
                    if !cancel.is_cancelled() {
                        let _ = evt_tx.send(UiEvent::ErrorNotice(format!(
                            "Failed to inspect {package_id}: {e}"
                        )));
                        repaint();
                    }
                }
            }
        });
    }

    fn cmd_load_package_icon(&self, package_id: PackageId, base_apk_path: String, force: bool) {
        let Some(dev) = self.selected_device.clone() else {
            return;
        };
        if base_apk_path.is_empty() || !base_apk_path.starts_with('/') {
            self.emit(UiEvent::PackageIconUnavailable {
                view_gen: self.active_view_gen.load(Ordering::SeqCst),
                package_id,
            });
            return;
        }

        let view_gen = self.active_view_gen.load(Ordering::SeqCst);
        let cancel = self.view_cancel.clone();
        let transport = Arc::clone(&self.transport);
        let sem = Arc::clone(&self.icon_sem);
        let evt_tx = self.evt_tx.clone();
        let repaint = Arc::clone(&self.repaint_cb);
        let active_gen = Arc::clone(&self.active_view_gen);
        let icons_dir = self.icons_dir.clone();
        let db_path = self.db_path.clone();

        let auto_cap = match dev.connection {
            AdbConnectionKind::Usb => AUTO_ICON_MAX_APK_USB_BYTES,
            AdbConnectionKind::WifiTcpIp | AdbConnectionKind::WifiTls => {
                AUTO_ICON_MAX_APK_WIFI_BYTES
            }
        };

        tokio::spawn(async move {
            let Ok(_permit) = sem.acquire_owned().await else {
                return;
            };
            if cancel.is_cancelled() || active_gen.load(Ordering::SeqCst) != view_gen {
                return;
            }

            // 1. Cheap ~1ms remote stat to compute invalidation-safe cache key & check size cap.
            let stat = match transport
                .sync_stat(&dev.transport_serial, &base_apk_path)
                .await
            {
                Ok(Some(st)) if st.size > 0 => st,
                _ => {
                    if !cancel.is_cancelled() && active_gen.load(Ordering::SeqCst) == view_gen {
                        let _ = evt_tx.send(UiEvent::PackageIconUnavailable {
                            view_gen,
                            package_id,
                        });
                        repaint();
                    }
                    return;
                }
            };

            let cache_key = compute_icon_cache_key(
                &dev.physical_serial,
                package_id.as_str(),
                stat.size,
                stat.mtime,
            );
            let rel_png = format!("{cache_key}.png");
            let rel_none = format!("{cache_key}.none");

            // 2. Check local disk cache BEFORE pulling anything over ADB!
            if let Some(ref dir) = icons_dir {
                let png_path = dir.join(&rel_png);
                let none_path = dir.join(&rel_none);
                if png_path.exists() {
                    let png_path_bg = png_path.clone();
                    let db_bg = db_path.clone();
                    let key_bg = cache_key.clone();
                    if let Ok(Some(decoded)) = tokio::task::spawn_blocking(move || {
                        let dec = load_cached_icon_png(&png_path_bg);
                        if dec.is_some()
                            && let Some(p) = db_bg
                            && let Ok(mut s) = AppDockStore::open(&p)
                        {
                            let _ = s.touch_icon_cache_entry(&key_bg);
                        }
                        dec
                    })
                    .await
                    {
                        if !cancel.is_cancelled() && active_gen.load(Ordering::SeqCst) == view_gen {
                            let _ = evt_tx.send(UiEvent::PackageIconLoaded {
                                view_gen,
                                package_id,
                                width: decoded.width,
                                height: decoded.height,
                                rgba: decoded.rgba,
                            });
                            repaint();
                        }
                        return;
                    }
                } else if none_path.exists() {
                    if !cancel.is_cancelled() && active_gen.load(Ordering::SeqCst) == view_gen {
                        let _ = evt_tx.send(UiEvent::PackageIconUnavailable {
                            view_gen,
                            package_id,
                        });
                        repaint();
                    }
                    return;
                }
            }

            // 3. Enforce Wi-Fi / USB automatic size cap (or hard safety cap when forced).
            let limit = if force {
                MANUAL_ICON_MAX_APK_BYTES
            } else {
                auto_cap
            };
            if stat.size > limit {
                if !cancel.is_cancelled() && active_gen.load(Ordering::SeqCst) == view_gen {
                    let _ = evt_tx.send(UiEvent::PackageIconTooLarge {
                        view_gen,
                        package_id,
                        size_bytes: stat.size,
                    });
                    repaint();
                }
                return;
            }

            // 4. Stream APK into an auto-cleaned temporary file and extract 64x64 raster icon.
            let Ok(tmp_file) = tempfile::NamedTempFile::new() else {
                return;
            };
            let tmp_path = tmp_file.path().to_path_buf();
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
                if !cancel.is_cancelled() && active_gen.load(Ordering::SeqCst) == view_gen {
                    let _ = evt_tx.send(UiEvent::PackageIconUnavailable {
                        view_gen,
                        package_id,
                    });
                    repaint();
                }
                return;
            }

            let icons_dir_bg = icons_dir.clone();
            let db_bg = db_path.clone();
            let extracted = tokio::task::spawn_blocking(move || {
                let res = extract_icon_from_apk_file(&tmp_path);
                drop(tmp_file); // Delete pulled APK immediately after icon extraction!

                if let Some(ref dir) = icons_dir_bg {
                    let _ = std::fs::create_dir_all(dir);
                    if let Some(ref dec) = res {
                        let dest = dir.join(&rel_png);
                        if std::fs::write(&dest, &dec.png_bytes).is_ok()
                            && let Some(ref db_p) = db_bg
                            && let Ok(mut s) = AppDockStore::open(db_p)
                        {
                            let _ = s.upsert_icon_cache_entry(&IconCacheEntry {
                                cache_key,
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
                    } else {
                        let _ = std::fs::write(dir.join(&rel_none), b"");
                    }
                }
                res
            })
            .await
            .ok()
            .flatten();

            if cancel.is_cancelled() || active_gen.load(Ordering::SeqCst) != view_gen {
                return;
            }
            match extracted {
                Some(dec) => {
                    let _ = evt_tx.send(UiEvent::PackageIconLoaded {
                        view_gen,
                        package_id,
                        width: dec.width,
                        height: dec.height,
                        rgba: dec.rgba,
                    });
                }
                None => {
                    let _ = evt_tx.send(UiEvent::PackageIconUnavailable {
                        view_gen,
                        package_id,
                    });
                }
            }
            repaint();
        });
    }

    fn cmd_clear_icon_cache(&mut self) {
        let mut removed_files = 0usize;
        if let Some(ref dir) = self.icons_dir
            && let Ok(entries) = std::fs::read_dir(dir)
        {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() && std::fs::remove_file(p).is_ok() {
                    removed_files += 1;
                }
            }
        }
        let _ = self.store.evict_icons_lru(0, 0);
        self.emit(UiEvent::IconCacheCleared);
        self.emit(UiEvent::StatusNotice(format!(
            "Cleared {removed_files} cached icon file(s)."
        )));
    }

    async fn cmd_build_dry_run(
        &mut self,
        mode: SafetyMode,
        downgrade_system_uninstall: bool,
        mut items: Vec<PlanItemRequest>,
    ) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            self.emit(UiEvent::ErrorNotice(
                "Select an Android device and user first.".into(),
            ));
            return;
        };

        // Enrich `known_needed_by` from ClassificationEngine (informational warnings only).
        for item in &mut items {
            if item.known_needed_by.is_empty() {
                let c = self
                    .classify
                    .classify(&item.package_id, &dev, self.last_dynamic.as_ref());
                item.known_needed_by = c.needed_by;
            }
        }

        let target = OperationTarget {
            physical_serial: dev.physical_serial.clone(),
            transport_serial: dev.transport_serial.clone(),
            session_generation: self.session_gen.load(Ordering::SeqCst),
            user_id: uid,
        };
        let req = PlanRequest {
            target,
            mode,
            downgrade_system_uninstall_to_disable: downgrade_system_uninstall,
            max_plan_age_secs: Some(300),
            items,
        };

        let view_gen = self.active_view_gen.load(Ordering::SeqCst);
        match DryRunPlanner::build_plan(
            self.transport.as_ref(),
            &dev,
            &req,
            self.view_cancel.clone(),
        )
        .await
        {
            Ok(out) => {
                self.pending_plans
                    .insert(out.plan.plan_id().to_string(), out.plan);
                self.emit(UiEvent::DryRunReady {
                    view_gen,
                    report: out.report,
                });
            }
            Err(e) => {
                self.emit(UiEvent::ErrorNotice(format!("Dry Run failed: {e}")));
            }
        }
    }

    async fn cmd_execute_plan(
        &mut self,
        plan_id: &str,
        ack: UserAcknowledgments,
        capture_snapshot_first: bool,
    ) {
        let Some(plan) = self.pending_plans.remove(plan_id) else {
            self.emit(UiEvent::ErrorNotice(
                "Execution rejected: Dry Run plan is missing or expired. Run Dry Run again.".into(),
            ));
            return;
        };

        let Some(dev) = self.selected_device.clone() else {
            self.emit(UiEvent::ErrorNotice("No active device selected.".into()));
            return;
        };

        let total_steps = plan.steps().len();
        self.emit(UiEvent::BatchPreparing {
            total_steps,
            capturing_snapshot: capture_snapshot_first,
        });

        let snapshot_id = if capture_snapshot_first {
            let snap_res = SnapshotEngine::capture_snapshot(
                self.transport.as_ref(),
                &mut self.store,
                &dev,
                plan.target().user_id,
                format!("Auto pre-operation ({})", plan.plan_id()),
                CancellationToken::new(),
            )
            .await;
            match snap_res {
                Ok(snap) => {
                    let id = snap.snapshot_id.clone();
                    Some(id)
                }
                Err(e) => {
                    self.emit(UiEvent::ErrorNotice(format!(
                        "Pre-operation snapshot failed; aborting mutation for safety: {e}"
                    )));
                    return;
                }
            }
        } else {
            None
        };

        let batch_cancel = CancellationToken::new();
        self.set_active_batch_cancel(Some(batch_cancel.clone()));
        self.emit(UiEvent::BatchStarted {
            plan_id: plan.plan_id().to_string(),
            total_steps,
        });

        let sess_gen = Arc::clone(&self.session_gen);
        let prog_tx = self.evt_tx.clone();
        let prog_repaint = Arc::clone(&self.repaint_cb);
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
                let _ = prog_tx.send(UiEvent::BatchStepProgress(upd));
                (prog_repaint)();
            },
        )
        .await;
        self.set_active_batch_cancel(None);

        let pre_view_gen = self.active_view_gen.load(Ordering::SeqCst);
        match exec_res {
            Ok(report) => {
                let view_gen = self.active_view_gen.load(Ordering::SeqCst);
                let target_still_active = view_gen == pre_view_gen
                    && self
                        .selected_device
                        .as_ref()
                        .is_some_and(|d| d.physical_serial == plan.target().physical_serial)
                    && self.selected_user_id == Some(plan.target().user_id);

                // Targeted single-package delta refresh (never rescans all 400+ packages!).
                // Only update authoritative `self.last_packages` from verified live device state,
                // BEFORE emitting `PackageDeltaUpdated` so all backend consumers stay consistent.
                if target_still_active {
                    for rec in &report.records {
                        if matches!(rec.outcome, appdock_core::StepExecutionOutcome::Skipped) {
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
                            self.emit(UiEvent::PackageDeltaUpdated {
                                view_gen,
                                package_id: rec.package_id.clone(),
                                live_state,
                            });
                        }
                    }
                }
                self.emit(UiEvent::BatchFinished { report });
                self.cmd_refresh_history();
            }
            Err(e) => {
                self.emit(UiEvent::ErrorNotice(format!(
                    "Execution blocked/failed: {e}"
                )));
            }
        }
    }

    /// Updates authoritative `self.last_packages` strictly from a live-verified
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
        self.emit(UiEvent::TaskBusyChanged {
            kind: ActiveTaskKind::SavingState,
            subject: None,
            busy: true,
        });
        let res = SnapshotEngine::capture_snapshot(
            self.transport.as_ref(),
            &mut self.store,
            &dev,
            uid,
            label,
            self.view_cancel.clone(),
        )
        .await;
        self.emit(UiEvent::TaskBusyChanged {
            kind: ActiveTaskKind::SavingState,
            subject: None,
            busy: false,
        });
        match res {
            Ok(snap) => {
                self.emit(UiEvent::SnapshotCaptured(snap));
                self.cmd_refresh_history();
            }
            Err(e) => self.emit(UiEvent::ErrorNotice(format!("Snapshot failed: {e}"))),
        }
    }

    async fn cmd_reconcile_journal(&mut self) {
        let Some(dev) = self.selected_device.clone() else {
            return;
        };
        self.emit(UiEvent::TaskBusyChanged {
            kind: ActiveTaskKind::SyncingDevice,
            subject: None,
            busy: true,
        });
        let res = RecoveryEngine::reconcile_device_journal(
            self.transport.as_ref(),
            &mut self.store,
            &dev,
            self.view_cancel.clone(),
        )
        .await;
        self.emit(UiEvent::TaskBusyChanged {
            kind: ActiveTaskKind::SyncingDevice,
            subject: None,
            busy: false,
        });
        match res {
            Ok(rep) => {
                self.emit(UiEvent::JournalReconciled(rep));
                self.cmd_refresh_history();
            }
            Err(e) => self.emit(UiEvent::ErrorNotice(format!("Reconciliation failed: {e}"))),
        }
    }

    fn cmd_build_undo(&self, op_id: &str) {
        match RecoveryEngine::build_undo_proposal(&self.store, op_id) {
            Ok(prop) => self.emit(UiEvent::UndoProposalReady(prop)),
            Err(e) => self.emit(UiEvent::ErrorNotice(format!("Undo proposal failed: {e}"))),
        }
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
                snapshots.push(s);
            }
        }

        let mut operations = Vec::new();
        if let Ok(ops) = self.store.list_recent_operations(&dev.physical_serial, 30) {
            for op in ops {
                let items = self
                    .store
                    .list_operation_items(&op.op_id)
                    .unwrap_or_default();
                operations.push(OperationHistoryEntry {
                    operation: op,
                    items,
                });
            }
        }

        self.emit(UiEvent::HistoryLoaded {
            operations,
            snapshots,
        });
    }

    fn emit_catalog_status(&self) {
        let installed = self
            .catalog_mgr
            .as_ref()
            .map(CatalogManager::installed_catalogs)
            .unwrap_or_default();
        self.emit(UiEvent::CatalogStatusChanged {
            baseline_rules: self.classify.baseline_len(),
            baseline_version: self.classify.baseline_version().to_string(),
            external_rules: self.classify.external_feed_len(),
            external_label: self.external_label.clone(),
            installed_catalogs: installed,
        });
    }

    /// Re-classifies currently loaded packages strictly in memory (zero ADB round-trips, zero mutations).
    fn reclassify_current_packages_in_memory(&self) {
        let Some(dev) = self.selected_device.as_ref() else {
            return;
        };
        if self.last_packages.is_empty() {
            return;
        }
        let view_gen = self.active_view_gen.load(Ordering::SeqCst);
        let rows: Vec<PackageRowView> = self
            .last_packages
            .iter()
            .cloned()
            .map(|package| {
                let classification =
                    self.classify
                        .classify(&package.package_id, dev, self.last_dynamic.as_ref());
                PackageRowView::new(package, classification)
            })
            .collect();
        let cls_only: Vec<_> = rows.iter().map(|r| r.classification.clone()).collect();
        let coverage = ClassificationEngine::summarize_coverage(&cls_only, dev.rom_family);
        self.emit(UiEvent::PackagesReclassified {
            view_gen,
            rows,
            coverage,
        });
    }

    fn sync_engine_from_manager(&mut self) {
        if let Some(ref mgr) = self.catalog_mgr {
            self.classify = mgr.build_engine();
            self.external_label = mgr
                .installed_catalogs()
                .into_iter()
                .find(|c| c.kind == CatalogKind::ExternalCommunityUadNg && c.enabled)
                .map(|c| format!("{} v{}", c.display_name, c.version));
        }
    }

    fn cmd_load_external_feed(&mut self, path: &Path, license_acknowledged: bool) {
        let res = if let Some(ref mut mgr) = self.catalog_mgr {
            mgr.import_external_uad_file(path, license_acknowledged)
        } else {
            // In-memory test fallback without disk catalog manager
            match appdock_classify::ExternalUadFeed::from_file(path, license_acknowledged) {
                Ok(feed) => {
                    let count = feed.len();
                    let label = feed.source_label.clone();
                    self.classify.set_external_feed(Some(feed));
                    self.classify.set_external_enabled(true);
                    self.external_label = Some(label.clone());
                    self.emit_catalog_status();
                    self.reclassify_current_packages_in_memory();
                    self.emit(UiEvent::StatusNotice(format!(
                        "Loaded external feed '{label}' ({count} valid entries, GPL-3.0). Zero device mutations performed."
                    )));
                    return;
                }
                Err(e) => Err(e),
            }
        };

        match res {
            Ok(info) => {
                self.sync_engine_from_manager();
                self.emit_catalog_status();
                self.reclassify_current_packages_in_memory();
                self.emit(UiEvent::StatusNotice(format!(
                    "Imported external catalog '{}' ({} entries, {}, SHA-256 {}…). Re-classified in memory (0 ADB mutations).",
                    info.version,
                    info.entry_count,
                    info.license,
                    &info.sha256[..12.min(info.sha256.len())]
                )));
            }
            Err(e) => self.emit(UiEvent::ErrorNotice(format!(
                "Failed to load external catalog: {e}"
            ))),
        }
    }

    async fn cmd_download_external_feed(&mut self, url: &str, consent_acknowledged: bool) {
        let Some(ref mgr) = self.catalog_mgr else {
            self.emit(UiEvent::ErrorNotice(
                "Catalog manager unavailable in ephemeral test mode.".into(),
            ));
            return;
        };
        let root_dir = mgr.root_dir().to_path_buf();
        let url_owned = url.to_string();
        self.emit(UiEvent::CatalogUpdateBusy(true));

        let dl_res = tokio::task::spawn_blocking(move || {
            let mut m = CatalogManager::open(root_dir)?;
            let info = m.download_external_uad_https(&url_owned, consent_acknowledged)?;
            Ok::<_, appdock_classify::ClassifyError>((m, info))
        })
        .await;

        self.emit(UiEvent::CatalogUpdateBusy(false));
        match dl_res {
            Ok(Ok((updated_mgr, info))) => {
                self.catalog_mgr = Some(updated_mgr);
                self.sync_engine_from_manager();
                self.emit_catalog_status();
                self.reclassify_current_packages_in_memory();
                self.emit(UiEvent::StatusNotice(format!(
                    "Downloaded UAD-NG catalog '{}' ({} entries, GPL-3.0, {}). Re-classified in memory (0 ADB mutations).",
                    info.version,
                    info.entry_count,
                    info.signature_status.label_en()
                )));
            }
            Ok(Err(e)) => self.emit(UiEvent::ErrorNotice(format!(
                "Catalog download failed (previous catalog preserved): {e}"
            ))),
            Err(e) => self.emit(UiEvent::ErrorNotice(format!(
                "Catalog download worker failed: {e}"
            ))),
        }
    }

    fn cmd_set_external_enabled(&mut self, enabled: bool) {
        if let Some(ref mut mgr) = self.catalog_mgr {
            if let Err(e) = mgr.set_external_enabled(enabled) {
                self.emit(UiEvent::ErrorNotice(format!(
                    "Failed to toggle external catalog: {e}"
                )));
                return;
            }
            self.sync_engine_from_manager();
        } else {
            self.classify.set_external_enabled(enabled);
        }
        self.emit_catalog_status();
        self.reclassify_current_packages_in_memory();
        self.emit(UiEvent::StatusNotice(if enabled {
            "Enabled external UAD-NG catalog and re-classified packages.".into()
        } else {
            "Disabled external UAD-NG catalog; active packages now use AppDock Clean-Room + Safety Engine.".into()
        }));
    }

    fn cmd_rollback_external(&mut self) {
        let Some(ref mut mgr) = self.catalog_mgr else {
            return;
        };
        match mgr.rollback_external_uad() {
            Ok(info) => {
                self.sync_engine_from_manager();
                self.emit_catalog_status();
                self.reclassify_current_packages_in_memory();
                self.emit(UiEvent::StatusNotice(format!(
                    "Rolled back external catalog to previous known-good version '{}' ({} entries).",
                    info.version, info.entry_count
                )));
            }
            Err(e) => self.emit(UiEvent::ErrorNotice(format!(
                "Catalog rollback failed: {e}"
            ))),
        }
    }

    fn cmd_clear_external_feed(&mut self) {
        if let Some(ref mut mgr) = self.catalog_mgr {
            if let Err(e) = mgr.remove_external_uad() {
                self.emit(UiEvent::ErrorNotice(format!(
                    "Failed to remove external catalog: {e}"
                )));
                return;
            }
            self.sync_engine_from_manager();
        } else {
            self.classify.set_external_feed(None);
            self.external_label = None;
        }
        self.emit_catalog_status();
        self.reclassify_current_packages_in_memory();
        self.emit(UiEvent::StatusNotice(
            "Removed external UAD-NG catalog; using AppDock Clean-Room baseline only.".into(),
        ));
    }

    async fn cmd_connect_wifi(&mut self, endpoint: &str) {
        let Some(ref adb) = self.raw_adb else {
            return;
        };
        self.emit(UiEvent::TaskBusyChanged {
            kind: ActiveTaskKind::ConnectingWifi,
            subject: Some(endpoint.to_string()),
            busy: true,
        });
        let res = adb.connect_wifi(endpoint).await;
        self.emit(UiEvent::TaskBusyChanged {
            kind: ActiveTaskKind::ConnectingWifi,
            subject: None,
            busy: false,
        });
        match res {
            Ok(msg) => {
                info!(endpoint, msg, "Wireless ADB connected");
                self.emit(UiEvent::StatusNotice(msg));
                self.cmd_refresh_devices().await;
            }
            Err(e) => self.emit(UiEvent::ErrorNotice(format!("Wi-Fi connect failed: {e}"))),
        }
    }

    async fn cmd_pair_wireless(&mut self, endpoint: &str, code: &str) {
        let Some(ref adb) = self.raw_adb else {
            return;
        };
        self.emit(UiEvent::TaskBusyChanged {
            kind: ActiveTaskKind::PairingWifi,
            subject: Some(endpoint.to_string()),
            busy: true,
        });
        let res = adb.pair_wireless(endpoint, code).await;
        self.emit(UiEvent::TaskBusyChanged {
            kind: ActiveTaskKind::PairingWifi,
            subject: None,
            busy: false,
        });
        match res {
            Ok(msg) => {
                info!(endpoint, msg, "Wireless Debugging paired");
                self.emit(UiEvent::StatusNotice(msg));
            }
            Err(e) => self.emit(UiEvent::ErrorNotice(format!(
                "Wireless pairing failed: {e}"
            ))),
        }
    }

    async fn cmd_install_apks(&mut self, paths: &[PathBuf], options: ApkInstallOptions) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            self.emit(UiEvent::ErrorNotice(
                "Select an Android device and user before installing APKs.".into(),
            ));
            return;
        };

        let bundle = match ApkInstaller::prepare_and_validate(paths) {
            Ok(b) => b,
            Err(e) => {
                self.emit(UiEvent::ErrorNotice(format!("APK validation failed: {e}")));
                return;
            }
        };

        self.emit(UiEvent::ApkInstallStarted {
            source_label: bundle.source_label.clone(),
            split_count: bundle.splits.len(),
        });

        let cancel = CancellationToken::new();
        self.set_active_batch_cancel(Some(cancel.clone()));
        let res = ApkInstaller::install(
            self.transport.as_ref(),
            &mut self.store,
            &self.locks,
            &dev,
            uid,
            &bundle,
            options,
            cancel,
        )
        .await;
        self.set_active_batch_cancel(None);

        match res {
            Ok(report) => {
                let succeeded = report.outcome == ApkInstallOutcome::Succeeded;
                self.emit(UiEvent::ApkInstallFinished(report));
                self.cmd_refresh_history();
                if succeeded {
                    let view_gen = self.bump_view_generation();
                    self.load_packages_for_current_view(view_gen, uid, false)
                        .await;
                }
            }
            Err(e) => {
                self.emit(UiEvent::ErrorNotice(format!("APK install failed: {e}")));
            }
        }
    }

    async fn cmd_export_apk(
        &mut self,
        package_id: &PackageId,
        dest_dir: &Path,
        format: ApkExportFormat,
    ) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            self.emit(UiEvent::ErrorNotice("No active device selected.".into()));
            return;
        };
        self.emit(UiEvent::TaskBusyChanged {
            kind: ActiveTaskKind::ExportingApk,
            subject: Some(package_id.as_str().to_string()),
            busy: true,
        });
        let res = ApkExporter::export_package(
            self.transport.as_ref(),
            &dev,
            uid,
            package_id,
            dest_dir,
            format,
            self.view_cancel.clone(),
        )
        .await;
        self.emit(UiEvent::TaskBusyChanged {
            kind: ActiveTaskKind::ExportingApk,
            subject: None,
            busy: false,
        });
        match res {
            Ok(report) => self.emit(UiEvent::ApkExportFinished(report)),
            Err(e) => self.emit(UiEvent::ErrorNotice(format!("APK export failed: {e}"))),
        }
    }

    async fn cmd_launch_package(&mut self, package_id: &PackageId) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        match launch_package(
            self.transport.as_ref(),
            &dev,
            uid,
            package_id,
            self.view_cancel.clone(),
        )
        .await
        {
            Ok(msg) => self.emit(UiEvent::StatusNotice(msg)),
            Err(e) => self.emit(UiEvent::ErrorNotice(format!("Launch failed: {e}"))),
        }
    }

    async fn cmd_force_stop_package(&mut self, package_id: &PackageId) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        match force_stop_package(
            self.transport.as_ref(),
            &dev,
            uid,
            package_id,
            self.view_cancel.clone(),
        )
        .await
        {
            Ok(()) => self.emit(UiEvent::StatusNotice(format!(
                "Force-stopped {} (user {uid}).",
                package_id.as_str()
            ))),
            Err(e) => self.emit(UiEvent::ErrorNotice(format!("Force-stop failed: {e}"))),
        }
    }

    fn cmd_export_profile(
        &self,
        name: &str,
        description: &str,
        dest_path: &Path,
        selected_only: Option<&BTreeSet<PackageId>>,
        default_action: PackageAction,
    ) {
        let Some(dev) = self.selected_device.as_ref() else {
            self.emit(UiEvent::ErrorNotice("Select a device first.".into()));
            return;
        };
        match ProfileEngine::export_from_device_packages(
            name,
            description,
            dev,
            &self.last_packages,
            selected_only,
            default_action,
        )
        .and_then(|profile| {
            let count = profile.entries.len();
            ProfileEngine::save_to_file(dest_path, &profile)?;
            Ok(count)
        }) {
            Ok(count) => self.emit(UiEvent::StatusNotice(format!(
                "Saved Debloat Profile '{}' ({count} entries) to {}.",
                name,
                dest_path.display()
            ))),
            Err(e) => self.emit(UiEvent::ErrorNotice(format!("Profile export failed: {e}"))),
        }
    }

    fn cmd_load_profile(&self, path: &Path) {
        let Some(dev) = self.selected_device.as_ref() else {
            self.emit(UiEvent::ErrorNotice("Select a device first.".into()));
            return;
        };
        let view_gen = self.active_view_gen.load(Ordering::SeqCst);
        match ProfileEngine::load_from_file(path)
            .and_then(|p| ProfileEngine::evaluate_for_device(&p, dev, &self.last_packages))
        {
            Ok(evaluation) => self.emit(UiEvent::ProfileEvaluated {
                view_gen,
                evaluation,
            }),
            Err(e) => self.emit(UiEvent::ErrorNotice(format!("Profile load failed: {e}"))),
        }
    }

    fn cmd_diff_snapshot(&self, snapshot_id: &str) {
        let view_gen = self.active_view_gen.load(Ordering::SeqCst);
        match self.store.load_snapshot(snapshot_id) {
            Ok(Some(snap)) => {
                let diff = SnapshotEngine::diff_snapshot(&snap, &self.last_packages);
                self.emit(UiEvent::SnapshotDiffReady { view_gen, diff });
            }
            Ok(None) => self.emit(UiEvent::ErrorNotice(format!(
                "Snapshot '{snapshot_id}' not found."
            ))),
            Err(e) => self.emit(UiEvent::ErrorNotice(format!("Snapshot load failed: {e}"))),
        }
    }

    fn cmd_export_recovery_scripts(&self, dest_dir: &Path) {
        let (Some(dev), Some(uid)) = (self.selected_device.as_ref(), self.selected_user_id) else {
            self.emit(UiEvent::ErrorNotice(
                "Select a device and user first.".into(),
            ));
            return;
        };
        match RecoveryEngine::write_recovery_scripts(dest_dir, dev, uid, &self.last_packages) {
            Ok(written) => self.emit(UiEvent::RecoveryScriptsWritten(written)),
            Err(e) => self.emit(UiEvent::ErrorNotice(format!(
                "Recovery script export failed: {e}"
            ))),
        }
    }
}

/// Helper to build a single-package `PlanItemRequest` cleanly.
pub fn single_action_request(package_id: PackageId, action: PackageAction) -> PlanItemRequest {
    PlanItemRequest {
        package_id,
        action,
        known_needed_by: Vec::new(),
    }
}
