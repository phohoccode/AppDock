//! Strict custom-protocol `IconStore`, dedicated single-connection SQLite metadata worker,
//! and bounded/deduplicated APK icon & label extraction pipeline.

use super::{DesktopActor, EventSink};
use crate::dto::{IconEventDto, NoticeDto};
use appdock_adb::{AdbConnectionKind, AdbTransport};
use appdock_android::{DeviceFingerprint, PackageId};
use appdock_core::{
    AUTO_ICON_MAX_APK_USB_BYTES, AUTO_ICON_MAX_APK_WIFI_BYTES, ICON_CACHE_MAX_BYTES,
    ICON_CACHE_MAX_ENTRIES, MANUAL_ICON_MAX_APK_BYTES, compute_icon_cache_key_scoped,
    extract_icon_and_label_from_apk_file, extract_icon_from_split_apk_file, load_cached_app_label,
    load_cached_icon_png_bytes, verify_cached_icon_png_file,
};
use appdock_store::{AppDockStore, IconCacheEntry};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex as StdMutex, mpsc as std_mpsc};
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use tracing::warn;

const MAX_PENDING_ICON_TASKS: usize = 256;
pub(super) const MAX_BACKGROUND_WARMUP_ICONS: usize = 80;
const ICON_DB_WORKER_QUEUE_CAP: usize = 512;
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
                    "vi:v2",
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
    let rel_png = format!("{cache_key}.png");
    let rel_none = format!("{cache_key}.none");
    let rel_label = format!("{cache_key}.label");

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

    // 2. Enforce transport-aware size cap before pulling base.apk (try tiny split DPI APK first!)
    if apk_size > max_apk_bytes {
        if let Some(dec) = try_split_dpi_icon(Vec::new()).await {
            let icons_dir_bg = icons_dir.clone();
            let rel_png_bg = rel_png.clone();
            let png_len = dec.png_bytes.len() as u64;
            let width = dec.width;
            let height = dec.height;
            let saved_dest = tokio::task::spawn_blocking(move || {
                let dir = icons_dir_bg?;
                let _ = std::fs::create_dir_all(&dir);
                let dest = dir.join(&rel_png_bg);
                if appdock_store::atomic_write_file(&dest, &dec.png_bytes).is_ok() {
                    Some(dest)
                } else {
                    None
                }
            })
            .await
            .ok()
            .flatten();

            if let Some(dest) = saved_dest {
                if let Some(ref worker) = icon_db {
                    worker.record_visuals(IconDbMsg::RecordIconAndVisuals(Box::new(
                        IconVisualRecord {
                            entry: Some(IconCacheEntry {
                                cache_key: cache_key.clone(),
                                file_rel_path: rel_png,
                                size_bytes: png_len,
                                width,
                                height,
                            }),
                            evict_dir: icons_dir.clone(),
                            physical_serial: dev.physical_serial.clone(),
                            package_id: package_id.as_str().to_string(),
                            apk_path: base_apk_path,
                            app_label: None,
                            icon_cache_key: Some(cache_key.clone()),
                            apk_size: Some(apk_size),
                        },
                    )));
                }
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
}
