//! Batched Device Health probe and parser (battery, RAM, /data storage, DPI, Private DNS, animation scales).

use crate::error::AndroidResult;
use appdock_adb::AdbTransport;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceHealthSnapshot {
    pub battery_level: Option<u32>,
    pub battery_temp_c: Option<f32>,
    pub battery_voltage_mv: Option<u32>,
    pub battery_status: Option<String>,
    pub battery_health: Option<String>,
    pub battery_plug_type: Option<String>,
    pub battery_technology: Option<String>,
    pub battery_current_ma: Option<i32>,
    pub battery_charge_counter_uah: Option<u64>,
    pub battery_cycle_count: Option<u32>,
    pub battery_capacity_pct: Option<u32>,
    pub battery_first_use_date: Option<String>,
    pub mem_total_kb: Option<u64>,
    pub mem_available_kb: Option<u64>,
    pub data_total_kb: Option<u64>,
    pub data_free_kb: Option<u64>,
    pub security_patch: Option<String>,
    pub abi: Option<String>,
    pub hardware: Option<String>,
    pub soc_manufacturer: Option<String>,
    pub soc_model: Option<String>,
    pub cpu_cores: Option<u32>,
    pub wm_physical_size: Option<String>,
    pub wm_override_size: Option<String>,
    pub wm_physical_density: Option<u32>,
    pub wm_override_density: Option<u32>,
    pub display_refresh_hz: Option<f32>,
    pub display_max_refresh_hz: Option<f32>,
    pub oem_ui_version: Option<String>,
    pub build_id: Option<String>,
    pub device_codename: Option<String>,
    pub kernel_version: Option<String>,
    pub uptime_secs: Option<u64>,
    pub verified_boot_state: Option<String>,
    pub crypto_state: Option<String>,
    pub treble_enabled: Option<bool>,
    pub ab_update: Option<bool>,
    pub wifi_ip: Option<String>,
    pub timezone: Option<String>,
    pub private_dns_mode: Option<String>,
    pub private_dns_specifier: Option<String>,
    pub window_animation_scale: Option<f32>,
    pub transition_animation_scale: Option<f32>,
    pub animator_duration_scale: Option<f32>,
}

/// Probes battery, RAM, `/data` storage, hardware/SoC, display DPI/size/refresh rate,
/// OS/kernel/uptime, security/network metadata, Private DNS, and animation scales
/// in 1 batched read-only ADB round-trip.
pub async fn probe_device_health<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    cancel: CancellationToken,
) -> AndroidResult<DeviceHealthSnapshot> {
    let cmd = "\
echo ===BAT===; dumpsys battery 2>/dev/null; \
echo ===MEM===; head -n 6 /proc/meminfo 2>/dev/null; \
echo ===DF===; df -k /data 2>/dev/null; \
echo ===PROP===; \
echo PATCH=$(getprop ro.build.version.security_patch); \
echo ABI=$(getprop ro.product.cpu.abi); \
echo HW=$(getprop ro.hardware); \
echo SOC_MFG=$(getprop ro.soc.manufacturer); \
echo SOC_MODEL=$(getprop ro.soc.model); \
echo CHIPNAME=$(getprop ro.hardware.chipname); \
echo PLATFORM=$(getprop ro.board.platform); \
echo CORES=$(nproc 2>/dev/null); \
echo BUILD_ID=$(getprop ro.build.display.id); \
echo CODENAME=$(getprop ro.product.device); \
echo ONEUI=$(getprop ro.build.version.oneui); \
echo HYPEROS=$(getprop ro.mi.os.version.name); \
echo MIUI=$(getprop ro.miui.ui.version.name); \
echo OPLUS=$(getprop ro.build.version.oplusrom); \
echo VIVO_OS=$(getprop ro.vivo.os.build.display.id); \
echo KERNEL=$(uname -r 2>/dev/null); \
echo UPTIME=$(cat /proc/uptime 2>/dev/null); \
echo VBOOT=$(getprop ro.boot.verifiedbootstate); \
echo CRYPTO=$(getprop ro.crypto.state); \
echo TREBLE=$(getprop ro.treble.enabled); \
echo AB_UPD=$(getprop ro.build.ab_update); \
echo TZ=$(getprop persist.sys.timezone); \
echo ===NET===; ip -4 addr show wlan0 2>/dev/null | head -n 4; \
echo ===WM===; wm size 2>/dev/null; wm density 2>/dev/null; \
echo ===DISP===; dumpsys display 2>/dev/null | grep -E 'mActiveRenderFrameRate=|supportedRefreshRates|renderFrameRate' | head -n 4; \
echo ===SET===; \
echo DNS_MODE=$(settings get global private_dns_mode 2>/dev/null); \
echo DNS_HOST=$(settings get global private_dns_specifier 2>/dev/null); \
echo ANIM_W=$(settings get global window_animation_scale 2>/dev/null); \
echo ANIM_T=$(settings get global transition_animation_scale 2>/dev/null); \
echo ANIM_D=$(settings get global animator_duration_scale 2>/dev/null)";

    let out = transport
        .shell(serial, cmd, Some(Duration::from_secs(12)), cancel)
        .await?;
    Ok(parse_device_health_output(&out.stdout))
}

pub fn parse_device_health_output(raw: &str) -> DeviceHealthSnapshot {
    #[derive(Clone, Copy)]
    enum Sec {
        None,
        Bat,
        Mem,
        Df,
        Prop,
        Net,
        Wm,
        Disp,
        Set,
    }

    let mut snap = DeviceHealthSnapshot::default();
    let mut sec = Sec::None;
    let mut bat_in_log = false;
    let mut chipname_fallback: Option<String> = None;
    let mut platform_fallback: Option<String> = None;
    let mut oneui_raw: Option<String> = None;
    let mut hyperos_raw: Option<String> = None;
    let mut miui_raw: Option<String> = None;
    let mut oplus_raw: Option<String> = None;
    let mut vivo_raw: Option<String> = None;

    for line in raw.lines() {
        let t = line.trim().trim_end_matches('\r');
        match t {
            "===BAT===" => {
                sec = Sec::Bat;
                bat_in_log = false;
                continue;
            }
            "===MEM===" => {
                sec = Sec::Mem;
                continue;
            }
            "===DF===" => {
                sec = Sec::Df;
                continue;
            }
            "===PROP===" => {
                sec = Sec::Prop;
                continue;
            }
            "===NET===" => {
                sec = Sec::Net;
                continue;
            }
            "===WM===" => {
                sec = Sec::Wm;
                continue;
            }
            "===DISP===" => {
                sec = Sec::Disp;
                continue;
            }
            "===SET===" => {
                sec = Sec::Set;
                continue;
            }
            _ => {}
        }

        match sec {
            Sec::None => {}
            Sec::Bat => {
                if t.starts_with('[') && t.ends_with(']') && t.contains("LogBuffer") {
                    bat_in_log = true;
                    continue;
                }
                if bat_in_log {
                    continue;
                }
                if let Some((k, v)) = t.split_once(':') {
                    let key = k.trim().to_ascii_lowercase();
                    let val = v.trim();
                    match key.as_str() {
                        "ac powered" if val.eq_ignore_ascii_case("true") => {
                            snap.battery_plug_type = Some("AC".to_string());
                        }
                        "usb powered" if val.eq_ignore_ascii_case("true") => {
                            if snap.battery_plug_type.is_none() {
                                snap.battery_plug_type = Some("USB".to_string());
                            }
                        }
                        "wireless powered" if val.eq_ignore_ascii_case("true") => {
                            snap.battery_plug_type = Some("Wireless".to_string());
                        }
                        "dock powered" if val.eq_ignore_ascii_case("true") => {
                            if snap.battery_plug_type.is_none() {
                                snap.battery_plug_type = Some("Dock".to_string());
                            }
                        }
                        "level" => {
                            snap.battery_level = val.parse::<u32>().ok().filter(|&n| n <= 100);
                        }
                        "temperature" => {
                            if let Ok(tenths) = val.parse::<i32>() {
                                snap.battery_temp_c = Some(tenths as f32 / 10.0);
                            }
                        }
                        "voltage" => {
                            if let Ok(raw_v) = val.parse::<u32>() {
                                let mv = if raw_v > 100_000 { raw_v / 1000 } else { raw_v };
                                if (2000..=15_000).contains(&mv) {
                                    snap.battery_voltage_mv = Some(mv);
                                }
                            }
                        }
                        "status" => {
                            snap.battery_status = Some(match val {
                                "2" => "Charging".to_string(),
                                "3" => "Discharging".to_string(),
                                "4" => "Not charging".to_string(),
                                "5" => "Full".to_string(),
                                _ => val.to_string(),
                            });
                        }
                        "health" => {
                            snap.battery_health = Some(match val {
                                "2" => "Good".to_string(),
                                "3" => "Overheat".to_string(),
                                "4" => "Dead".to_string(),
                                "5" => "Over voltage".to_string(),
                                "7" => "Cold".to_string(),
                                _ => val.to_string(),
                            });
                        }
                        "technology" if !val.is_empty() => {
                            snap.battery_technology = Some(val.to_string());
                        }
                        "charge counter" => {
                            if let Ok(uah) = val.parse::<u64>()
                                && uah > 0
                            {
                                snap.battery_charge_counter_uah = Some(uah);
                            }
                        }
                        "current now" => {
                            if let Ok(raw_curr) = val.parse::<i64>() {
                                // Some kernels report microamps, others milliamps.
                                let ma = if raw_curr.abs() > 20_000 {
                                    raw_curr / 1000
                                } else {
                                    raw_curr
                                };
                                if let Ok(ma_i32) = i32::try_from(ma) {
                                    snap.battery_current_ma = Some(ma_i32);
                                }
                            }
                        }
                        "cycle count" => {
                            if let Ok(c) = strip_brackets(val).parse::<u32>()
                                && c > 0
                            {
                                snap.battery_cycle_count = Some(c);
                            }
                        }
                        "msavedbatteryusage" => {
                            // Samsung stores cumulative discharge cycles in hundredths (e.g. [92017] -> 920).
                            if snap.battery_cycle_count.is_none()
                                && let Ok(raw_usage) = strip_brackets(val).parse::<u32>()
                                && raw_usage >= 100
                            {
                                snap.battery_cycle_count = Some(raw_usage / 100);
                            }
                        }
                        "msavedbatteryasoc" => {
                            if let Ok(asoc) = strip_brackets(val).parse::<u32>()
                                && (1..=100).contains(&asoc)
                            {
                                snap.battery_capacity_pct = Some(asoc);
                            }
                        }
                        "battery firstusedate" => {
                            let clean = strip_brackets(val);
                            if let Some(iso) = format_yyyymmdd(clean) {
                                snap.battery_first_use_date = Some(iso);
                            }
                        }
                        _ => {}
                    }
                }
            }
            Sec::Mem => {
                if let Some(rest) = t.strip_prefix("MemTotal:") {
                    snap.mem_total_kb = rest.split_whitespace().next().and_then(|n| n.parse().ok());
                } else if let Some(rest) = t.strip_prefix("MemAvailable:") {
                    snap.mem_available_kb =
                        rest.split_whitespace().next().and_then(|n| n.parse().ok());
                }
            }
            Sec::Df => {
                if t.starts_with("Filesystem") || t.is_empty() {
                    continue;
                }
                let cols: Vec<&str> = t.split_whitespace().collect();
                // Standard toybox `df -k /data`: Filesystem 1K-blocks Used Available Use% Mounted
                if cols.len() >= 4
                    && let (Ok(total), Ok(avail)) = (cols[1].parse::<u64>(), cols[3].parse::<u64>())
                {
                    snap.data_total_kb = Some(total);
                    snap.data_free_kb = Some(avail);
                }
            }
            Sec::Prop => {
                if let Some((k, v)) = t.split_once('=') {
                    let val = v.trim();
                    if val.is_empty() {
                        continue;
                    }
                    match k {
                        "PATCH" => snap.security_patch = Some(val.to_string()),
                        "ABI" => snap.abi = Some(val.to_string()),
                        "HW" => snap.hardware = Some(val.to_string()),
                        "SOC_MFG" => snap.soc_manufacturer = Some(val.to_string()),
                        "SOC_MODEL" => snap.soc_model = Some(val.to_string()),
                        "CHIPNAME" => chipname_fallback = Some(val.to_string()),
                        "PLATFORM" => platform_fallback = Some(val.to_string()),
                        "CORES" => {
                            snap.cpu_cores =
                                val.parse::<u32>().ok().filter(|&c| (1..=256).contains(&c));
                        }
                        "BUILD_ID" => snap.build_id = Some(val.to_string()),
                        "CODENAME" => snap.device_codename = Some(val.to_string()),
                        "ONEUI" => oneui_raw = Some(val.to_string()),
                        "HYPEROS" => hyperos_raw = Some(val.to_string()),
                        "MIUI" => miui_raw = Some(val.to_string()),
                        "OPLUS" => oplus_raw = Some(val.to_string()),
                        "VIVO_OS" => vivo_raw = Some(val.to_string()),
                        "KERNEL" => snap.kernel_version = Some(val.to_string()),
                        "UPTIME" => {
                            snap.uptime_secs = val
                                .split_whitespace()
                                .next()
                                .and_then(|s| s.parse::<f64>().ok())
                                .filter(|v| v.is_finite() && *v >= 0.0)
                                .map(|v| v as u64);
                        }
                        "VBOOT" => snap.verified_boot_state = Some(val.to_ascii_lowercase()),
                        "CRYPTO" => snap.crypto_state = Some(val.to_ascii_lowercase()),
                        "TREBLE" => snap.treble_enabled = parse_bool_prop(val),
                        "AB_UPD" => snap.ab_update = parse_bool_prop(val),
                        "TZ" => snap.timezone = Some(val.to_string()),
                        _ => {}
                    }
                }
            }
            Sec::Net => {
                if snap.wifi_ip.is_none()
                    && let Some(idx) = t.find("inet ")
                {
                    let rest = &t[idx + 5..];
                    if let Some(cidr) = rest.split_whitespace().next() {
                        let ip = cidr.split('/').next().unwrap_or(cidr).trim();
                        if !ip.is_empty() && ip != "127.0.0.1" {
                            snap.wifi_ip = Some(ip.to_string());
                        }
                    }
                }
            }
            Sec::Wm => {
                if let Some(v) = t.strip_prefix("Physical size:") {
                    snap.wm_physical_size = Some(v.trim().to_string());
                } else if let Some(v) = t.strip_prefix("Override size:") {
                    snap.wm_override_size = Some(v.trim().to_string());
                } else if let Some(v) = t.strip_prefix("Physical density:") {
                    snap.wm_physical_density = v.trim().parse::<u32>().ok();
                } else if let Some(v) = t.strip_prefix("Override density:") {
                    snap.wm_override_density = v.trim().parse::<u32>().ok();
                }
            }
            Sec::Disp => {
                if snap.display_refresh_hz.is_none() {
                    if let Some(rest) = t.strip_prefix("mActiveRenderFrameRate=") {
                        snap.display_refresh_hz = parse_hz(rest);
                    } else if let Some(idx) = t.find("renderFrameRate ") {
                        let rest = &t[idx + "renderFrameRate ".len()..];
                        let token = rest.split([',', ' ', '}']).next().unwrap_or("");
                        snap.display_refresh_hz = parse_hz(token);
                    }
                }
                if let Some(idx) = t.find("supportedRefreshRates [") {
                    let rest = &t[idx + "supportedRefreshRates [".len()..];
                    if let Some(end) = rest.find(']') {
                        let max_hz = rest[..end]
                            .split(',')
                            .filter_map(|s| parse_hz(s.trim()))
                            .fold(0.0_f32, f32::max);
                        if max_hz > 0.0 {
                            snap.display_max_refresh_hz = Some(match snap.display_max_refresh_hz {
                                Some(prev) => prev.max(max_hz),
                                None => max_hz,
                            });
                        }
                    }
                }
            }
            Sec::Set => {
                if let Some(v) = t.strip_prefix("DNS_MODE=").map(str::trim)
                    && !v.is_empty()
                    && v != "null"
                {
                    snap.private_dns_mode = Some(v.to_string());
                } else if let Some(v) = t.strip_prefix("DNS_HOST=").map(str::trim)
                    && !v.is_empty()
                    && v != "null"
                {
                    snap.private_dns_specifier = Some(v.to_string());
                } else if let Some(v) = t.strip_prefix("ANIM_W=").map(str::trim) {
                    snap.window_animation_scale = parse_anim_scale(v);
                } else if let Some(v) = t.strip_prefix("ANIM_T=").map(str::trim) {
                    snap.transition_animation_scale = parse_anim_scale(v);
                } else if let Some(v) = t.strip_prefix("ANIM_D=").map(str::trim) {
                    snap.animator_duration_scale = parse_anim_scale(v);
                }
            }
        }
    }

    // Fallback SoC model when `ro.soc.model` is empty on older Android versions.
    if snap.soc_model.is_none() {
        snap.soc_model = chipname_fallback.or(platform_fallback);
    }

    // Resolve friendly OEM skin version (One UI, HyperOS, MIUI, ColorOS/OxygenOS, Funtouch/OriginOS).
    snap.oem_ui_version = resolve_oem_ui(
        oneui_raw.as_deref(),
        hyperos_raw.as_deref(),
        miui_raw.as_deref(),
        oplus_raw.as_deref(),
        vivo_raw.as_deref(),
    );

    snap
}

fn strip_brackets(val: &str) -> &str {
    val.trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim()
}

fn format_yyyymmdd(raw: &str) -> Option<String> {
    if raw.len() == 8 && raw.bytes().all(|b| b.is_ascii_digit()) {
        let y: u32 = raw[0..4].parse().ok()?;
        let m: u32 = raw[4..6].parse().ok()?;
        let d: u32 = raw[6..8].parse().ok()?;
        if (2010..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) {
            return Some(format!("{y:04}-{m:02}-{d:02}"));
        }
    }
    None
}

fn parse_bool_prop(val: &str) -> Option<bool> {
    match val.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => Some(true),
        "false" | "0" | "no" => Some(false),
        _ => None,
    }
}

fn parse_hz(raw: &str) -> Option<f32> {
    raw.trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && (1.0..=500.0).contains(v))
}

fn resolve_oem_ui(
    oneui: Option<&str>,
    hyperos: Option<&str>,
    miui: Option<&str>,
    oplus: Option<&str>,
    vivo: Option<&str>,
) -> Option<String> {
    if let Some(raw) = oneui
        && let Ok(code) = raw.parse::<u32>()
        && code >= 10_000
    {
        let major = code / 10_000;
        let minor = (code % 10_000) / 100;
        let patch = code % 100;
        return Some(if patch > 0 {
            format!("One UI {major}.{minor}.{patch}")
        } else {
            format!("One UI {major}.{minor}")
        });
    }
    if let Some(v) = hyperos {
        let clean = v.strip_prefix("OS").unwrap_or(v);
        return Some(format!("HyperOS {clean}"));
    }
    if let Some(v) = miui {
        return Some(if v.to_ascii_uppercase().starts_with("MIUI") {
            v.to_string()
        } else {
            format!("MIUI {v}")
        });
    }
    if let Some(v) = oplus {
        return Some(format!("OplusROM {v}"));
    }
    if let Some(v) = vivo {
        return Some(v.to_string());
    }
    None
}

fn parse_anim_scale(raw: &str) -> Option<f32> {
    if raw.is_empty() || raw.eq_ignore_ascii_case("null") {
        return Some(1.0);
    }
    raw.parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
}
