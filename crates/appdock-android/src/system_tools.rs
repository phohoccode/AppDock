//! Read-only Android system diagnostics, live foreground/overlay inspection
//! (Popup Ad Culprit Finder), RAM process monitoring, screenshot capture, and
//! bounded per-package Logcat reading.
//!
//! All shell outputs are treated as untrusted and parsed with strict bounds.

use crate::error::{AndroidError, AndroidResult};
use crate::package_id::PackageId;
use appdock_adb::AdbTransport;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

const MAX_SCREENSHOT_BYTES: u64 = 20 * 1024 * 1024;
const MAX_LOGCAT_BYTES: usize = 256 * 1024;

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayWindowEntry {
    pub package_id: String,
    pub window_type: String,
    pub is_visible: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForegroundOverlayReport {
    pub focused_package: Option<String>,
    pub focused_activity: Option<String>,
    pub overlay_windows: Vec<OverlayWindowEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningProcessRam {
    pub package_id: String,
    pub pid: Option<u32>,
    pub pss_kb: u64,
    pub category: String,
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

/// Identifies the currently focused foreground app/activity AND all active
/// `TYPE_APPLICATION_OVERLAY` windows (Popup Ad Culprit Finder) in 1 read-only round-trip.
pub async fn probe_live_foreground_and_overlays<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    cancel: CancellationToken,
) -> AndroidResult<ForegroundOverlayReport> {
    let cmd = "\
echo ===ACT===; dumpsys activity activities 2>/dev/null | grep -E 'topResumedActivity|mResumedActivity|ResumedActivity' | head -n 12; \
echo ===WIN===; dumpsys window windows 2>/dev/null | grep -E 'Window #|mCurrentFocus|mFocusedApp|ty=APPLICATION_OVERLAY|ty=2038|mHasSurface=|isOnScreen=' | head -n 160";

    let out = transport
        .shell(serial, cmd, Some(Duration::from_secs(12)), cancel)
        .await?;
    Ok(parse_foreground_and_overlays(&out.stdout))
}

pub fn parse_foreground_and_overlays(raw: &str) -> ForegroundOverlayReport {
    let mut report = ForegroundOverlayReport::default();
    let mut in_win = false;

    let mut cur_pkg: Option<String> = None;
    let mut cur_is_overlay = false;
    let mut cur_visible = false;
    let mut seen_overlays: HashSet<String> = HashSet::new();

    let flush_win = |pkg: &mut Option<String>,
                     is_ov: &mut bool,
                     vis: &mut bool,
                     seen: &mut HashSet<String>,
                     out: &mut Vec<OverlayWindowEntry>| {
        if *is_ov
            && let Some(p) = pkg.take()
            && seen.insert(p.clone())
        {
            out.push(OverlayWindowEntry {
                package_id: p,
                window_type: "APPLICATION_OVERLAY".to_string(),
                is_visible: *vis,
            });
        }
        *pkg = None;
        *is_ov = false;
        *vis = false;
    };

    for line in raw.lines() {
        let t = line.trim().trim_end_matches('\r');
        if t == "===WIN===" {
            in_win = true;
            continue;
        }
        if t == "===ACT===" {
            in_win = false;
            continue;
        }

        if !in_win {
            // Look for `<pkg>/<activity>` in `topResumedActivity=ActivityRecord{... com.foo/.Main ...}`
            if report.focused_package.is_none()
                && let Some((pkg, act)) = extract_component_from_line(t)
            {
                report.focused_package = Some(pkg);
                report.focused_activity = Some(act);
            }
            continue;
        }

        if t.contains("mCurrentFocus=")
            && report.focused_package.is_none()
            && let Some((pkg, act)) = extract_component_from_line(t)
        {
            report.focused_package = Some(pkg);
            report.focused_activity = Some(act);
        }

        if t.starts_with("Window #") {
            flush_win(
                &mut cur_pkg,
                &mut cur_is_overlay,
                &mut cur_visible,
                &mut seen_overlays,
                &mut report.overlay_windows,
            );
            cur_pkg = extract_package_from_window_header(t);
        } else {
            if t.contains("ty=APPLICATION_OVERLAY") || t.contains("ty=2038") {
                cur_is_overlay = true;
            }
            if t.contains("isOnScreen=true") || t.contains("mHasSurface=true") {
                cur_visible = true;
            }
        }
    }

    flush_win(
        &mut cur_pkg,
        &mut cur_is_overlay,
        &mut cur_visible,
        &mut seen_overlays,
        &mut report.overlay_windows,
    );

    report
}

fn extract_component_from_line(line: &str) -> Option<(String, String)> {
    for tok in line.split(|c: char| c.is_whitespace() || matches!(c, '{' | '}' | '(' | ')')) {
        let Some((pkg, act)) = tok.split_once('/') else {
            continue;
        };
        if pkg.contains('.') && PackageId::parse(pkg).is_ok() && !act.is_empty() {
            return Some((pkg.to_string(), format!("{pkg}/{act}")));
        }
    }
    None
}

fn extract_package_from_window_header(line: &str) -> Option<String> {
    // e.g. `Window #3 Window{abc1234 u0 com.ad.app/com.ad.app.Popup}:` or `Window{abc u0 com.ad.app}:`
    for tok in line.split(|c: char| c.is_whitespace() || matches!(c, '{' | '}' | ':')) {
        let candidate = tok.split('/').next().unwrap_or(tok);
        if candidate.contains('.') && PackageId::parse(candidate).is_ok() {
            return Some(candidate.to_string());
        }
    }
    None
}

/// Probes live running Android app processes and their Total PSS RAM usage via `dumpsys meminfo`
/// (1 read-only round-trip, returns top 40 package processes sorted by RAM descending).
pub async fn probe_running_ram_processes<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    cancel: CancellationToken,
) -> AndroidResult<Vec<RunningProcessRam>> {
    // Do NOT truncate with `head -n`: on Android 12+ / OEM ROMs, `Total RSS by process:`
    // precedes `Total PSS by process:` by 500+ lines. Full summary output is ~50-100 KB.
    let out = transport
        .shell(
            serial,
            "dumpsys meminfo 2>/dev/null",
            Some(Duration::from_secs(20)),
            cancel,
        )
        .await?;
    Ok(parse_meminfo_processes(&out.stdout))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MeminfoSection {
    None,
    PssByProc,
    PssByOom,
    RssByProc,
    RssByOom,
}

pub fn parse_meminfo_processes(raw: &str) -> Vec<RunningProcessRam> {
    let mut section = MeminfoSection::None;
    let mut cur_oom_cat = "Running".to_string();
    let mut pss_cat_by_pkg: BTreeMap<String, String> = BTreeMap::new();
    let mut rss_cat_by_pkg: BTreeMap<String, String> = BTreeMap::new();
    let mut pss_by_pkg: BTreeMap<String, RunningProcessRam> = BTreeMap::new();
    let mut rss_by_pkg: BTreeMap<String, RunningProcessRam> = BTreeMap::new();

    for line in raw.lines() {
        let t = line.trim().trim_end_matches('\r');
        if t.starts_with("Total PSS by process:") {
            section = MeminfoSection::PssByProc;
            continue;
        }
        if t.starts_with("Total PSS by OOM adjustment:") {
            section = MeminfoSection::PssByOom;
            cur_oom_cat = "Running".to_string();
            continue;
        }
        if t.starts_with("Total RSS by process:") {
            section = MeminfoSection::RssByProc;
            continue;
        }
        if t.starts_with("Total RSS by OOM adjustment:") {
            section = MeminfoSection::RssByOom;
            cur_oom_cat = "Running".to_string();
            continue;
        }
        if t.starts_with("Total PSS by category:")
            || t.starts_with("Total RSS by category:")
            || t.starts_with("Total RAM:")
        {
            section = MeminfoSection::None;
            continue;
        }

        if matches!(section, MeminfoSection::PssByOom | MeminfoSection::RssByOom)
            && !t.contains("(pid")
            && let Some((_, cat)) = t.split_once(':')
        {
            let clean = cat.trim().trim_end_matches(':');
            if !clean.is_empty() && !clean.contains('.') {
                cur_oom_cat = clean.to_string();
                continue;
            }
        }

        if section == MeminfoSection::None {
            continue;
        }

        // Format: `142,350K: com.example.app (pid 12345 / activities)` or `142350 kB: com.example.app (pid 12345)`
        let Some((left, right)) = t.split_once(':') else {
            continue;
        };
        let pss_digits: String = left.chars().filter(char::is_ascii_digit).collect();
        let Ok(mem_kb) = pss_digits.parse::<u64>() else {
            continue;
        };
        if mem_kb == 0 {
            continue;
        }

        let right = right.trim();
        let proc_name = right.split_whitespace().next().unwrap_or("");
        let pkg_part = proc_name.split(':').next().unwrap_or(proc_name);
        if !pkg_part.contains('.') || PackageId::parse(pkg_part).is_err() {
            continue;
        }

        let pid = right
            .split("pid ")
            .nth(1)
            .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
            .and_then(|d| d.parse::<u32>().ok());

        match section {
            MeminfoSection::PssByOom => {
                pss_cat_by_pkg
                    .entry(pkg_part.to_string())
                    .or_insert_with(|| cur_oom_cat.clone());
            }
            MeminfoSection::RssByOom => {
                rss_cat_by_pkg
                    .entry(pkg_part.to_string())
                    .or_insert_with(|| cur_oom_cat.clone());
            }
            MeminfoSection::PssByProc => {
                let entry =
                    pss_by_pkg
                        .entry(pkg_part.to_string())
                        .or_insert_with(|| RunningProcessRam {
                            package_id: pkg_part.to_string(),
                            pid,
                            pss_kb: 0,
                            category: "Running".to_string(),
                        });
                entry.pss_kb = entry.pss_kb.saturating_add(mem_kb);
                if entry.pid.is_none() {
                    entry.pid = pid;
                }
            }
            MeminfoSection::RssByProc => {
                let entry =
                    rss_by_pkg
                        .entry(pkg_part.to_string())
                        .or_insert_with(|| RunningProcessRam {
                            package_id: pkg_part.to_string(),
                            pid,
                            pss_kb: 0,
                            category: "Running".to_string(),
                        });
                entry.pss_kb = entry.pss_kb.saturating_add(mem_kb);
                if entry.pid.is_none() {
                    entry.pid = pid;
                }
            }
            MeminfoSection::None => {}
        }
    }

    // Prefer exact PSS; fall back to RSS when a device/ROM omits the PSS section.
    let (chosen_procs, chosen_cats) = if pss_by_pkg.is_empty() {
        (rss_by_pkg, rss_cat_by_pkg)
    } else {
        (pss_by_pkg, pss_cat_by_pkg)
    };

    let mut list: Vec<RunningProcessRam> = chosen_procs
        .into_values()
        .map(|mut item| {
            if let Some(cat) = chosen_cats.get(&item.package_id) {
                item.category = cat.clone();
            }
            item
        })
        .collect();

    list.sort_by_key(|b| std::cmp::Reverse(b.pss_kb));
    list.truncate(40);
    list
}

/// Probes currently active Android background services via `dumpsys activity services`
/// in 1 lightweight read-only round-trip, returning the set of package IDs holding live services.
pub async fn probe_running_services<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    cancel: CancellationToken,
) -> AndroidResult<BTreeSet<String>> {
    let out = transport
        .shell(
            serial,
            "dumpsys activity services 2>/dev/null | grep -E 'ServiceRecord\\{' | head -n 220",
            Some(Duration::from_secs(12)),
            cancel,
        )
        .await?;
    Ok(parse_running_services_output(&out.stdout))
}

pub fn parse_running_services_output(raw: &str) -> BTreeSet<String> {
    let mut pkgs = BTreeSet::new();
    for line in raw.lines() {
        if !line.contains("ServiceRecord{") {
            continue;
        }
        if let Some((pkg, _)) = extract_component_from_line(line) {
            pkgs.insert(pkg);
        }
    }
    pkgs
}

/// Captures a PNG screenshot from the connected device cleanly via `/data/local/tmp` +
/// ADB SYNC RECV (avoids shell stdout binary corruption), validates PNG magic & size cap,
/// and removes the remote temporary file.
pub async fn capture_device_screenshot<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    dest_path: &Path,
    cancel: CancellationToken,
) -> AndroidResult<u64> {
    let remote = "/data/local/tmp/appdock_capture.png";
    let cap_out = transport
        .shell(
            serial,
            &format!("screencap -p {remote}"),
            Some(Duration::from_secs(15)),
            cancel.clone(),
        )
        .await?;
    if !cap_out.is_success() {
        return Err(AndroidError::Parse {
            context: "screencap".to_string(),
            detail: format!("{} {}", cap_out.stdout.trim(), cap_out.stderr.trim()),
        });
    }

    let stat = transport.sync_stat(serial, remote).await?;
    let size = stat.map_or(0, |s| s.size);
    if size == 0 || size > MAX_SCREENSHOT_BYTES {
        let _ = transport
            .shell(
                serial,
                &format!("rm -f {remote}"),
                Some(Duration::from_secs(5)),
                cancel,
            )
            .await;
        return Err(AndroidError::Parse {
            context: "screencap".to_string(),
            detail: format!("Screenshot size ({size} bytes) is empty or exceeds safety cap."),
        });
    }

    let recv_res = transport
        .sync_recv_file(serial, remote, dest_path, cancel.clone())
        .await;
    let _ = transport
        .shell(
            serial,
            &format!("rm -f {remote}"),
            Some(Duration::from_secs(5)),
            CancellationToken::new(),
        )
        .await;
    recv_res?;

    let header = std::fs::read(dest_path).map_err(|e| AndroidError::Parse {
        context: "screencap".to_string(),
        detail: format!("Failed reading saved screenshot: {e}"),
    })?;
    if header.len() < 8 || &header[..8] != b"\x89PNG\r\n\x1a\n" {
        let _ = std::fs::remove_file(dest_path);
        return Err(AndroidError::Parse {
            context: "screencap".to_string(),
            detail: "Captured screenshot is not a valid PNG image.".to_string(),
        });
    }

    Ok(header.len() as u64)
}

/// Reads bounded recent Logcat lines associated with `package_id` (read-only, capped to 256 KiB).
pub async fn read_package_logcat<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    package_id: &PackageId,
    max_lines: u32,
    cancel: CancellationToken,
) -> AndroidResult<String> {
    let capped = max_lines.clamp(20, 300);
    let pkg = package_id.as_str();
    let cmd = format!(
        "PID=$(pidof -s {pkg} 2>/dev/null); \
         if [ -n \"$PID\" ]; then echo ===PID===; logcat -d --pid=\"$PID\" -t {capped} -v time 2>/dev/null; \
         else echo ===ALL===; logcat -d -t 500 -v time 2>/dev/null; fi"
    );
    let out = transport
        .shell(serial, &cmd, Some(Duration::from_secs(12)), cancel)
        .await?;

    let mut pid_mode = false;
    let mut collected = String::new();
    let mut matched = 0usize;
    for line in out.stdout.lines() {
        let clean = line.trim_end_matches('\r');
        if clean == "===PID===" {
            pid_mode = true;
            continue;
        }
        if clean == "===ALL===" {
            pid_mode = false;
            continue;
        }
        if !pid_mode && !clean.contains(pkg) {
            continue;
        }
        if collected.len() + clean.len() + 1 > MAX_LOGCAT_BYTES {
            break;
        }
        collected.push_str(clean);
        collected.push('\n');
        matched += 1;
        if matched >= capped as usize {
            break;
        }
    }

    Ok(collected)
}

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
