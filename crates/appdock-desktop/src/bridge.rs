//! Secure Tokio backend actor for AppDock Desktop v2.
//!
//! All business logic, ADB smart sockets, Safety Engine planning, sealed
//! `ValidatedExecutionPlan` storage, SQLite WAL journaling, and bounded icon
//! extraction live strictly in Rust — the React frontend is treated as untrusted.

use crate::dto::{
    ActiveTaskDto, ApkInstallStatusDto, BatchFinishedDto, BatchProgressDto, CatalogInfoDto,
    CatalogStatusDto, CountsDto, CoverageDto, DeviceDto, DeviceSelectedDto, DevicesUpdatedDto,
    DryRunReportDto, DryRunRequestInput, DynamicProtectionDto, ExecutePlanInput, ExportApkInput,
    ExportProfileInput, HistoryLoadedDto, HistoryOperationDto, IconEventDto, NoticeDto,
    PackageDeltaDto, PackageDetailsDto, PackageRowDto, PackagesLoadedDto, ProfileEvalDto,
    ServerInfoDto, SnapshotDiffDto, SnapshotDto, UndoProposalDto, UserDto, notice_from_export,
    notice_from_reconcile, notice_from_recovery_scripts, origin_str, parse_export_format,
    parse_package_action, parse_safety_mode, state_str,
};
use appdock_adb::{AdbClient, AdbConnectionKind, AdbDeviceState, AdbTransport};
use appdock_android::{
    DeviceFingerprint, LogicalDevice, PackageId, ScannedPackage, deduplicate_devices,
    discover_users, inspect_package_details, probe_device_fingerprint, scan_packages_for_user,
};
use appdock_classify::{CatalogManager, ClassificationEngine, OFFICIAL_UAD_NG_JSON_URL};
use appdock_core::{
    AUTO_ICON_MAX_APK_USB_BYTES, AUTO_ICON_MAX_APK_WIFI_BYTES, ApkExporter, ApkInstallOptions,
    ApkInstallOutcome, ApkInstaller, BatchExecutor, DeviceLockRegistry, DryRunPlanner,
    ExecutionOptions, ICON_CACHE_MAX_BYTES, ICON_CACHE_MAX_ENTRIES, MANUAL_ICON_MAX_APK_BYTES,
    ProfileEngine, RecoveryEngine, SinglePackageLiveState, SnapshotEngine,
    compute_icon_cache_key_scoped, extract_icon_from_apk_file, force_stop_package, launch_package,
    load_cached_icon_png_bytes, verify_single_package_state,
};
use appdock_safety::{
    DynamicProtectionSnapshot, OperationTarget, PackageAction, PlanItemRequest, PlanRequest,
    ValidatedExecutionPlan, probe_dynamic_protections,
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
    GetCatalogStatus {
        reply: oneshot::Sender<CatalogStatusDto>,
    },
}

pub struct DesktopController {
    cmd_tx: mpsc::UnboundedSender<BackendCmd>,
    active_view_gen: Arc<AtomicU64>,
    active_batch_cancel: Arc<StdMutex<Option<CancellationToken>>>,
    icon_store: Arc<IconStore>,
    _runtime: Option<tokio::runtime::Runtime>,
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
        let icon_store = Arc::new(IconStore::new(icons_dir.clone()));

        let actor = DesktopActor::new(
            adb.clone(),
            Some(adb),
            store,
            Some(db_path),
            icons_dir,
            Arc::clone(&icon_store),
            Some(catalog_mgr),
            classify,
            sink,
            Arc::clone(&active_view_gen),
            Arc::clone(&active_batch_cancel),
        );
        rt.spawn(actor.run(cmd_rx));

        Ok(Self {
            cmd_tx,
            active_view_gen,
            active_batch_cancel,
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
        );
        tokio::spawn(actor.run(cmd_rx));

        Self {
            cmd_tx,
            active_view_gen,
            active_batch_cancel,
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
    icon_sem: Arc<Semaphore>,

    devices: Vec<LogicalDevice>,
    selected_device: Option<DeviceFingerprint>,
    selected_user_id: Option<u32>,
    last_dynamic: Option<DynamicProtectionSnapshot>,
    last_packages: Vec<ScannedPackage>,
    /// Sealed execution plans live strictly inside Rust — NEVER exposed to frontend JS.
    pending_plans: HashMap<String, ValidatedExecutionPlan>,
    view_cancel: CancellationToken,
    active_batch_cancel: Arc<StdMutex<Option<CancellationToken>>>,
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
            BackendCmd::InstallApks { paths } => self.cmd_install_apks(&paths).await,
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
            BackendCmd::GetCatalogStatus { reply } => {
                let _ = reply.send(self.current_catalog_status(false));
            }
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

        let mut rows = Vec::with_capacity(scan.packages.len());
        let mut cls_only = Vec::with_capacity(scan.packages.len());
        for pkg in &scan.packages {
            let cls = self
                .classify
                .classify(&pkg.package_id, &dev, Some(&dynamic));
            rows.push(PackageRowDto::from_scanned(pkg, &cls));
            cls_only.push(cls);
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

        tokio::spawn(async move {
            let Ok(_permit) = sem.acquire_owned().await else {
                return;
            };
            if cancel.is_cancelled() || active_gen.load(Ordering::SeqCst) != view_gen {
                return;
            }
            if let Ok(details) = inspect_package_details(
                transport.as_ref(),
                &dev.transport_serial,
                &package_id,
                uid,
                dev.sdk_int,
                cancel.clone(),
            )
            .await
                && !cancel.is_cancelled()
                && active_gen.load(Ordering::SeqCst) == view_gen
                && let Ok(val) = serde_json::to_value(serde_json::json!({
                    "viewGen": view_gen,
                    "details": PackageDetailsDto::from(&details),
                }))
            {
                sink.emit_json("appdock://package-details", val);
            }
        });
    }

    fn cmd_request_icon(&self, package_id: PackageId, base_apk_path: String, force: bool) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        if base_apk_path.is_empty() {
            return;
        }
        let view_gen = self.active_view_gen.load(Ordering::SeqCst);
        let cancel = self.view_cancel.clone();
        let transport = Arc::clone(&self.transport);
        let sem = Arc::clone(&self.icon_sem);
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
            let Ok(_permit) = sem.acquire_owned().await else {
                return;
            };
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

            let stat = match transport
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
                    });
                    return;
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

            // 1. Check disk/SQLite LRU cache first (0 APK transfer!)
            if let Some(ref dir) = icons_dir {
                let png_path = dir.join(&rel_png);
                let none_path = dir.join(&rel_none);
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
                        });
                        return;
                    }
                } else if none_path.exists() {
                    emit_icon(IconEventDto {
                        view_gen,
                        package_id: package_id.as_str().to_string(),
                        status: "unavailable",
                        cache_key: None,
                        size_bytes: None,
                    });
                    return;
                }
            }

            // 2. Enforce transport-aware size cap before pulling APK
            if apk_size > max_apk_bytes {
                emit_icon(IconEventDto {
                    view_gen,
                    package_id: package_id.as_str().to_string(),
                    status: "tooLarge",
                    cache_key: None,
                    size_bytes: Some(apk_size),
                });
                return;
            }

            // 3. Stream APK via ADB SYNC RECV to temporary file, extract 64x64 PNG, save to LRU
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
                    size_bytes: None,
                });
                return;
            }

            let icons_dir_bg = icons_dir.clone();
            let db_bg = db_path.clone();
            let key_bg = cache_key.clone();
            let saved = tokio::task::spawn_blocking(move || {
                let extracted = extract_icon_from_apk_file(&tmp_path);
                drop(tmp);
                let dir = icons_dir_bg?;
                let _ = std::fs::create_dir_all(&dir);
                let Some(dec) = extracted else {
                    let _ = std::fs::write(dir.join(&rel_none), b"");
                    return None;
                };
                let dest = dir.join(&rel_png);
                if appdock_store::atomic_write_file(&dest, &dec.png_bytes).is_ok() {
                    if let Some(ref db_p) = db_bg
                        && let Ok(mut s) = AppDockStore::open(db_p)
                    {
                        let _ = s.upsert_icon_cache_entry(&IconCacheEntry {
                            cache_key: key_bg,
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
                    return Some(dest);
                }
                None
            })
            .await
            .ok()
            .flatten();

            if let Some(dest) = saved {
                icon_store.register(cache_key.clone(), dest);
                emit_icon(IconEventDto {
                    view_gen,
                    package_id: package_id.as_str().to_string(),
                    status: "ready",
                    cache_key: Some(cache_key),
                    size_bytes: Some(apk_size),
                });
            } else {
                emit_icon(IconEventDto {
                    view_gen,
                    package_id: package_id.as_str().to_string(),
                    status: "unavailable",
                    cache_key: None,
                    size_bytes: None,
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
                if p.extension().is_some_and(|e| e == "png") && std::fs::remove_file(&p).is_ok() {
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
                format!("Cleared {removed} cached icon file(s)."),
                format!("Đã xóa {removed} tệp icon lưu đệm."),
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

        let dto = DryRunReportDto::from(&out.report);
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
                    self.emit(
                        "appdock://batch-finished",
                        &BatchFinishedDto {
                            op_id: plan.plan_id().to_string(),
                            status: "interrupted",
                            total: total_steps,
                            succeeded: 0,
                            failed: total_steps,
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

        let sess_gen = Arc::clone(&self.session_gen);
        let prog_sink = Arc::clone(&self.sink);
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
                if let Ok(val) = serde_json::to_value(BatchProgressDto::from_update(&upd)) {
                    prog_sink.emit_json("appdock://batch-progress", val);
                }
            },
        )
        .await;
        self.set_active_batch_cancel(None);

        match exec_res {
            Ok(report) => {
                let view_gen = self.active_view_gen.load(Ordering::SeqCst);
                for rec in &report.records {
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
                        let delta = match live_state {
                            SinglePackageLiveState::Absent => PackageDeltaDto {
                                view_gen,
                                package_id: rec.package_id.as_str().to_string(),
                                present: false,
                                origin: None,
                                state: None,
                            },
                            SinglePackageLiveState::Present { origin, state, .. } => {
                                PackageDeltaDto {
                                    view_gen,
                                    package_id: rec.package_id.as_str().to_string(),
                                    present: true,
                                    origin: Some(origin_str(origin)),
                                    state: Some(state_str(state)),
                                }
                            }
                        };
                        self.emit("appdock://package-delta", &delta);
                    }
                }
                let finished = BatchFinishedDto::from(&report);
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
                    },
                );
                Err(format!("Execution blocked/failed: {e}"))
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
                self.emit("appdock://journal-reconciled", &serde_json::json!({}));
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

    async fn cmd_install_apks(&mut self, paths: &[PathBuf]) {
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

        self.emit(
            "appdock://apk-install",
            &ApkInstallStatusDto::started(bundle.source_label.clone(), bundle.splits.len()),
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
            ApkInstallOptions::default(),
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
                self.emit(
                    "appdock://apk-install",
                    &ApkInstallStatusDto {
                        running: false,
                        label: None,
                        split_count: 0,
                        outcome: Some("failed"),
                        detail: Some(e.to_string()),
                    },
                );
                self.emit(
                    "appdock://notice",
                    &NoticeDto::error(
                        format!("APK install failed: {e}"),
                        format!("Cài đặt APK thất bại: {e}"),
                    ),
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
            Ok(rep) => self.emit("appdock://notice", &notice_from_export(&rep)),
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
        match launch_package(
            self.transport.as_ref(),
            &dev,
            uid,
            package_id,
            self.view_cancel.clone(),
        )
        .await
        {
            Ok(msg) => self.emit("appdock://notice", &NoticeDto::info(msg.clone(), msg)),
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error(
                    format!("Could not open app: {e}"),
                    format!("Không thể mở ứng dụng: {e}"),
                ),
            ),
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
            Ok(()) => self.emit(
                "appdock://notice",
                &NoticeDto::success(
                    format!("Stopped {}.", package_id.as_str()),
                    format!("Đã buộc dừng {}.", package_id.as_str()),
                ),
            ),
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error(
                    format!("Force stop failed: {e}"),
                    format!("Buộc dừng thất bại: {e}"),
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
            rows.push(PackageRowDto::from_scanned(pkg, &cls));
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
                self.emit("appdock://notice", &NoticeDto::success(msg.clone(), msg));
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
                self.emit("appdock://notice", &NoticeDto::success(msg.clone(), msg));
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
}
