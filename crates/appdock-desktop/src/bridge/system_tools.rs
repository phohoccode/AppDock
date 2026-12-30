//! System diagnostics: Smart Lag Audit, Live Ad Trap, Device Health, Pop-up Culprit, Processes, Tweaks, Screenshot, Logcat, Storage & Risk Signals.

use super::DesktopActor;
use crate::dto::{
    AdTrapEventDto, AdTrapHitDto, DeviceLagAuditDto, LagAuditItemDto, NoticeDto, RiskSignalsDto,
    StorageOverviewDto, humanize_package_id, tier_str,
};
use appdock_android::{
    DeviceHealthSnapshot, ForegroundOverlayReport, PackageId, PackageInstallState, PackageOrigin,
    RunningProcessRam, capture_device_screenshot, probe_device_health, probe_device_risk_signals,
    probe_live_foreground_and_overlays, probe_running_ram_processes, probe_running_services,
    probe_storage_overview, read_package_logcat,
};
use appdock_classify::ClassificationTier;
use appdock_core::{
    MultiProfileAuditReport, OemAssistantReport, PostDebloatHealthReport, TvLauncherWizardReport,
    build_oem_advisories, build_tweak_preview, execute_tweak_plan, inspect_tv_launcher_wizard,
    run_multi_profile_audit, run_post_debloat_health_check,
};
use appdock_safety::{
    OperationTarget, SystemTweakAction, TweakPlanPreview, probe_dynamic_protections_for_device,
    validate_tweak_plan,
};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

impl DesktopActor {
    pub(super) async fn cmd_run_device_audit(&mut self) -> Result<DeviceLagAuditDto, String> {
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
            running_processes: procs,
        })
    }

    pub(super) fn cmd_start_live_ad_trap(&mut self, duration_secs: u32) -> Result<(), String> {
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

    pub(super) async fn cmd_probe_device_health(&mut self) -> Result<DeviceHealthSnapshot, String> {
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

    pub(super) async fn cmd_find_popup_ad_culprit(
        &mut self,
    ) -> Result<ForegroundOverlayReport, String> {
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

    pub(super) async fn cmd_load_running_processes(
        &mut self,
    ) -> Result<Vec<RunningProcessRam>, String> {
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

    pub(super) fn cmd_build_tweak_plan(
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

    pub(super) async fn cmd_execute_tweak_plan(&mut self, plan_id: &str) -> Result<(), String> {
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

    pub(super) async fn cmd_capture_device_screenshot(
        &mut self,
        dest_path: &Path,
    ) -> Result<u64, String> {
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

    pub(super) async fn cmd_read_package_logcat(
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

    pub(super) async fn cmd_load_storage_overview(&mut self) -> Result<StorageOverviewDto, String> {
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

    pub(super) async fn cmd_load_risk_signals(&mut self) -> Result<RiskSignalsDto, String> {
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

    pub(super) fn cmd_get_oem_assistant_report(&self) -> Result<OemAssistantReport, String> {
        let Some(dev) = self.selected_device.as_ref() else {
            return Err("Connect a device first.".into());
        };
        Ok(build_oem_advisories(
            dev,
            &self.last_packages,
            self.last_dynamic.as_ref(),
            &self.recent_error_notes,
        ))
    }

    pub(super) async fn cmd_run_post_debloat_health_check(
        &mut self,
    ) -> Result<PostDebloatHealthReport, String> {
        let (Some(dev), Some(uid)) = (self.selected_device.as_ref(), self.selected_user_id) else {
            return Err("Connect a device and profile first.".into());
        };
        run_post_debloat_health_check(
            self.transport.as_ref(),
            dev,
            uid,
            &self.last_packages,
            self.view_cancel.clone(),
        )
        .await
        .map_err(|e| format!("Health check failed: {e}"))
    }

    pub(super) async fn cmd_run_multi_profile_audit(
        &mut self,
    ) -> Result<MultiProfileAuditReport, String> {
        let (Some(dev), Some(uid)) = (self.selected_device.as_ref(), self.selected_user_id) else {
            return Err("Connect a device and profile first.".into());
        };
        run_multi_profile_audit(self.transport.as_ref(), dev, uid, self.view_cancel.clone())
            .await
            .map_err(|e| format!("Multi-profile audit failed: {e}"))
    }

    pub(super) async fn cmd_inspect_tv_launcher_wizard(
        &mut self,
    ) -> Result<TvLauncherWizardReport, String> {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return Err("Connect a device and profile first.".into());
        };
        let dynamic = probe_dynamic_protections_for_device(
            self.transport.as_ref(),
            &dev.transport_serial,
            uid,
            dev.sdk_int,
            dev.is_tv_environment(),
            self.view_cancel.clone(),
        )
        .await
        .map_err(|e| format!("TV protection probe failed: {e}"))?;
        self.last_dynamic = Some(dynamic.clone());
        inspect_tv_launcher_wizard(&dev, &dynamic, &self.last_packages).map_err(|e| e.to_string())
    }
}
