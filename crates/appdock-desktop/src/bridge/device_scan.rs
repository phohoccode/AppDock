//! Device hotplug tracking, selection, profile switching, package scanning, and package inspection.

use super::icon_store::{MAX_BACKGROUND_WARMUP_ICONS, VISUAL_CACHE_LOCALE_TAG};
use super::{BackendCmd, DesktopActor};
use crate::dto::{
    CountsDto, CoverageDto, DeviceDto, DeviceSelectedDto, DevicesUpdatedDto, DynamicProtectionDto,
    IconEventDto, NoticeDto, OtaDriftDto, OtaDriftItemDto, PackageDetailsDto, PackageRowDto,
    PackagesLoadedDto, ServerInfoDto, UserDto,
};
use appdock_adb::{AdbClient, AdbDeviceState};
use appdock_android::{
    PackageId, PackageOrigin, deduplicate_devices, discover_users, inspect_package_details,
    probe_device_fingerprint, scan_packages_for_user,
};
use appdock_classify::{ClassificationEngine, ClassificationSource};
use appdock_core::{
    CatalogDependencyHint, analyze_app_risk, analyze_package_dependencies, detect_ota_drift,
    verify_cached_icon_png_file,
};
use appdock_safety::{DynamicProtectionSnapshot, probe_dynamic_protections_for_device};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tracing::warn;
pub(super) async fn run_device_hotplug_tracker(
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

impl DesktopActor {
    pub(super) async fn cmd_refresh_devices(&mut self) {
        match self.transport.ensure_server_ready().await {
            Ok(info) => self.emit("appdock://server-ready", &ServerInfoDto::from(&info)),
            Err(e) => {
                self.emit(
                    "appdock://notice",
                    &NoticeDto::error_for_action(
                        "Could not start the phone connection service",
                        "Không thể khởi chạy dịch vụ kết nối điện thoại",
                        e,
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
                    &NoticeDto::error_for_action(
                        "Could not check connected devices",
                        "Không thể kiểm tra danh sách thiết bị đang kết nối",
                        e,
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

        let online_entries: Vec<&appdock_adb::AdbDeviceEntry> = entries
            .iter()
            .filter(|e| e.state == AdbDeviceState::Device)
            .collect();

        // Invalidate cached fingerprints for any disconnected serial OR any reconnected device
        // whose ADB `transport_id` changed (or when `transport_id` is absent).
        self.probed_device_cache
            .retain(|cached_serial, (cached_tid, _)| {
                online_entries.iter().any(|e| {
                    e.serial == *cached_serial
                        && e.transport_id.is_some()
                        && e.transport_id == *cached_tid
                })
            });

        let mut probed = Vec::new();
        for entry in online_entries {
            if entry.transport_id.is_some()
                && let Some((cached_tid, cached_fp)) = self.probed_device_cache.get(&entry.serial)
                && *cached_tid == entry.transport_id
            {
                probed.push(cached_fp.clone());
                continue;
            }
            match probe_device_fingerprint(self.transport.as_ref(), entry, CancellationToken::new())
                .await
            {
                Ok(fp) => {
                    if entry.transport_id.is_some() {
                        self.probed_device_cache.insert(
                            entry.serial.clone(),
                            (entry.transport_id.clone(), fp.clone()),
                        );
                    }
                    probed.push(fp);
                }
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
                self.last_packages.shrink_to_fit();
                self.cached_labels.clear();
                self.cached_labels.shrink_to_fit();
                self.icon_store.clear();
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

    pub(super) async fn cmd_select_device(&mut self, physical_serial: &str) {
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
                    &NoticeDto::error_for_action(
                        "Could not read user profiles on this device",
                        "Không thể đọc danh sách hồ sơ trên thiết bị",
                        e,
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

    pub(super) async fn cmd_select_user(&mut self, user_id: u32) {
        if self.selected_device.is_none() {
            return;
        }
        let view_gen = self.bump_view_generation();
        self.selected_user_id = Some(user_id);
        self.load_packages_for_current_view(view_gen, user_id).await;
        self.cmd_refresh_history();
    }

    pub(super) async fn load_packages_for_current_view(&mut self, view_gen: u64, user_id: u32) {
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
            probe_dynamic_protections_for_device(
                self.transport.as_ref(),
                &dev.transport_serial,
                user_id,
                dev.sdk_int,
                dev.is_tv_environment(),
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
                    &NoticeDto::error_for_action(
                        "Could not scan installed apps",
                        "Không thể quét danh sách ứng dụng",
                        e,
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
        if let Ok(db_visuals) = self.store.load_cached_visuals_for_device_scoped(
            &dev.physical_serial,
            Some(VISUAL_CACHE_LOCALE_TAG),
        ) {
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
                    if verify_cached_icon_png_file(&png_path) {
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
        let mut warmup_missing_label: Vec<(PackageId, String)> = Vec::new();
        let mut warmup_missing_icon_only: Vec<(PackageId, String)> = Vec::new();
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

            // Queue low-priority background warmup ONLY for Home Screen / User apps,
            // prioritizing apps missing a real cached label ahead of icon-only backfills
            // (still strictly bounded by MAX_BACKGROUND_WARMUP_ICONS = 80 and yielding to visible rows).
            if (pkg.has_launcher || pkg.origin == PackageOrigin::User)
                && !pkg.base_apk_path.is_empty()
            {
                let has_label = cached_lbl.is_some();
                let has_icon = hydrated_icon_pkgs.contains(pkg.package_id.as_str());
                if !has_label {
                    warmup_missing_label.push((pkg.package_id.clone(), pkg.base_apk_path.clone()));
                } else if !has_icon {
                    warmup_missing_icon_only
                        .push((pkg.package_id.clone(), pkg.base_apk_path.clone()));
                }
            }
        }
        let mut warmup_targets = warmup_missing_label;
        warmup_targets.extend(warmup_missing_icon_only);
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

        if !warmup_targets.is_empty() {
            warmup_targets.truncate(MAX_BACKGROUND_WARMUP_ICONS);
            self.spawn_background_icon_warmup(warmup_targets);
        }
    }

    pub(super) fn cmd_inspect_package(&self, package_id: PackageId) {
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
        let peer_details = self.cached_details.clone();
        let live_packages = self.last_packages.clone();
        let last_dynamic = self.last_dynamic.clone();
        let tame_level = self
            .store
            .get_tame_baseline(&dev.physical_serial, uid, package_id.as_str())
            .ok()
            .flatten()
            .map(|r| r.current_tame_level);
        let cls = self
            .classify
            .classify(&package_id, &dev, last_dynamic.as_ref());
        let catalog_hint = CatalogDependencyHint {
            needed_by: cls.needed_by,
            verified_source: matches!(
                cls.source,
                ClassificationSource::AppDockCatalog { .. }
                    | ClassificationSource::HardBlocklist
                    | ClassificationSource::DynamicProtection
            ),
        };
        let self_tx = self.self_tx.clone();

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
                    let deps = analyze_package_dependencies(
                        package_id.as_str(),
                        Some(&details),
                        &peer_details,
                        &live_packages,
                        last_dynamic.as_ref(),
                        Some(&catalog_hint),
                    );
                    if !cancel.is_cancelled()
                        && active_gen.load(Ordering::SeqCst) == view_gen
                        && let Ok(val) = serde_json::to_value(serde_json::json!({
                            "viewGen": view_gen,
                            "details": PackageDetailsDto::from_details_with_deps(
                                &details,
                                dev.sdk_int,
                                risk,
                                tame_level,
                                Some(deps),
                            ),
                        }))
                    {
                        let _ = self_tx.send(super::BackendCmd::CachePackageDetails {
                            view_gen,
                            package_id: package_id.as_str().to_string(),
                            details: Box::new(details),
                        });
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
}
