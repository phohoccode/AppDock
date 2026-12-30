//! Read-only Android system diagnostic probes & parsers:
//! - Device Health Snapshot (batched single-shell battery, RAM, storage, DPI, Private DNS, animation scale)
//! - Live Foreground Activity & Pop-up Overlay Culprit Finder
//! - Running RAM Processes (`dumpsys meminfo`) & Active Background Services
//! - Screenshot capture & bounded package Logcat reader

mod capture;
mod health;
mod meminfo;
mod overlays;

pub use capture::{capture_device_screenshot, read_package_logcat};
pub use health::{DeviceHealthSnapshot, parse_device_health_output, probe_device_health};
pub use meminfo::{
    RunningProcessRam, parse_meminfo_processes, parse_running_services_output,
    probe_running_ram_processes, probe_running_services,
};
pub use overlays::{
    ForegroundOverlayReport, OverlayWindowEntry, parse_foreground_and_overlays,
    probe_live_foreground_and_overlays,
};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_device_health_batched_output() {
        let raw = "\
===BAT===
Current Battery Service state:
  status: 2
  health: 2
  level: 86
  voltage: 4215
  temperature: 335
===MEM===
MemTotal:        8192000 kB
MemFree:          400000 kB
MemAvailable:    3100000 kB
===DF===
Filesystem     1K-blocks     Used Available Use% Mounted on
/dev/block/dm  114000000 50000000  64000000  44% /data
===PROP===
PATCH=2026-10-05
ABI=arm64-v8a
HW=qcom
===WM===
Physical size: 1080x2400
Physical density: 480
Override density: 420
===SET===
DNS_MODE=hostname
DNS_HOST=dns.adguard-dns.com
ANIM_W=0.5
ANIM_T=0.5
ANIM_D=0.5
";
        let h = parse_device_health_output(raw);
        assert_eq!(h.battery_level, Some(86));
        assert_eq!(h.battery_temp_c, Some(33.5));
        assert_eq!(h.battery_voltage_mv, Some(4215));
        assert_eq!(h.battery_status.as_deref(), Some("Charging"));
        assert_eq!(h.battery_health.as_deref(), Some("Good"));
        assert_eq!(h.mem_total_kb, Some(8_192_000));
        assert_eq!(h.mem_available_kb, Some(3_100_000));
        assert_eq!(h.data_total_kb, Some(114_000_000));
        assert_eq!(h.data_free_kb, Some(64_000_000));
        assert_eq!(h.wm_physical_density, Some(480));
        assert_eq!(h.wm_override_density, Some(420));
        assert_eq!(h.private_dns_mode.as_deref(), Some("hostname"));
        assert_eq!(
            h.private_dns_specifier.as_deref(),
            Some("dns.adguard-dns.com")
        );
        assert_eq!(h.window_animation_scale, Some(0.5));
    }

    #[test]
    fn parses_extended_samsung_health_soc_display_os_and_security_fields() {
        let raw = "\
===BAT===
Current Battery Service state:
  AC powered: true
  USB powered: false
  Charge counter: 4344270
  status: 2
  health: 2
  level: 95
  voltage: 4328
  temperature: 357
  technology: Li-ion
  current now: 950
  battery FirstUseDate: [20230303]
  mSavedBatteryAsoc: [86]
  mSavedBatteryUsage: [92017]
[EventLogBuffer]
  level: 10
===MEM===
MemTotal:        7440000 kB
MemAvailable:    3560000 kB
===DF===
Filesystem     1K-blocks     Used Available Use% Mounted on
/dev/block/dm  109150000 27260000  81890000  25% /data
===PROP===
PATCH=2025-10-01
ABI=arm64-v8a
HW=qcom
SOC_MFG=QTI
SOC_MODEL=SM8450
PLATFORM=taro
CORES=8
BUILD_ID=BP2A.250605.031.A3.S908EXXUCGYJ1
CODENAME=b0q
ONEUI=80000
KERNEL=5.10.236-android12-9-31998796-abS908EXXUCGYJ1
UPTIME=7395.05 39774.79
VBOOT=green
CRYPTO=encrypted
TREBLE=true
AB_UPD=false
TZ=Asia/Ho_Chi_Minh
===NET===
16: wlan0: <BROADCAST,MULTICAST,UP,LOWER_UP> mtu 1500
    inet 192.168.2.119/24 brd 192.168.2.255 scope global dynamic wlan0
===WM===
Physical size: 1440x3088
Physical density: 600
===DISP===
  DisplayDeviceInfo{1440 x 3088, modeId 3, renderFrameRate 60.000004, supportedRefreshRates [120.00001, 96.00001, 60.000004]}
    mActiveRenderFrameRate=60.000004
===SET===
DNS_MODE=opportunistic
";
        let h = parse_device_health_output(raw);
        assert_eq!(h.battery_level, Some(95));
        assert_eq!(h.battery_plug_type.as_deref(), Some("AC"));
        assert_eq!(h.battery_technology.as_deref(), Some("Li-ion"));
        assert_eq!(h.battery_current_ma, Some(950));
        assert_eq!(h.battery_charge_counter_uah, Some(4_344_270));
        assert_eq!(h.battery_capacity_pct, Some(86));
        assert_eq!(h.battery_cycle_count, Some(920));
        assert_eq!(h.battery_first_use_date.as_deref(), Some("2023-03-03"));
        assert_eq!(h.soc_manufacturer.as_deref(), Some("QTI"));
        assert_eq!(h.soc_model.as_deref(), Some("SM8450"));
        assert_eq!(h.cpu_cores, Some(8));
        assert_eq!(h.oem_ui_version.as_deref(), Some("One UI 8.0"));
        assert_eq!(
            h.build_id.as_deref(),
            Some("BP2A.250605.031.A3.S908EXXUCGYJ1")
        );
        assert_eq!(h.device_codename.as_deref(), Some("b0q"));
        assert_eq!(h.uptime_secs, Some(7395));
        assert_eq!(h.verified_boot_state.as_deref(), Some("green"));
        assert_eq!(h.crypto_state.as_deref(), Some("encrypted"));
        assert_eq!(h.treble_enabled, Some(true));
        assert_eq!(h.ab_update, Some(false));
        assert_eq!(h.wifi_ip.as_deref(), Some("192.168.2.119"));
        assert_eq!(h.timezone.as_deref(), Some("Asia/Ho_Chi_Minh"));
        assert!((h.display_refresh_hz.unwrap() - 60.0).abs() < 0.01);
        assert!((h.display_max_refresh_hz.unwrap() - 120.0).abs() < 0.01);
    }

    #[test]
    fn parses_foreground_activity_and_popup_overlay_windows() {
        let raw = "\
===ACT===
  topResumedActivity=ActivityRecord{a1b2 u0 com.suspect.adapp/.FullScreenAdActivity t42}
===WIN===
  Window #1 Window{111 u0 com.android.systemui}:
    ty=STATUS_BAR
    isOnScreen=true
  Window #2 Window{222 u0 com.sneaky.overlay/com.sneaky.overlay.Banner}:
    ty=APPLICATION_OVERLAY
    mHasSurface=true isOnScreen=true
";
        let rep = parse_foreground_and_overlays(raw);
        assert_eq!(rep.focused_package.as_deref(), Some("com.suspect.adapp"));
        assert_eq!(rep.overlay_windows.len(), 1);
        assert_eq!(rep.overlay_windows[0].package_id, "com.sneaky.overlay");
        assert!(rep.overlay_windows[0].is_visible);
    }

    #[test]
    fn parses_meminfo_top_processes_sorted_descending() {
        let raw = "\
Total PSS by process:
    210,400K: com.chrome.browser (pid 4001 / activities)
     45,100K: com.example.chat (pid 4002)
     12,000K: surfaceflinger (pid 500)
Total PSS by OOM adjustment:
    210,400K: Foreground
        210,400K: com.chrome.browser (pid 4001 / activities)
     45,100K: Services
         45,100K: com.example.chat (pid 4002)
Total RAM: 8,000,000K
";
        let list = parse_meminfo_processes(raw);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].package_id, "com.chrome.browser");
        assert_eq!(list[0].pss_kb, 210_400);
        assert_eq!(list[0].category, "Foreground");
        assert_eq!(list[1].package_id, "com.example.chat");
        assert_eq!(list[1].category, "Services");
    }

    #[test]
    fn parses_android12_rss_then_pss_and_falls_back_to_rss_when_pss_absent() {
        // Android 12+ / ColorOS outputs Total RSS sections before Total PSS sections.
        let both = "\
Total RSS by process:
    416,388K: system (pid 1876)
    352,340K: com.google.android.gms (pid 18344)
Total RSS by OOM adjustment:
    352,340K: Persistent
        352,340K: com.google.android.gms (pid 18344)
Total RSS by category:
    500,000K: Native
Total PSS by process:
    142,086K: com.android.chrome (pid 16922)
     72,416K: com.google.android.gms (pid 18344)
Total PSS by OOM adjustment:
    142,086K: Foreground
        142,086K: com.android.chrome (pid 16922)
Total PSS by category:
    300,000K: Native
Total RAM: 7,731,480K
";
        let list = parse_meminfo_processes(both);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].package_id, "com.android.chrome");
        assert_eq!(list[0].pss_kb, 142_086);
        assert_eq!(list[0].category, "Foreground");
        assert_eq!(list[1].package_id, "com.google.android.gms");
        assert_eq!(list[1].pss_kb, 72_416);

        // RSS-only fallback when PSS section is omitted.
        let rss_only = "\
Total RSS by process:
    242,376K: com.android.chrome (pid 16922)
Total RSS by OOM adjustment:
    242,376K: Foreground
        242,376K: com.android.chrome (pid 16922)
";
        let fallback = parse_meminfo_processes(rss_only);
        assert_eq!(fallback.len(), 1);
        assert_eq!(fallback[0].package_id, "com.android.chrome");
        assert_eq!(fallback[0].pss_kb, 242_376);
        assert_eq!(fallback[0].category, "Foreground");
    }

    #[test]
    fn parses_running_services_counts_unique_packages() {
        let raw = "\
ACTIVITY MANAGER SERVICES (dumpsys activity services)
  User 0 active services:
  * ServiceRecord{a1 u0 com.facebook.system/.installer.AppInstallService}
    app=ProcessRecord{123 4001:com.facebook.system/u0a12}
  * ServiceRecord{a2 u0 com.facebook.system/.installer.SecondService}
    app=ProcessRecord{123 4001:com.facebook.system/u0a12}
  * ServiceRecord{b1 u0 com.example.chat/.PushService}
    app=ProcessRecord{456 4002:com.example.chat/u0a88}
";
        let set = parse_running_services_output(raw);
        assert!(set.contains("com.facebook.system"));
        assert!(set.contains("com.example.chat"));
        assert_eq!(set.len(), 2);
    }
}
