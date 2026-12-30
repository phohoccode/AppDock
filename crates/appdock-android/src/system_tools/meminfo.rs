//! `dumpsys meminfo` RAM process breakdown and `dumpsys activity services` background service parsers.

use super::overlays::extract_component_from_line;
use crate::error::AndroidResult;
use crate::package_id::PackageId;
use appdock_adb::AdbTransport;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningProcessRam {
    pub package_id: String,
    pub pid: Option<u32>,
    pub pss_kb: u64,
    pub category: String,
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
