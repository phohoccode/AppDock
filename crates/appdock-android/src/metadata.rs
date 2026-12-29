//! Read-only batch storage breakdown (`dumpsys diskstats`) and global device privacy/risk
//! signal probes (`accessibility`, `notification_listeners`, `device_policy`).
//!
//! Never fabricates unmeasured sizes: `None` means the device did not report that metric.

use crate::error::AndroidResult;
use appdock_adb::AdbTransport;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use tokio_util::sync::CancellationToken;

/// Measured storage breakdown reported by Android `dumpsys diskstats`.
/// Strictly distinct from `base.apk` file size.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageStorageBytes {
    pub app_bytes: Option<u64>,
    pub data_bytes: Option<u64>,
    pub cache_bytes: Option<u64>,
}

impl PackageStorageBytes {
    pub fn total_bytes(&self) -> Option<u64> {
        match (self.app_bytes, self.data_bytes, self.cache_bytes) {
            (None, None, None) => None,
            (a, d, c) => Some(
                a.unwrap_or(0)
                    .saturating_add(d.unwrap_or(0))
                    .saturating_add(c.unwrap_or(0)),
            ),
        }
    }
}

/// Global read-only storage snapshot for a device.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageOverview {
    pub supported: bool,
    pub packages: HashMap<String, PackageStorageBytes>,
    pub data_free_kb: Option<u64>,
    pub data_total_kb: Option<u64>,
}

/// Global read-only privacy & risk signals across all enabled services on a device.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceRiskSignals {
    pub user_id: u32,
    pub accessibility_packages: HashSet<String>,
    pub notification_listener_packages: HashSet<String>,
    pub device_admin_packages: HashSet<String>,
}

/// Fetches measured App/Data/Cache sizes for all reported packages in 1 read-only round-trip.
pub async fn probe_storage_overview<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    cancel: CancellationToken,
) -> AndroidResult<StorageOverview> {
    let out = transport
        .shell(serial, "dumpsys diskstats", None, cancel)
        .await?;
    Ok(parse_diskstats(&out.stdout))
}

/// Pure parser for Android `dumpsys diskstats` JSON-array lines (`Package Names`, `App Sizes`,
/// `App Data Sizes`, `Cache Sizes`).
pub fn parse_diskstats(raw: &str) -> StorageOverview {
    let mut pkg_names: Vec<String> = Vec::new();
    let mut app_sizes: Vec<u64> = Vec::new();
    let mut data_sizes: Vec<u64> = Vec::new();
    let mut cache_sizes: Vec<u64> = Vec::new();
    let mut data_free_kb: Option<u64> = None;
    let mut data_total_kb: Option<u64> = None;

    for line in raw.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("Data-Free:") {
            // Example: "Data-Free: 46844788K / 111917024K total = 41% free"
            let parts: Vec<&str> = rest.split('/').collect();
            if let Some(free_s) = parts.first() {
                data_free_kb = parse_kb_token(free_s);
            }
            if let Some(total_s) = parts.get(1) {
                data_total_kb = parse_kb_token(total_s);
            }
        } else if let Some(arr) = t.strip_prefix("Package Names:") {
            pkg_names = parse_json_string_array(arr.trim());
        } else if let Some(arr) = t.strip_prefix("App Sizes:") {
            app_sizes = parse_json_u64_array(arr.trim());
        } else if let Some(arr) = t.strip_prefix("App Data Sizes:") {
            data_sizes = parse_json_u64_array(arr.trim());
        } else if let Some(arr) = t.strip_prefix("Cache Sizes:") {
            cache_sizes = parse_json_u64_array(arr.trim());
        }
    }

    if pkg_names.is_empty() {
        return StorageOverview {
            supported: false,
            packages: HashMap::new(),
            data_free_kb,
            data_total_kb,
        };
    }

    let mut packages = HashMap::with_capacity(pkg_names.len());
    for (idx, name) in pkg_names.into_iter().enumerate() {
        let app_bytes = app_sizes.get(idx).copied();
        let data_bytes = data_sizes.get(idx).copied();
        let cache_bytes = cache_sizes.get(idx).copied();
        if app_bytes.is_some() || data_bytes.is_some() || cache_bytes.is_some() {
            packages.insert(
                name,
                PackageStorageBytes {
                    app_bytes,
                    data_bytes,
                    cache_bytes,
                },
            );
        }
    }

    StorageOverview {
        supported: !packages.is_empty(),
        packages,
        data_free_kb,
        data_total_kb,
    }
}

fn parse_json_string_array(raw: &str) -> Vec<String> {
    let Some(inner) = raw.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        return Vec::new();
    };
    inner
        .split(',')
        .map(|s| s.trim().trim_matches('"').to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn parse_json_u64_array(raw: &str) -> Vec<u64> {
    let Some(inner) = raw.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        return Vec::new();
    };
    inner
        .split(',')
        .filter_map(|s| s.trim().parse::<u64>().ok())
        .collect()
}

fn parse_kb_token(raw: &str) -> Option<u64> {
    let digits: String = raw
        .trim()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse::<u64>().ok()
}

/// Fetches enabled Accessibility services, Notification Listeners, and Device Admins in
/// 1 read-only round-trip for a specific `user_id`.
pub async fn probe_device_risk_signals<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    user_id: u32,
    sdk_int: u32,
    cancel: CancellationToken,
) -> AndroidResult<DeviceRiskSignals> {
    let user_flag = if sdk_int == 0 || sdk_int >= 21 {
        format!(" --user {user_id}")
    } else {
        String::new()
    };
    let cmd = format!(
        "echo ===A11Y===; settings get secure{user_flag} enabled_accessibility_services 2>/dev/null; \
         echo ===NOTIF===; settings get secure{user_flag} enabled_notification_listeners 2>/dev/null; \
         echo ===ADMIN===; dumpsys device_policy 2>/dev/null"
    );
    let out = transport.shell(serial, &cmd, None, cancel).await?;
    Ok(parse_device_risk_signals(user_id, &out.stdout))
}

pub fn parse_device_risk_signals(user_id: u32, raw: &str) -> DeviceRiskSignals {
    #[derive(Clone, Copy)]
    enum Sec {
        None,
        A11y,
        Notif,
        Admin,
    }

    let mut sec = Sec::None;
    let mut signals = DeviceRiskSignals {
        user_id,
        ..DeviceRiskSignals::default()
    };

    for line in raw.lines() {
        let t = line.trim();
        match t {
            "===A11Y===" => {
                sec = Sec::A11y;
                continue;
            }
            "===NOTIF===" => {
                sec = Sec::Notif;
                continue;
            }
            "===ADMIN===" => {
                sec = Sec::Admin;
                continue;
            }
            _ => {}
        }

        match sec {
            Sec::None => {}
            Sec::A11y => {
                extract_component_packages(t, &mut signals.accessibility_packages);
            }
            Sec::Notif => {
                extract_component_packages(t, &mut signals.notification_listener_packages);
            }
            Sec::Admin => {
                if (t.contains("AdminInfo{") || t.contains("ComponentInfo{"))
                    && let Some(start) = t.find("ComponentInfo{")
                {
                    let sub = &t[start + "ComponentInfo{".len()..];
                    if let Some((pkg, _)) = sub.split_once('/') {
                        let clean = pkg.trim();
                        if !clean.is_empty() && clean.contains('.') {
                            signals.device_admin_packages.insert(clean.to_string());
                        }
                    }
                }
            }
        }
    }

    signals
}

fn extract_component_packages(line: &str, out: &mut HashSet<String>) {
    if line.is_empty() || line.eq_ignore_ascii_case("null") {
        return;
    }
    for entry in line.split(':') {
        let trimmed = entry.trim();
        if let Some((pkg, _cls)) = trimmed.split_once('/') {
            let clean = pkg.trim();
            if !clean.is_empty() && clean.contains('.') {
                out.insert(clean.to_string());
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_diskstats_storage_breakdown_accurately() {
        let sample = "\
Latency: 1ms [512B Data Write]
Data-Free: 46844788K / 111917024K total = 41% free
Package Names: [\"com.example.alpha\",\"com.example.beta\"]
App Sizes: [1048576,2097152]
App Data Sizes: [524288,1048576]
Cache Sizes: [65536,131072]
";
        let ov = parse_diskstats(sample);
        assert!(ov.supported);
        assert_eq!(ov.data_free_kb, Some(46_844_788));
        assert_eq!(ov.data_total_kb, Some(111_917_024));
        let a = ov.packages.get("com.example.alpha").unwrap();
        assert_eq!(a.app_bytes, Some(1_048_576));
        assert_eq!(a.data_bytes, Some(524_288));
        assert_eq!(a.cache_bytes, Some(65_536));
        assert_eq!(a.total_bytes(), Some(1_048_576 + 524_288 + 65_536));
    }

    #[test]
    fn diskstats_marks_unsupported_when_arrays_missing() {
        let ov = parse_diskstats("Latency: 2ms\nData-Free: 100K / 200K total");
        assert!(!ov.supported);
        assert!(ov.packages.is_empty());
    }

    #[test]
    fn parses_global_risk_signals_safely() {
        let sample = "\
===A11Y===
com.suspicious.overlay/com.suspicious.A11yService:com.tool.helper/.Svc
===NOTIF===
com.google.android.projection.gearhead/.Listener
===ADMIN===
  admin=ComponentInfo{com.corp.mdm/com.corp.mdm.AdminReceiver}
";
        let sig = parse_device_risk_signals(0, sample);
        assert!(
            sig.accessibility_packages
                .contains("com.suspicious.overlay")
        );
        assert!(sig.accessibility_packages.contains("com.tool.helper"));
        assert!(
            sig.notification_listener_packages
                .contains("com.google.android.projection.gearhead")
        );
        assert!(sig.device_admin_packages.contains("com.corp.mdm"));
    }
}
