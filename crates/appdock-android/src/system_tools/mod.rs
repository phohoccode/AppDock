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
