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
    pub mem_total_kb: Option<u64>,
    pub mem_available_kb: Option<u64>,
    pub data_total_kb: Option<u64>,
    pub data_free_kb: Option<u64>,
    pub security_patch: Option<String>,
    pub abi: Option<String>,
    pub hardware: Option<String>,
    pub wm_physical_size: Option<String>,
    pub wm_override_size: Option<String>,
    pub wm_physical_density: Option<u32>,
    pub wm_override_density: Option<u32>,
    pub private_dns_mode: Option<String>,
    pub private_dns_specifier: Option<String>,
    pub window_animation_scale: Option<f32>,
    pub transition_animation_scale: Option<f32>,
    pub animator_duration_scale: Option<f32>,
}

/// Probes battery, RAM, `/data` storage, display DPI/size, Private DNS, and animation scales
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
echo ===WM===; wm size 2>/dev/null; wm density 2>/dev/null; \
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
        Wm,
        Set,
    }

    let mut snap = DeviceHealthSnapshot::default();
    let mut sec = Sec::None;

    for line in raw.lines() {
        let t = line.trim().trim_end_matches('\r');
        match t {
            "===BAT===" => {
                sec = Sec::Bat;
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
            "===WM===" => {
                sec = Sec::Wm;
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
                if let Some((k, v)) = t.split_once(':') {
                    let key = k.trim().to_ascii_lowercase();
                    let val = v.trim();
                    match key.as_str() {
                        "level" => {
                            snap.battery_level = val.parse::<u32>().ok().filter(|&n| n <= 100);
                        }
                        "temperature" => {
                            if let Ok(tenths) = val.parse::<i32>() {
                                snap.battery_temp_c = Some(tenths as f32 / 10.0);
                            }
                        }
                        "voltage" => {
                            if let Ok(raw) = val.parse::<u32>() {
                                let mv = if raw > 100_000 { raw / 1000 } else { raw };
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
                if let Some(v) = t.strip_prefix("PATCH=").map(str::trim)
                    && !v.is_empty()
                {
                    snap.security_patch = Some(v.to_string());
                } else if let Some(v) = t.strip_prefix("ABI=").map(str::trim)
                    && !v.is_empty()
                {
                    snap.abi = Some(v.to_string());
                } else if let Some(v) = t.strip_prefix("HW=").map(str::trim)
                    && !v.is_empty()
                {
                    snap.hardware = Some(v.to_string());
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

    snap
}

fn parse_anim_scale(raw: &str) -> Option<f32> {
    if raw.is_empty() || raw.eq_ignore_ascii_case("null") {
        return Some(1.0);
    }
    raw.parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
}
