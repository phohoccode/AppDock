//! Strict custom-protocol `IconStore`, dedicated single-connection SQLite metadata worker,
//! and bounded/deduplicated APK icon & label extraction pipeline.

use super::{DesktopActor, EventSink};
use crate::dto::{IconEventDto, NoticeDto};
use appdock_adb::{AdbConnectionKind, AdbTransport};
use appdock_android::{DeviceFingerprint, PackageId};
use appdock_core::{
    APK_LABEL_PARSER_VERSION, AUTO_ICON_MAX_APK_USB_BYTES, AUTO_ICON_MAX_APK_WIFI_BYTES,
    DecodedAppIcon, ICON_CACHE_MAX_BYTES, ICON_CACHE_MAX_ENTRIES, MANUAL_ICON_MAX_APK_BYTES,
    MAX_ADAPTIVE_XML_BYTES, MAX_ARSC_BYTES, MAX_MANIFEST_BYTES, MAX_SINGLE_ICON_BYTES,
    ManifestLabel, compute_icon_cache_key_scoped, compute_label_cache_key_scoped,
    decode_and_normalize_icon_bytes, extract_app_icon_candidates_from_bytes,
    extract_app_label_from_bytes, extract_icon_and_label_from_apk_file,
    extract_icon_from_split_apk_file, load_cached_app_label, load_cached_icon_png_bytes,
    parse_manifest_label_ref, resolve_adaptive_icon_rasters_from_bytes,
    verify_cached_icon_png_file,
};
use appdock_store::{AppDockStore, IconCacheEntry};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex as StdMutex, mpsc as std_mpsc};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use tracing::warn;

const MAX_PENDING_ICON_TASKS: usize = 256;
pub(super) const MAX_BACKGROUND_WARMUP_ICONS: usize = 80;
const ICON_DB_WORKER_QUEUE_CAP: usize = 512;
pub(super) const LABEL_PREFERRED_LOCALE: &str = "vi";
pub(super) const VISUAL_CACHE_LOCALE_TAG: &str = "vi:v3";
const PARTIAL_EXTRACT_TOTAL_BUDGET: Duration = Duration::from_secs(20);
const PARTIAL_STEP_TIMEOUT: Duration = Duration::from_secs(8);
const PARTIAL_ARSC_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_PARTIAL_ADAPTIVE_XML_TRIES: usize = 2;
const MAX_PARTIAL_ICON_TRIES: usize = 3;
struct IconVisualRecord {
    entry: Option<IconCacheEntry>,
    evict_dir: Option<PathBuf>,
    physical_serial: String,
    package_id: String,
    apk_path: String,
    app_label: Option<String>,
    icon_cache_key: Option<String>,
    apk_size: Option<u64>,
}

enum IconDbMsg {
    Touch { cache_key: String },
    RecordIconAndVisuals(Box<IconVisualRecord>),
    Shutdown,
}

/// Dedicated single-threaded SQLite metadata worker for icon cache touches, upserts, and LRU eviction.
/// Opens ONE persistent `AppDockStore` connection for the lifetime of the app — zero connection churn
/// per icon and zero blocking of `DesktopActor` or safety-critical execution journal transactions.
#[derive(Clone)]
pub(super) struct IconDbWorker {
    tx: std_mpsc::SyncSender<IconDbMsg>,
    shutdown_requested: Arc<AtomicBool>,
    join_handle: Arc<StdMutex<Option<std::thread::JoinHandle<()>>>>,
}

fn process_icon_db_msg(store: &mut AppDockStore, icon_store: &IconStore, msg: IconDbMsg) -> bool {
    match msg {
        IconDbMsg::Shutdown => return false,
        IconDbMsg::Touch { cache_key } => {
            let _ = store.touch_icon_cache_entry(&cache_key);
        }
        IconDbMsg::RecordIconAndVisuals(rec) => {
            let IconVisualRecord {
                entry,
                evict_dir,
                physical_serial,
                package_id,
                apk_path,
                app_label,
                icon_cache_key,
                apk_size,
            } = *rec;
            if let Some(ref ic) = entry {
                let _ = store.upsert_icon_cache_entry(ic);
                if let Some(ref dir) = evict_dir
                    && let Ok(evicted) =
                        store.evict_icons_lru(ICON_CACHE_MAX_BYTES, ICON_CACHE_MAX_ENTRIES)
                {
                    for old_rel in evicted.evicted_rel_paths {
                        icon_store.unregister_rel_path(&old_rel);
                        let _ = std::fs::remove_file(dir.join(old_rel));
                    }
                }
            }
            if app_label.is_some() || icon_cache_key.is_some() {
                let _ = store.upsert_package_visuals(
                    &physical_serial,
                    &package_id,
                    &apk_path,
                    VISUAL_CACHE_LOCALE_TAG,
                    app_label.as_deref(),
                    icon_cache_key.as_deref(),
                    apk_size,
                );
            }
        }
    }
    true
}

impl IconDbWorker {
    pub(super) fn spawn(db_path: PathBuf, icon_store: Arc<IconStore>) -> Self {
        let (tx, rx) = std_mpsc::sync_channel::<IconDbMsg>(ICON_DB_WORKER_QUEUE_CAP);
        let shutdown_requested = Arc::new(AtomicBool::new(false));
        let shutdown_flag = Arc::clone(&shutdown_requested);
        let spawn_res = std::thread::Builder::new()
            .name("appdock-icon-db".to_string())
            .spawn(move || {
                let Ok(mut store) = AppDockStore::open(&db_path) else {
                    warn!(path = %db_path.display(), "IconDbWorker failed to open SQLite store");
                    return;
                };
                while let Ok(msg) = rx.recv() {
                    if !process_icon_db_msg(&mut store, &icon_store, msg) {
                        break;
                    }
                    if shutdown_flag.load(Ordering::Acquire) {
                        while let Ok(next) = rx.try_recv() {
                            if !process_icon_db_msg(&mut store, &icon_store, next) {
                                break;
                            }
                        }
                        break;
                    }
                }
            });
        let join_handle = match spawn_res {
            Ok(h) => Some(h),
            Err(err) => {
                warn!(error = %err, "Failed to spawn dedicated IconDbWorker thread");
                None
            }
        };
        Self {
            tx,
            shutdown_requested,
            join_handle: Arc::new(StdMutex::new(join_handle)),
        }
    }

    /// Best-effort non-blocking LRU touch (drops safely under extreme backpressure).
    fn touch(&self, cache_key: String) {
        if self.shutdown_requested.load(Ordering::Acquire) {
            return;
        }
        let _ = self.tx.try_send(IconDbMsg::Touch { cache_key });
    }

    /// Best-effort bounded persistence for extracted icon + label metadata.
    fn record_visuals(&self, msg: IconDbMsg) {
        if self.shutdown_requested.load(Ordering::Acquire) {
            return;
        }
        let _ = self.tx.try_send(msg);
    }

    /// Signals graceful drain and joins the dedicated SQLite worker thread cleanly.
    pub(super) fn shutdown_and_join(&self) {
        self.shutdown_requested.store(true, Ordering::Release);
        let _ = self.tx.try_send(IconDbMsg::Shutdown);
        let handle = self
            .join_handle
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(h) = handle {
            let _ = h.join();
        }
    }
}

struct PendingIconTaskGuard {
    counter: Arc<AtomicUsize>,
    inflight: Arc<StdMutex<HashSet<String>>>,
    dedup_key: String,
    active_gen: Arc<AtomicU64>,
    view_gen: u64,
}

impl Drop for PendingIconTaskGuard {
    fn drop(&mut self) {
        self.counter.fetch_sub(1, Ordering::AcqRel);
        if self.active_gen.load(Ordering::SeqCst) == self.view_gen {
            let mut set = self
                .inflight
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            set.remove(&self.dedup_key);
        }
    }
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

    /// Removes a single cache key (used on LRU eviction or corruption detection).
    pub fn unregister(&self, key: &str) {
        let mut map = self
            .allowed_files
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        map.remove(key);
    }

    /// Removes an evicted relative file path (e.g. `<24-hex>.png`) from the live lookup table.
    pub fn unregister_rel_path(&self, rel_path: &str) {
        if let Some(key) = rel_path.strip_suffix(".png") {
            self.unregister(key);
        }
    }

    /// Strict custom-protocol lookup: rejects ANY path traversal, non-hex key, or unregistered path.
    /// Automatically unregisters missing or corrupted entries on eviction/corruption races.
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
        if let Some(bytes) = load_cached_icon_png_bytes(&p) {
            Ok(bytes)
        } else {
            // Self-heal eviction race or corrupted cache file cleanly.
            self.unregister(trimmed);
            Err(404)
        }
    }
}

/// Validates that an icon protocol key is strictly 24 lowercase hex characters (zero traversal possible).
pub fn is_valid_icon_cache_key(key: &str) -> bool {
    key.len() == 24
        && key
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl DesktopActor {
    pub(super) fn cmd_request_icon(
        &self,
        package_id: PackageId,
        base_apk_path: String,
        force: bool,
    ) {
        self.spawn_icon_task(package_id, base_apk_path, force);
    }

    pub(super) fn spawn_background_icon_warmup(&self, targets: Vec<(PackageId, String)>) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        let view_gen = self.active_view_gen.load(Ordering::SeqCst);
        let cancel = self.view_cancel.clone();
        let transport = Arc::clone(&self.transport);
        let stat_sem = Arc::clone(&self.stat_sem);
        let warmup_sem = Arc::clone(&self.warmup_sem);
        let sink = Arc::clone(&self.sink);
        let active_gen = Arc::clone(&self.active_view_gen);
        let icon_db = self.icon_db_worker.clone();
        let icons_dir = self.icons_dir.clone();
        let icon_store = Arc::clone(&self.icon_store);
        let pending_fg = Arc::clone(&self.pending_icon_tasks);
        let inflight = Arc::clone(&self.inflight_icons);

        let max_apk_bytes = match dev.connection {
            AdbConnectionKind::Usb => AUTO_ICON_MAX_APK_USB_BYTES,
            AdbConnectionKind::WifiTcpIp | AdbConnectionKind::WifiTls => {
                AUTO_ICON_MAX_APK_WIFI_BYTES
            }
        };

        tokio::spawn(async move {
            for (package_id, base_apk_path) in targets {
                if cancel.is_cancelled() || active_gen.load(Ordering::SeqCst) != view_gen {
                    return;
                }
                // Yield to foreground on-demand icon requests so visible rows are never starved.
                while pending_fg.load(Ordering::Acquire) > 0 {
                    tokio::select! {
                        () = cancel.cancelled() => return,
                        () = tokio::time::sleep(Duration::from_millis(50)) => {}
                    }
                    if active_gen.load(Ordering::SeqCst) != view_gen {
                        return;
                    }
                }
                if base_apk_path.is_empty() {
                    continue;
                }
                let dedup_key = package_id.as_str().to_string();
                {
                    let mut set = inflight
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    if !set.insert(dedup_key.clone()) {
                        continue;
                    }
                }
                let ctx = IconExtractionContext {
                    dev: dev.clone(),
                    uid,
                    view_gen,
                    cancel: cancel.clone(),
                    transport: Arc::clone(&transport),
                    stat_sem: Arc::clone(&stat_sem),
                    download_sem: Arc::clone(&warmup_sem),
                    sink: Arc::clone(&sink),
                    active_gen: Arc::clone(&active_gen),
                    icon_db: icon_db.clone(),
                    icons_dir: icons_dir.clone(),
                    icon_store: Arc::clone(&icon_store),
                    max_apk_bytes,
                };
                run_icon_extraction(ctx, package_id, base_apk_path).await;
                if active_gen.load(Ordering::SeqCst) == view_gen {
                    inflight
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .remove(&dedup_key);
                }
            }
        });
    }

    fn spawn_icon_task(&self, package_id: PackageId, base_apk_path: String, force: bool) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        if base_apk_path.is_empty() {
            return;
        }
        let view_gen = self.active_view_gen.load(Ordering::SeqCst);
        let dedup_key = package_id.as_str().to_string();

        // Deduplicate concurrent requests for the same package in this view generation.
        {
            let mut set = self
                .inflight_icons
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if force {
                set.insert(dedup_key.clone());
            } else if !set.insert(dedup_key.clone()) {
                return;
            }
        }

        // Enforce bounded pending foreground task cap (backpressure).
        let prev = self.pending_icon_tasks.fetch_add(1, Ordering::AcqRel);
        if prev >= MAX_PENDING_ICON_TASKS {
            self.pending_icon_tasks.fetch_sub(1, Ordering::AcqRel);
            self.inflight_icons
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(&dedup_key);
            return;
        }

        let guard = PendingIconTaskGuard {
            counter: Arc::clone(&self.pending_icon_tasks),
            inflight: Arc::clone(&self.inflight_icons),
            dedup_key,
            active_gen: Arc::clone(&self.active_view_gen),
            view_gen,
        };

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

        let ctx = IconExtractionContext {
            dev,
            uid,
            view_gen,
            cancel: self.view_cancel.clone(),
            transport: Arc::clone(&self.transport),
            stat_sem: Arc::clone(&self.stat_sem),
            download_sem: Arc::clone(&self.icon_sem),
            sink: Arc::clone(&self.sink),
            active_gen: Arc::clone(&self.active_view_gen),
            icon_db: self.icon_db_worker.clone(),
            icons_dir: self.icons_dir.clone(),
            icon_store: Arc::clone(&self.icon_store),
            max_apk_bytes,
        };

        tokio::spawn(async move {
            let _guard = guard;
            run_icon_extraction(ctx, package_id, base_apk_path).await;
        });
    }

    pub(super) fn cmd_clear_icon_cache(&mut self) {
        let mut removed = 0usize;
        if let Some(ref dir) = self.icons_dir
            && let Ok(entries) = std::fs::read_dir(dir)
        {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension()
                    .is_some_and(|e| e == "png" || e == "none" || e == "label")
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
}

struct IconExtractionContext {
    dev: DeviceFingerprint,
    uid: u32,
    view_gen: u64,
    cancel: CancellationToken,
    transport: Arc<dyn AdbTransport>,
    stat_sem: Arc<Semaphore>,
    download_sem: Arc<Semaphore>,
    sink: Arc<dyn EventSink>,
    active_gen: Arc<AtomicU64>,
    icon_db: Option<IconDbWorker>,
    icons_dir: Option<PathBuf>,
    icon_store: Arc<IconStore>,
    max_apk_bytes: u64,
}

/// Validates that a remote APK path is strictly safe for single-quoted shell invocation
/// (leading `/`, no traversal `..`, no shell metacharacters, no glob wildcards `*?[]`).
pub(super) fn is_safe_remote_apk_path(path: &str) -> bool {
    !path.is_empty()
        && path.starts_with('/')
        && path.len() <= 512
        && !path.contains("..")
        && path.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(b, b'/' | b'.' | b'_' | b'-' | b'+' | b'=' | b'~' | b'@')
        })
}

/// Validates that a ZIP member path passed to `unzip -p` contains NO shell metacharacters,
/// NO glob wildcards (`*`, `?`, `[`, `]`), NO option prefix (`-`), and NO traversal (`..`).
pub(super) fn is_safe_zip_member_path(entry: &str) -> bool {
    !entry.is_empty()
        && entry.len() <= 256
        && !entry.starts_with('/')
        && !entry.starts_with('-')
        && !entry.contains("..")
        && entry
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'_' | b'-' | b'+'))
}

/// Parses the uncompressed byte length for `expected_member` from Toybox/Info-ZIP `unzip -l` stdout.
pub(super) fn parse_unzip_entry_size(stdout: &str, expected_member: &str) -> Option<u64> {
    for line in stdout.lines() {
        let trimmed = line.trim();
        let mut parts = trimmed.split_whitespace();
        let size_tok = parts.next()?;
        let Ok(size) = size_tok.parse::<u64>() else {
            continue;
        };
        // Format: `<length>  <YYYY-MM-DD> <HH:MM>   <member_name>`
        let _date = parts.next();
        let _time = parts.next();
        let name = parts.next();
        if name == Some(expected_member) && parts.next().is_none() {
            return Some(size);
        }
    }
    None
}

#[derive(Default)]
struct PartialApkVisuals {
    app_label: Option<String>,
    icon: Option<DecodedAppIcon>,
    resolved_icon_paths: Vec<String>,
    manifest_parsed: bool,
}

/// Extracts `android:label` and (optionally) a single raster launcher icon from a large APK
/// on-device via Toybox `unzip -p` over binary-safe `shell,v2,raw:`, without ever downloading
/// the full multi-hundred-megabyte APK.
///
/// Strictly enforces:
/// - path allowlists (no shell injection, no glob wildcards)
/// - per-entry byte caps (`AndroidManifest.xml <= 2 MiB`, `resources.arsc <= 32 MiB`, icon `<= 4 MiB`)
/// - bounded candidate retries and a single total wall-clock budget (`20s`)
/// - independent label vs. icon outcomes (label succeeds even if icon is XML-only or fails)
async fn try_partial_apk_visuals_via_unzip(
    transport: &dyn AdbTransport,
    serial: &str,
    base_apk_path: &str,
    need_icon: bool,
    preferred_lang: &str,
    cancel: &CancellationToken,
) -> PartialApkVisuals {
    let mut out = PartialApkVisuals::default();
    if !is_safe_remote_apk_path(base_apk_path) || cancel.is_cancelled() {
        return out;
    }

    let deadline = Instant::now() + PARTIAL_EXTRACT_TOTAL_BUDGET;
    let remaining_for = |cap: Duration| -> Option<Duration> {
        let rem = deadline.saturating_duration_since(Instant::now());
        if rem.is_zero() || cancel.is_cancelled() {
            None
        } else {
            Some(rem.min(cap))
        }
    };

    // Step 1: Extract AndroidManifest.xml (typically 5-60 KiB, <100ms).
    let Some(t_manifest) = remaining_for(PARTIAL_STEP_TIMEOUT) else {
        return out;
    };
    let manifest_cmd = format!("unzip -p '{base_apk_path}' AndroidManifest.xml");
    let Ok(manifest_res) = transport
        .shell_bytes(
            serial,
            &manifest_cmd,
            MAX_MANIFEST_BYTES as usize,
            Some(t_manifest),
            cancel.clone(),
        )
        .await
    else {
        return out;
    };
    if !manifest_res.is_success() || manifest_res.stdout.is_empty() {
        return out;
    }
    let manifest_bytes = manifest_res.stdout;
    out.manifest_parsed = true;

    let label_ref = parse_manifest_label_ref(&manifest_bytes);
    let inline_label = if matches!(label_ref, Some(ManifestLabel::Inline(_))) {
        extract_app_label_from_bytes(&manifest_bytes, None, preferred_lang)
    } else {
        None
    };
    out.app_label = inline_label;

    let need_arsc = matches!(label_ref, Some(ManifestLabel::ResourceId(_))) || need_icon;
    let mut arsc_bytes: Option<Vec<u8>> = None;

    if need_arsc {
        // Step 2a: Pre-check resources.arsc uncompressed size via `unzip -l` (~20ms) so we never
        // waste bandwidth streaming an oversized table (e.g. 85 MB Settings.apk).
        if let Some(t_list) = remaining_for(PARTIAL_STEP_TIMEOUT) {
            let list_cmd = format!("unzip -l '{base_apk_path}' resources.arsc");
            if let Ok(list_res) = transport
                .shell(serial, &list_cmd, Some(t_list), cancel.clone())
                .await
                && list_res.is_success()
                && let Some(arsc_sz) = parse_unzip_entry_size(&list_res.stdout, "resources.arsc")
                && arsc_sz > 0
                && arsc_sz <= MAX_ARSC_BYTES
                && let Some(t_arsc) = remaining_for(PARTIAL_ARSC_TIMEOUT)
            {
                let arsc_cmd = format!("unzip -p '{base_apk_path}' resources.arsc");
                if let Ok(arsc_res) = transport
                    .shell_bytes(
                        serial,
                        &arsc_cmd,
                        MAX_ARSC_BYTES as usize,
                        Some(t_arsc),
                        cancel.clone(),
                    )
                    .await
                    && arsc_res.is_success()
                    && !arsc_res.stdout.is_empty()
                {
                    arsc_bytes = Some(arsc_res.stdout);
                }
            }
        }
    }

    // Resolve real localized label from Manifest + ARSC (off main async executor).
    if out.app_label.is_none() && arsc_bytes.is_some() {
        let m_clone = manifest_bytes.clone();
        let a_clone = arsc_bytes.clone();
        let lang_owned = preferred_lang.to_string();
        out.app_label = tokio::task::spawn_blocking(move || {
            extract_app_label_from_bytes(&m_clone, a_clone.as_deref(), &lang_owned)
        })
        .await
        .ok()
        .flatten();
    }

    if !need_icon || cancel.is_cancelled() {
        return out;
    }

    // Step 3: Resolve exact raster icon paths (plus bounded adaptive-icon XML resolution).
    let (mut rasters, xmls) = {
        let m_clone = manifest_bytes;
        let a_clone = arsc_bytes.clone();
        tokio::task::spawn_blocking(move || {
            extract_app_icon_candidates_from_bytes(&m_clone, a_clone.as_deref())
        })
        .await
        .unwrap_or_default()
    };

    if rasters.is_empty()
        && let Some(ref arsc) = arsc_bytes
    {
        for xml_path in xmls.into_iter().take(MAX_PARTIAL_ADAPTIVE_XML_TRIES) {
            if !is_safe_zip_member_path(&xml_path) {
                continue;
            }
            let Some(t_xml) = remaining_for(PARTIAL_STEP_TIMEOUT) else {
                break;
            };
            let xml_cmd = format!("unzip -p '{base_apk_path}' '{xml_path}'");
            if let Ok(xml_res) = transport
                .shell_bytes(
                    serial,
                    &xml_cmd,
                    MAX_ADAPTIVE_XML_BYTES as usize,
                    Some(t_xml),
                    cancel.clone(),
                )
                .await
                && xml_res.is_success()
                && !xml_res.stdout.is_empty()
            {
                let xml_bytes = xml_res.stdout;
                let a_clone = arsc.clone();
                let resolved = tokio::task::spawn_blocking(move || {
                    resolve_adaptive_icon_rasters_from_bytes(&xml_bytes, &a_clone)
                })
                .await
                .unwrap_or_default();
                for p in resolved {
                    if !rasters.contains(&p) {
                        rasters.push(p);
                    }
                }
                if !rasters.is_empty() {
                    break;
                }
            }
        }
    }

    out.resolved_icon_paths.clone_from(&rasters);

    // Step 4: Pull at most MAX_PARTIAL_ICON_TRIES raster icon candidates (typically 5-40 KiB).
    for icon_path in rasters.into_iter().take(MAX_PARTIAL_ICON_TRIES) {
        if !is_safe_zip_member_path(&icon_path) {
            continue;
        }
        let Some(t_icon) = remaining_for(PARTIAL_STEP_TIMEOUT) else {
            break;
        };
        let icon_cmd = format!("unzip -p '{base_apk_path}' '{icon_path}'");
        if let Ok(icon_res) = transport
            .shell_bytes(
                serial,
                &icon_cmd,
                MAX_SINGLE_ICON_BYTES as usize,
                Some(t_icon),
                cancel.clone(),
            )
            .await
            && icon_res.is_success()
            && !icon_res.stdout.is_empty()
        {
            let raw = icon_res.stdout;
            let decoded =
                tokio::task::spawn_blocking(move || decode_and_normalize_icon_bytes(&raw))
                    .await
                    .ok()
                    .flatten();
            if decoded.is_some() {
                out.icon = decoded;
                break;
            }
        }
    }

    out
}

async fn run_icon_extraction(
    ctx: IconExtractionContext,
    package_id: PackageId,
    base_apk_path: String,
) {
    let IconExtractionContext {
        dev,
        uid,
        view_gen,
        cancel,
        transport,
        stat_sem,
        download_sem,
        sink,
        active_gen,
        icon_db,
        icons_dir,
        icon_store,
        max_apk_bytes,
    } = ctx;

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
    let label_cache_key = compute_label_cache_key_scoped(
        &dev.physical_serial,
        uid,
        package_id.as_str(),
        apk_size,
        stat.mtime,
        LABEL_PREFERRED_LOCALE,
        APK_LABEL_PARSER_VERSION,
    );
    let rel_png = format!("{cache_key}.png");
    let rel_none = format!("{cache_key}.none");
    let rel_label = format!("{label_cache_key}.label");

    // 1. Check disk cache with structural PNG header+IEND verification (zero full-PNG alloc, zero SQLite open!)
    if let Some(ref dir) = icons_dir {
        let png_path = dir.join(&rel_png);
        let none_path = dir.join(&rel_none);
        let label_path = dir.join(&rel_label);
        let cached_label = load_cached_app_label(&label_path);
        if png_path.exists() {
            let png_bg = png_path.clone();
            let ok = tokio::task::spawn_blocking(move || verify_cached_icon_png_file(&png_bg))
                .await
                .unwrap_or(false);
            if ok {
                if let Some(ref worker) = icon_db {
                    worker.touch(cache_key.clone());
                }
                icon_store.register(cache_key.clone(), png_path);
                emit_icon(IconEventDto {
                    view_gen,
                    package_id: package_id.as_str().to_string(),
                    status: "ready",
                    cache_key: Some(cache_key.clone()),
                    size_bytes: Some(apk_size),
                    app_label: cached_label.clone(),
                });

                // If a valid icon was already cached (e.g. from split DPI or prior parser version)
                // but the scoped label is missing, backfill ONLY the label via partial unzip without
                // re-downloading the full APK or icon. Never write a negative marker on transient error.
                if cached_label.is_none()
                    && !cancel.is_cancelled()
                    && active_gen.load(Ordering::SeqCst) == view_gen
                    && let Ok(_permit) = download_sem.acquire_owned().await
                    && !cancel.is_cancelled()
                    && active_gen.load(Ordering::SeqCst) == view_gen
                {
                    let partial = try_partial_apk_visuals_via_unzip(
                        transport.as_ref(),
                        &dev.transport_serial,
                        &base_apk_path,
                        false,
                        LABEL_PREFERRED_LOCALE,
                        &cancel,
                    )
                    .await;
                    if let Some(lbl) = partial.app_label {
                        let lbl_path_bg = dir.join(&rel_label);
                        let lbl_clone = lbl.clone();
                        let _ = tokio::task::spawn_blocking(move || {
                            let _ = appdock_store::atomic_write_file(
                                &lbl_path_bg,
                                lbl_clone.as_bytes(),
                            );
                        })
                        .await;
                        if let Some(ref worker) = icon_db {
                            worker.record_visuals(IconDbMsg::RecordIconAndVisuals(Box::new(
                                IconVisualRecord {
                                    entry: None,
                                    evict_dir: None,
                                    physical_serial: dev.physical_serial.clone(),
                                    package_id: package_id.as_str().to_string(),
                                    apk_path: base_apk_path,
                                    app_label: Some(lbl.clone()),
                                    icon_cache_key: Some(cache_key.clone()),
                                    apk_size: Some(apk_size),
                                },
                            )));
                        }
                        emit_icon(IconEventDto {
                            view_gen,
                            package_id: package_id.as_str().to_string(),
                            status: "ready",
                            cache_key: Some(cache_key),
                            size_bytes: Some(apk_size),
                            app_label: Some(lbl),
                        });
                    }
                }
                return;
            }
        } else if none_path.exists() {
            emit_icon(IconEventDto {
                view_gen,
                package_id: package_id.as_str().to_string(),
                status: "unavailable",
                cache_key: None,
                size_bytes: Some(apk_size),
                app_label: cached_label.clone(),
            });
            if cached_label.is_none()
                && !cancel.is_cancelled()
                && active_gen.load(Ordering::SeqCst) == view_gen
                && let Ok(_permit) = download_sem.acquire_owned().await
                && !cancel.is_cancelled()
                && active_gen.load(Ordering::SeqCst) == view_gen
            {
                let partial = try_partial_apk_visuals_via_unzip(
                    transport.as_ref(),
                    &dev.transport_serial,
                    &base_apk_path,
                    false,
                    LABEL_PREFERRED_LOCALE,
                    &cancel,
                )
                .await;
                if let Some(lbl) = partial.app_label {
                    let lbl_path_bg = dir.join(&rel_label);
                    let lbl_clone = lbl.clone();
                    let _ = tokio::task::spawn_blocking(move || {
                        let _ =
                            appdock_store::atomic_write_file(&lbl_path_bg, lbl_clone.as_bytes());
                    })
                    .await;
                    if let Some(ref worker) = icon_db {
                        worker.record_visuals(IconDbMsg::RecordIconAndVisuals(Box::new(
                            IconVisualRecord {
                                entry: None,
                                evict_dir: None,
                                physical_serial: dev.physical_serial.clone(),
                                package_id: package_id.as_str().to_string(),
                                apk_path: base_apk_path,
                                app_label: Some(lbl.clone()),
                                icon_cache_key: None,
                                apk_size: Some(apk_size),
                            },
                        )));
                    }
                    emit_icon(IconEventDto {
                        view_gen,
                        package_id: package_id.as_str().to_string(),
                        status: "unavailable",
                        cache_key: None,
                        size_bytes: Some(apk_size),
                        app_label: Some(lbl),
                    });
                }
            }
            return;
        }
    }

    // Slow phase: acquire bounded download permit only when pulling an uncached APK over ADB
    let Ok(_permit) = download_sem.acquire_owned().await else {
        return;
    };
    if cancel.is_cancelled() || active_gen.load(Ordering::SeqCst) != view_gen {
        return;
    }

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

    // 2. Enforce transport-aware size cap before pulling full base.apk:
    //    NEVER auto-download a full APK exceeding max_apk_bytes. Instead, extract ONLY
    //    AndroidManifest.xml + resources.arsc + (optional) single icon entry via on-device
    //    `unzip -p`, then fall back to tiny split DPI APK for the icon while preserving any
    //    extracted real label independently of icon success.
    if apk_size > max_apk_bytes {
        let mut partial = try_partial_apk_visuals_via_unzip(
            transport.as_ref(),
            &dev.transport_serial,
            &base_apk_path,
            true,
            LABEL_PREFERRED_LOCALE,
            &cancel,
        )
        .await;

        if partial.icon.is_none() && !cancel.is_cancelled() {
            partial.icon = try_split_dpi_icon(partial.resolved_icon_paths.clone()).await;
        }

        let icons_dir_bg = icons_dir.clone();
        let rel_png_bg = rel_png.clone();
        let rel_label_bg = rel_label.clone();
        let icon_meta = partial
            .icon
            .as_ref()
            .map(|dec| (dec.png_bytes.len() as u64, dec.width, dec.height));

        let (saved_dest, extracted_label) = tokio::task::spawn_blocking(move || {
            let Some(dir) = icons_dir_bg else {
                return (None, partial.app_label);
            };
            let _ = std::fs::create_dir_all(&dir);

            if let Some(ref lbl) = partial.app_label {
                let _ = appdock_store::atomic_write_file(&dir.join(&rel_label_bg), lbl.as_bytes());
            }

            let mut icon_dest: Option<PathBuf> = None;
            if let Some(dec) = partial.icon {
                let dest = dir.join(&rel_png_bg);
                if appdock_store::atomic_write_file(&dest, &dec.png_bytes).is_ok() {
                    icon_dest = Some(dest);
                }
            }
            (icon_dest, partial.app_label)
        })
        .await
        .unwrap_or((None, None));

        if let Some(ref worker) = icon_db
            && (saved_dest.is_some() || extracted_label.is_some())
        {
            let entry = saved_dest
                .as_ref()
                .and(icon_meta)
                .map(|(sz, w, h)| IconCacheEntry {
                    cache_key: cache_key.clone(),
                    file_rel_path: rel_png,
                    size_bytes: sz,
                    width: w,
                    height: h,
                });
            worker.record_visuals(IconDbMsg::RecordIconAndVisuals(Box::new(
                IconVisualRecord {
                    entry,
                    evict_dir: icons_dir,
                    physical_serial: dev.physical_serial.clone(),
                    package_id: package_id.as_str().to_string(),
                    apk_path: base_apk_path,
                    app_label: extracted_label.clone(),
                    icon_cache_key: saved_dest.as_ref().map(|_| cache_key.clone()),
                    apk_size: Some(apk_size),
                },
            )));
        }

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
                status: if partial.manifest_parsed {
                    "unavailable"
                } else {
                    "tooLarge"
                },
                cache_key: None,
                size_bytes: Some(apk_size),
                app_label: extracted_label,
            });
        }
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

    if visuals.icon.is_none() {
        visuals.icon = try_split_dpi_icon(visuals.resolved_icon_paths.clone()).await;
    }

    let icons_dir_bg = icons_dir.clone();
    let rel_png_bg = rel_png.clone();
    let icon_meta = visuals
        .icon
        .as_ref()
        .map(|dec| (dec.png_bytes.len() as u64, dec.width, dec.height));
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
            let dest = dir.join(&rel_png_bg);
            if appdock_store::atomic_write_file(&dest, &dec.png_bytes).is_ok() {
                icon_dest = Some(dest);
            }
        } else {
            let _ = std::fs::write(dir.join(&rel_none), b"");
        }

        (icon_dest, visuals.app_label)
    })
    .await
    .unwrap_or((None, None));

    if let Some(ref worker) = icon_db
        && (saved_dest.is_some() || extracted_label.is_some())
    {
        let entry = saved_dest
            .as_ref()
            .and(icon_meta)
            .map(|(sz, w, h)| IconCacheEntry {
                cache_key: cache_key.clone(),
                file_rel_path: rel_png,
                size_bytes: sz,
                width: w,
                height: h,
            });
        worker.record_visuals(IconDbMsg::RecordIconAndVisuals(Box::new(
            IconVisualRecord {
                entry,
                evict_dir: icons_dir,
                physical_serial: dev.physical_serial.clone(),
                package_id: package_id.as_str().to_string(),
                apk_path: base_apk_path,
                app_label: extracted_label.clone(),
                icon_cache_key: saved_dest.as_ref().map(|_| cache_key.clone()),
                apk_size: Some(apk_size),
            },
        )));
    }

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
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn icon_db_worker_flushes_writes_and_joins_cleanly_on_shutdown() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("worker_test.db");
        let icons_dir = dir.path().join("icons");
        std::fs::create_dir_all(&icons_dir).unwrap();
        let store = AppDockStore::open(&db_path).unwrap();
        drop(store);

        let icon_store = Arc::new(IconStore::new(Some(icons_dir.clone())));
        let worker = IconDbWorker::spawn(db_path.clone(), Arc::clone(&icon_store));

        // Queue visual persistence + backpressure burst well beyond queue capacity
        for i in 0..8 {
            let key = format!("{i:024x}");
            worker.record_visuals(IconDbMsg::RecordIconAndVisuals(Box::new(
                IconVisualRecord {
                    entry: Some(IconCacheEntry {
                        cache_key: key.clone(),
                        file_rel_path: format!("{key}.png"),
                        size_bytes: 128,
                        width: 64,
                        height: 64,
                    }),
                    evict_dir: Some(icons_dir.clone()),
                    physical_serial: "SER_WORKER".to_string(),
                    package_id: format!("com.example.pkg{i}"),
                    apk_path: format!("/data/app/pkg{i}/base.apk"),
                    app_label: Some(format!("Label {i}")),
                    icon_cache_key: Some(key.clone()),
                    apk_size: Some(1024 + i as u64),
                },
            )));
            worker.touch(key);
        }

        // Graceful shutdown must drain queued records and join OS thread cleanly
        worker.shutdown_and_join();

        // Subsequent writes after shutdown are safely dropped without panic
        worker.touch("0000000000000000000000ff".to_string());

        let reopened = AppDockStore::open(&db_path).unwrap();
        let visuals = reopened
            .load_cached_visuals_for_device("SER_WORKER")
            .unwrap();
        assert_eq!(visuals.len(), 8);
        assert_eq!(
            visuals.get("com.example.pkg7").and_then(|v| v.1.as_deref()),
            Some("Label 7")
        );
    }

    #[test]
    fn icon_store_self_heals_corrupted_and_missing_png_entries() {
        let dir = tempfile::tempdir().unwrap();
        let key_corrupt = "abcdef0123456789abcdef01".to_string();
        let key_missing = "abcdef0123456789abcdef02".to_string();
        let corrupt_path = dir.path().join(format!("{key_corrupt}.png"));
        let missing_path = dir.path().join(format!("{key_missing}.png"));

        // Write a truncated/corrupt PNG (>45 bytes, missing IEND)
        let mut bad_png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        bad_png.extend_from_slice(&[0, 0, 0, 13, b'I', b'H', b'D', b'R']);
        bad_png.extend_from_slice(&[0u8; 64]);
        std::fs::write(&corrupt_path, &bad_png).unwrap();

        let store = IconStore::new(Some(dir.path().to_path_buf()));
        store.register(key_corrupt.clone(), corrupt_path.clone());
        store.register(key_missing.clone(), missing_path);

        // Corrupt PNG is rejected with 404, unlinked from disk, and unregistered
        assert_eq!(store.read_png_bytes_strict(&key_corrupt), Err(404));
        assert!(!corrupt_path.exists());
        // Missing file (eviction race) returns 404 and unregisters cleanly
        assert_eq!(store.read_png_bytes_strict(&key_missing), Err(404));
        // Path traversal always returns 403
        assert_eq!(store.read_png_bytes_strict("../etc/passwd"), Err(403));
    }

    #[test]
    fn validates_remote_apk_and_zip_member_paths_strictly() {
        assert!(is_safe_remote_apk_path(
            "/data/app/OplusVideoEditor/OplusVideoEditor.apk"
        ));
        assert!(is_safe_remote_apk_path(
            "/data/app/~~abc==/com.foo.bar-xyz==/base.apk"
        ));
        assert!(!is_safe_remote_apk_path("/data/app/bad;rm -rf /"));
        assert!(!is_safe_remote_apk_path("/data/app/bad'quote.apk"));
        assert!(!is_safe_remote_apk_path("/data/app/*.apk"));
        assert!(!is_safe_remote_apk_path("/data/app/../etc/passwd"));
        assert!(!is_safe_remote_apk_path("relative/base.apk"));

        assert!(is_safe_zip_member_path("AndroidManifest.xml"));
        assert!(is_safe_zip_member_path(
            "res/drawable-xxhdpi-v4/ic_soloop.png"
        ));
        assert!(!is_safe_zip_member_path("res/*.png"));
        assert!(!is_safe_zip_member_path("res/ic_?.png"));
        assert!(!is_safe_zip_member_path("res/[a-z].png"));
        assert!(!is_safe_zip_member_path("-o"));
        assert!(!is_safe_zip_member_path("../secret.png"));
        assert!(!is_safe_zip_member_path("res/a'b.png"));
        assert!(!is_safe_zip_member_path("res/a b.png"));
    }

    #[test]
    fn parses_toybox_unzip_list_sizes_accurately() {
        let sample = "\
Archive:  /data/app/OplusVideoEditor/OplusVideoEditor.apk
  Length      Date    Time    Name
---------  ---------- -----   ----
 13255856  2009-01-01 00:00   resources.arsc
    43156  2009-01-01 00:00   AndroidManifest.xml
---------                     -------
 13299012                     2 files
";
        assert_eq!(
            parse_unzip_entry_size(sample, "resources.arsc"),
            Some(13_255_856)
        );
        assert_eq!(
            parse_unzip_entry_size(sample, "AndroidManifest.xml"),
            Some(43_156)
        );
        assert_eq!(parse_unzip_entry_size(sample, "missing.xml"), None);
    }

    #[test]
    fn sqlite_visual_cache_invalidates_stale_labels_on_apk_or_locale_or_parser_change() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("cache_inval.db");
        let mut store = AppDockStore::open(&db_path).unwrap();

        // Stored under old parser v2 -> must NOT satisfy v3 scoped lookup
        store
            .upsert_package_visuals(
                "SER1",
                "com.oplus.videoeditor",
                "/data/app/OplusVideoEditor/OplusVideoEditor.apk",
                "vi:v2",
                Some("Old Name"),
                Some("0123456789abcdef01234567"),
                Some(141_024_760),
            )
            .unwrap();
        let v3_miss = store
            .load_cached_visuals_for_device_scoped("SER1", Some(VISUAL_CACHE_LOCALE_TAG))
            .unwrap();
        assert_eq!(
            v3_miss
                .get("com.oplus.videoeditor")
                .and_then(|v| v.1.as_deref()),
            None,
            "v2 label must be invalidated when requesting v3"
        );

        // Upsert v3 label
        store
            .upsert_package_visuals(
                "SER1",
                "com.oplus.videoeditor",
                "/data/app/OplusVideoEditor/OplusVideoEditor.apk",
                VISUAL_CACHE_LOCALE_TAG,
                Some("Soloop Cut"),
                None,
                Some(141_024_760),
            )
            .unwrap();
        let v3_hit = store
            .load_cached_visuals_for_device_scoped("SER1", Some(VISUAL_CACHE_LOCALE_TAG))
            .unwrap();
        assert_eq!(
            v3_hit
                .get("com.oplus.videoeditor")
                .and_then(|v| v.1.as_deref()),
            Some("Soloop Cut")
        );

        // Locale change -> invalidated
        let en_miss = store
            .load_cached_visuals_for_device_scoped("SER1", Some("en:v3"))
            .unwrap();
        assert_eq!(
            en_miss
                .get("com.oplus.videoeditor")
                .and_then(|v| v.1.as_deref()),
            None
        );

        // APK update (different path) with None label -> must NOT retain old label
        store
            .upsert_package_visuals(
                "SER1",
                "com.oplus.videoeditor",
                "/data/app/OplusVideoEditor_v2/base.apk",
                VISUAL_CACHE_LOCALE_TAG,
                None,
                Some("fedcba9876543210fedcba98"),
                Some(142_000_000),
            )
            .unwrap();
        let after_update = store
            .load_cached_visuals_for_device_scoped("SER1", Some(VISUAL_CACHE_LOCALE_TAG))
            .unwrap();
        assert_eq!(
            after_update
                .get("com.oplus.videoeditor")
                .and_then(|v| v.1.as_deref()),
            None,
            "APK path change must invalidate previous cached label"
        );
    }

    #[tokio::test]
    async fn large_apk_never_downloads_full_apk_and_decouples_label_from_icon() {
        use appdock_adb::{
            AdbDeviceEntry, AdbError, AdbResult, AdbServerInfo, DeviceFeatures, RemoteStat,
            ShellBytesOutput, ShellOutput,
        };
        use appdock_android::{DeviceCapabilities, DeviceFormFactor, RomFamily};
        use std::future::Future;
        use std::path::Path;
        use std::pin::Pin;

        struct MockLargeApkTransport {
            manifest_bytes: Vec<u8>,
            full_apk_pulls: Arc<AtomicUsize>,
        }

        impl AdbTransport for MockLargeApkTransport {
            fn ensure_server_ready<'life0, 'async_trait>(
                &'life0 self,
            ) -> Pin<Box<dyn Future<Output = AdbResult<AdbServerInfo>> + Send + 'async_trait>>
            where
                'life0: 'async_trait,
                Self: 'async_trait,
            {
                Box::pin(async { unreachable!() })
            }
            fn list_devices<'life0, 'async_trait>(
                &'life0 self,
            ) -> Pin<Box<dyn Future<Output = AdbResult<Vec<AdbDeviceEntry>>> + Send + 'async_trait>>
            where
                'life0: 'async_trait,
                Self: 'async_trait,
            {
                Box::pin(async { unreachable!() })
            }
            fn device_features<'life0, 'life1, 'async_trait>(
                &'life0 self,
                _serial: &'life1 str,
            ) -> Pin<Box<dyn Future<Output = AdbResult<DeviceFeatures>> + Send + 'async_trait>>
            where
                'life0: 'async_trait,
                'life1: 'async_trait,
                Self: 'async_trait,
            {
                Box::pin(async { unreachable!() })
            }
            fn shell<'life0, 'life1, 'life2, 'async_trait>(
                &'life0 self,
                _serial: &'life1 str,
                _cmd: &'life2 str,
                _timeout: Option<Duration>,
                _cancel: CancellationToken,
            ) -> Pin<Box<dyn Future<Output = AdbResult<ShellOutput>> + Send + 'async_trait>>
            where
                'life0: 'async_trait,
                'life1: 'async_trait,
                'life2: 'async_trait,
                Self: 'async_trait,
            {
                Box::pin(async {
                    Ok(ShellOutput {
                        stdout: String::new(),
                        stderr: String::new(),
                        exit_code: 1,
                        used_v2: true,
                    })
                })
            }
            fn shell_bytes<'life0, 'life1, 'life2, 'async_trait>(
                &'life0 self,
                _serial: &'life1 str,
                cmd: &'life2 str,
                _max_stdout_bytes: usize,
                _timeout: Option<Duration>,
                _cancel: CancellationToken,
            ) -> Pin<Box<dyn Future<Output = AdbResult<ShellBytesOutput>> + Send + 'async_trait>>
            where
                'life0: 'async_trait,
                'life1: 'async_trait,
                'life2: 'async_trait,
                Self: 'async_trait,
            {
                let manifest = self.manifest_bytes.clone();
                let is_manifest = cmd.contains("AndroidManifest.xml");
                let cmd_owned = cmd.to_string();
                Box::pin(async move {
                    if is_manifest {
                        Ok(ShellBytesOutput {
                            stdout: manifest,
                            stderr: String::new(),
                            exit_code: 0,
                        })
                    } else {
                        Err(AdbError::Timeout {
                            context: cmd_owned,
                            timeout: Duration::from_secs(1),
                        })
                    }
                })
            }
            fn sync_stat<'life0, 'life1, 'life2, 'async_trait>(
                &'life0 self,
                _serial: &'life1 str,
                remote_path: &'life2 str,
            ) -> Pin<Box<dyn Future<Output = AdbResult<Option<RemoteStat>>> + Send + 'async_trait>>
            where
                'life0: 'async_trait,
                'life1: 'async_trait,
                'life2: 'async_trait,
                Self: 'async_trait,
            {
                let is_target = remote_path.ends_with("OplusVideoEditor.apk");
                Box::pin(async move {
                    if is_target {
                        Ok(Some(RemoteStat {
                            mode: 0o100_644,
                            size: 141_024_760,
                            mtime: 1_700_000_000,
                        }))
                    } else {
                        Ok(None)
                    }
                })
            }
            fn sync_send_file<'life0, 'life1, 'life2, 'life3, 'async_trait>(
                &'life0 self,
                _serial: &'life1 str,
                _local_path: &'life2 Path,
                _remote_path: &'life3 str,
                _unix_mode: u32,
                _cancel: CancellationToken,
            ) -> Pin<Box<dyn Future<Output = AdbResult<u64>> + Send + 'async_trait>>
            where
                'life0: 'async_trait,
                'life1: 'async_trait,
                'life2: 'async_trait,
                'life3: 'async_trait,
                Self: 'async_trait,
            {
                Box::pin(async { unreachable!() })
            }
            fn sync_recv_file<'life0, 'life1, 'life2, 'life3, 'async_trait>(
                &'life0 self,
                _serial: &'life1 str,
                remote_path: &'life2 str,
                _local_path: &'life3 Path,
                _cancel: CancellationToken,
            ) -> Pin<Box<dyn Future<Output = AdbResult<u64>> + Send + 'async_trait>>
            where
                'life0: 'async_trait,
                'life1: 'async_trait,
                'life2: 'async_trait,
                'life3: 'async_trait,
                Self: 'async_trait,
            {
                if remote_path.ends_with("OplusVideoEditor.apk") {
                    self.full_apk_pulls.fetch_add(1, Ordering::SeqCst);
                }
                Box::pin(async {
                    Err(AdbError::CommandFailed {
                        command: "sync:RECV".into(),
                        reason: "must not pull full large APK".into(),
                    })
                })
            }
        }

        struct CaptureSink(StdMutex<Vec<serde_json::Value>>);
        impl EventSink for CaptureSink {
            fn emit_json(&self, _event: &str, payload: serde_json::Value) {
                self.0.lock().unwrap().push(payload);
            }
        }

        // Build minimal inline-label AXML for "Soloop Cut" (no icon -> icon fails, label succeeds)
        fn build_inline_label_axml(label: &str) -> Vec<u8> {
            let strs = ["label", "application", label];
            let mut str_data = Vec::new();
            let mut offsets = Vec::new();
            for s in strs {
                offsets.push(str_data.len() as u32);
                str_data.push(s.encode_utf16().count() as u8);
                str_data.push(s.len() as u8);
                str_data.extend_from_slice(s.as_bytes());
                str_data.push(0);
            }
            while !str_data.len().is_multiple_of(4) {
                str_data.push(0);
            }
            let header_size = 28u16;
            let strings_start = u32::from(header_size) + (strs.len() as u32) * 4;
            let pool_sz = strings_start + str_data.len() as u32;
            let mut pool = Vec::new();
            pool.extend_from_slice(&0x0001u16.to_le_bytes());
            pool.extend_from_slice(&header_size.to_le_bytes());
            pool.extend_from_slice(&pool_sz.to_le_bytes());
            pool.extend_from_slice(&(strs.len() as u32).to_le_bytes());
            pool.extend_from_slice(&0u32.to_le_bytes());
            pool.extend_from_slice(&0x0100u32.to_le_bytes());
            pool.extend_from_slice(&strings_start.to_le_bytes());
            pool.extend_from_slice(&0u32.to_le_bytes());
            for off in offsets {
                pool.extend_from_slice(&off.to_le_bytes());
            }
            pool.extend_from_slice(&str_data);

            let mut res_map = Vec::new();
            res_map.extend_from_slice(&0x0180u16.to_le_bytes());
            res_map.extend_from_slice(&8u16.to_le_bytes());
            res_map.extend_from_slice(&12u32.to_le_bytes());
            res_map.extend_from_slice(&0x0101_0001u32.to_le_bytes());

            let mut elem = Vec::new();
            elem.extend_from_slice(&0x0102u16.to_le_bytes());
            elem.extend_from_slice(&16u16.to_le_bytes());
            elem.extend_from_slice(&(16u32 + 20 + 20).to_le_bytes());
            elem.extend_from_slice(&1u32.to_le_bytes());
            elem.extend_from_slice(&(-1i32).to_le_bytes());
            elem.extend_from_slice(&(-1i32).to_le_bytes());
            elem.extend_from_slice(&1i32.to_le_bytes()); // "application"
            elem.extend_from_slice(&20u16.to_le_bytes());
            elem.extend_from_slice(&20u16.to_le_bytes());
            elem.extend_from_slice(&1u16.to_le_bytes());
            elem.extend_from_slice(&0u16.to_le_bytes());
            elem.extend_from_slice(&0u16.to_le_bytes());
            elem.extend_from_slice(&0u16.to_le_bytes());
            elem.extend_from_slice(&(-1i32).to_le_bytes());
            elem.extend_from_slice(&0i32.to_le_bytes()); // "label"
            elem.extend_from_slice(&2i32.to_le_bytes()); // inline string idx 2
            elem.extend_from_slice(&8u16.to_le_bytes());
            elem.push(0);
            elem.push(0x03); // TYPE_STRING
            elem.extend_from_slice(&2u32.to_le_bytes());

            let total = 8u32 + (pool.len() + res_map.len() + elem.len()) as u32;
            let mut xml = Vec::new();
            xml.extend_from_slice(&0x0003u16.to_le_bytes());
            xml.extend_from_slice(&8u16.to_le_bytes());
            xml.extend_from_slice(&total.to_le_bytes());
            xml.extend_from_slice(&pool);
            xml.extend_from_slice(&res_map);
            xml.extend_from_slice(&elem);
            xml
        }

        let dir = tempfile::tempdir().unwrap();
        let full_apk_pulls = Arc::new(AtomicUsize::new(0));
        let transport = Arc::new(MockLargeApkTransport {
            manifest_bytes: build_inline_label_axml("Soloop Cut"),
            full_apk_pulls: Arc::clone(&full_apk_pulls),
        });
        let sink = Arc::new(CaptureSink(StdMutex::new(Vec::new())));
        let dev = DeviceFingerprint {
            transport_serial: "192.168.1.2:40317".into(),
            physical_serial: "SER_OPPO".into(),
            display_name: "OPPO".into(),
            manufacturer: "OPPO".into(),
            brand: "OPPO".into(),
            model: "CPH2669".into(),
            market_name: Some("OPPO A3x".into()),
            android_release: "14".into(),
            sdk_int: 34,
            build_fingerprint: "fp".into(),
            build_display_id: "display".into(),
            locale: "vi-VN".into(),
            rom_family: RomFamily::ColorOs,
            form_factor: DeviceFormFactor::Phone,
            capabilities: DeviceCapabilities::default(),
            battery_percent: Some(80),
            connection: AdbConnectionKind::WifiTls,
        };
        let ctx = IconExtractionContext {
            dev,
            uid: 0,
            view_gen: 1,
            cancel: CancellationToken::new(),
            transport,
            stat_sem: Arc::new(Semaphore::new(2)),
            download_sem: Arc::new(Semaphore::new(2)),
            sink: sink.clone(),
            active_gen: Arc::new(AtomicU64::new(1)),
            icon_db: None,
            icons_dir: Some(dir.path().to_path_buf()),
            icon_store: Arc::new(IconStore::new(Some(dir.path().to_path_buf()))),
            max_apk_bytes: AUTO_ICON_MAX_APK_WIFI_BYTES,
        };

        run_icon_extraction(
            ctx,
            PackageId::parse("com.oplus.videoeditor").unwrap(),
            "/data/app/OplusVideoEditor/OplusVideoEditor.apk".into(),
        )
        .await;

        assert_eq!(
            full_apk_pulls.load(Ordering::SeqCst),
            0,
            "must NEVER auto-download full APK > 45 MiB"
        );
        let events = sink.0.lock().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["appLabel"].as_str(), Some("Soloop Cut"));
        // Verify no permanent .nolabel file was created
        let has_nolabel = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .any(|e| e.path().extension().is_some_and(|ext| ext == "nolabel"));
        assert!(!has_nolabel);
    }

    #[tokio::test]
    #[ignore = "live read-only probe against connected Android device"]
    async fn live_readonly_probe_large_apks_and_cache_reload() {
        use appdock_adb::{AdbClient, AdbDeviceState};
        use appdock_android::{discover_users, probe_device_fingerprint, scan_packages_for_user};

        struct LiveSink(StdMutex<Vec<serde_json::Value>>);
        impl EventSink for LiveSink {
            fn emit_json(&self, _event: &str, payload: serde_json::Value) {
                self.0.lock().unwrap().push(payload);
            }
        }

        let adb = Arc::new(AdbClient::default());
        let entries = adb.list_devices().await.expect("list_devices");
        let online = entries
            .iter()
            .find(|e| e.state == AdbDeviceState::Device)
            .expect("connected online Android device required");
        let fp = probe_device_fingerprint(adb.as_ref(), online, CancellationToken::new())
            .await
            .expect("probe device");
        let users = discover_users(
            adb.as_ref(),
            &fp.transport_serial,
            fp.sdk_int,
            CancellationToken::new(),
        )
        .await
        .expect("discover users");
        let uid = users.preferred_user().map_or(0, |u| u.id);
        let scan = scan_packages_for_user(
            adb.as_ref(),
            &fp.transport_serial,
            uid,
            fp.sdk_int,
            false,
            CancellationToken::new(),
        )
        .await
        .expect("scan packages");

        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("live_probe.db");
        let icons_dir = dir.path().join("icons");
        std::fs::create_dir_all(&icons_dir).unwrap();
        let store = AppDockStore::open(&db_path).unwrap();
        drop(store);

        let icon_store = Arc::new(IconStore::new(Some(icons_dir.clone())));
        let worker = IconDbWorker::spawn(db_path.clone(), Arc::clone(&icon_store));

        let sink = Arc::new(LiveSink(StdMutex::new(Vec::new())));

        let targets = [
            "com.oplus.videoeditor",
            "com.coloros.relax",
            "com.android.chrome",
            "com.niksoftware.snapseed",
        ];

        for pkg_name in targets {
            let Some(sp) = scan
                .packages
                .iter()
                .find(|p| p.package_id.as_str() == pkg_name)
            else {
                println!("SKIP {pkg_name}: not installed on device");
                continue;
            };
            let t0 = Instant::now();
            let ctx = IconExtractionContext {
                dev: fp.clone(),
                uid,
                view_gen: 1,
                cancel: CancellationToken::new(),
                transport: Arc::clone(&adb) as Arc<dyn AdbTransport>,
                stat_sem: Arc::new(Semaphore::new(2)),
                download_sem: Arc::new(Semaphore::new(2)),
                sink: sink.clone(),
                active_gen: Arc::new(AtomicU64::new(1)),
                icon_db: Some(worker.clone()),
                icons_dir: Some(icons_dir.clone()),
                icon_store: Arc::clone(&icon_store),
                max_apk_bytes: AUTO_ICON_MAX_APK_WIFI_BYTES,
            };
            run_icon_extraction(ctx, sp.package_id.clone(), sp.base_apk_path.clone()).await;
            let elapsed = t0.elapsed().as_millis();
            let last = sink.0.lock().unwrap().last().cloned().unwrap();
            println!(
                "LIVE {pkg_name}: elapsed={elapsed}ms status={} size_bytes={} label={:?} has_icon={}",
                last["status"],
                last["sizeBytes"],
                last["appLabel"],
                last["cacheKey"].is_string()
            );
        }

        // Flush SQLite worker and simulate reopening AppDock -> verify instant SQLite cache hydration
        worker.shutdown_and_join();
        let reopened = AppDockStore::open(&db_path).unwrap();
        let hydrated = reopened
            .load_cached_visuals_for_device_scoped(
                &fp.physical_serial,
                Some(VISUAL_CACHE_LOCALE_TAG),
            )
            .unwrap();
        for pkg_name in targets {
            if let Some((path, lbl, key, sz)) = hydrated.get(pkg_name) {
                let png_ok = key.as_ref().is_some_and(|k| {
                    verify_cached_icon_png_file(&icons_dir.join(format!("{k}.png")))
                });
                println!(
                    "CACHE_RELOAD {pkg_name}: label={lbl:?} png_valid={png_ok} apk_size={sz:?} path={path}"
                );
            }
        }
        assert_eq!(
            hydrated
                .get("com.oplus.videoeditor")
                .and_then(|v| v.1.as_deref()),
            Some("Soloop Cut")
        );
    }
}
