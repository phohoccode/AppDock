//! Read-only single-package deep inspection (`dumpsys package <pkg>` & `pm path`).
//!
//! Computes a deterministic `apk_paths_hash` (SHA-256 over sorted APK + split APK paths)
//! so metadata and icon caches invalidate cleanly on split-APK changes and app updates.

use crate::error::AndroidResult;
use crate::package_id::PackageId;
use appdock_adb::AdbTransport;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageDetails {
    pub package_id: PackageId,
    pub version_name: Option<String>,
    pub version_code: Option<i64>,
    pub min_sdk: Option<u32>,
    pub target_sdk: Option<u32>,
    pub first_install_time: Option<String>,
    pub last_update_time: Option<String>,
    pub installer_package: Option<String>,
    pub code_path: Option<String>,
    pub apk_paths: Vec<String>,
    pub apk_paths_hash: String,
    pub total_apk_size_bytes: Option<u64>,
    pub is_system_flag: bool,
    pub is_updated_system_flag: bool,
    pub user_installed: Option<bool>,
    pub user_enabled_state: Option<i32>,
    pub granted_permissions: Vec<String>,
}

/// Inspects a single validated `package_id` for `user_id` using 1 read-only round-trip
/// combining `pm path`, `dumpsys package`, and `stat` on all APK splits.
pub async fn inspect_package_details<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    package_id: &PackageId,
    user_id: u32,
    sdk_int: u32,
    cancel: CancellationToken,
) -> AndroidResult<PackageDetails> {
    let pkg = package_id.as_str();
    let user_flag = if sdk_int == 0 || sdk_int >= 21 {
        format!(" --user {user_id}")
    } else {
        String::new()
    };

    let cmd = format!(
        "echo ===PATHS===; pm path{user_flag} {pkg}; \
         echo ===DUMPSYS===; dumpsys package {pkg}"
    );
    let out = transport.shell(serial, &cmd, None, cancel.clone()).await?;
    let mut details = parse_inspect_output(package_id, user_id, &out.stdout);

    // Optional second lightweight stat for exact total size (base + all split APKs).
    let safe_paths: Vec<String> = details
        .apk_paths
        .iter()
        .filter(|p| {
            p.starts_with('/')
                && p.len() <= 512
                && p.bytes().all(|b| {
                    b.is_ascii_alphanumeric()
                        || matches!(b, b'/' | b'.' | b'_' | b'-' | b'+' | b'=' | b'~' | b'@')
                })
        })
        .map(|p| format!("'{p}'"))
        .collect();
    if !safe_paths.is_empty()
        && let Ok(st) = transport
            .shell(
                serial,
                &format!("stat -c '%s' {} 2>/dev/null", safe_paths.join(" ")),
                None,
                cancel,
            )
            .await
    {
        let mut sum = 0u64;
        let mut any = false;
        for line in st.stdout.lines() {
            if let Ok(v) = line.trim().parse::<u64>() {
                sum = sum.saturating_add(v);
                any = true;
            }
        }
        if any {
            details.total_apk_size_bytes = Some(sum);
        }
    }

    Ok(details)
}

fn parse_inspect_output(package_id: &PackageId, user_id: u32, raw: &str) -> PackageDetails {
    let mut paths = Vec::new();
    let mut dumpsys_body = String::new();
    let mut in_paths = false;
    let mut in_dumpsys = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed == "===PATHS===" {
            in_paths = true;
            in_dumpsys = false;
            continue;
        }
        if trimmed == "===DUMPSYS===" {
            in_paths = false;
            in_dumpsys = true;
            continue;
        }
        if in_paths {
            if let Some(p) = trimmed.strip_prefix("package:") {
                let cleaned = p.trim();
                if !cleaned.is_empty() {
                    paths.push(cleaned.to_string());
                }
            }
        } else if in_dumpsys {
            dumpsys_body.push_str(line);
            dumpsys_body.push('\n');
        }
    }

    parse_dumpsys_package(package_id, user_id, &dumpsys_body, paths)
}

/// Pure parser for `dumpsys package <pkg>` output across Android 9–16 and major OEMs.
pub fn parse_dumpsys_package(
    package_id: &PackageId,
    user_id: u32,
    dumpsys_raw: &str,
    mut apk_paths: Vec<String>,
) -> PackageDetails {
    apk_paths.sort();
    apk_paths.dedup();
    let apk_paths_hash = compute_apk_paths_hash(&apk_paths);

    let mut version_name = None;
    let mut version_code = None;
    let mut min_sdk = None;
    let mut target_sdk = None;
    let mut first_install_time = None;
    let mut last_update_time = None;
    let mut installer_package = None;
    let mut code_path = None;
    let mut is_system_flag = false;
    let mut is_updated_system_flag = false;
    let mut user_installed = None;
    let mut user_enabled_state = None;
    let mut granted_permissions = Vec::new();

    let user_prefix = format!("User {user_id}:");
    // Only inspect the active `Packages:` section (avoid picking up stale `Hidden system packages:`
    // version info for UpdatedSystem apps).
    let mut in_hidden_section = false;

    for line in dumpsys_raw.lines() {
        let t = line.trim();
        if t.starts_with("Hidden system packages:") {
            in_hidden_section = true;
            is_updated_system_flag = true;
            continue;
        }
        if in_hidden_section {
            continue;
        }

        if version_name.is_none()
            && let Some(v) = t.strip_prefix("versionName=")
        {
            version_name = Some(v.trim().to_string());
        } else if version_code.is_none() && t.starts_with("versionCode=") {
            // Example: `versionCode=154230 minSdk=26 targetSdk=34`
            for tok in t.split_whitespace() {
                if let Some(v) = tok.strip_prefix("versionCode=") {
                    version_code = v.parse::<i64>().ok();
                } else if let Some(v) = tok.strip_prefix("minSdk=") {
                    min_sdk = v.parse::<u32>().ok();
                } else if let Some(v) = tok.strip_prefix("targetSdk=") {
                    target_sdk = v.parse::<u32>().ok();
                }
            }
        } else if first_install_time.is_none()
            && let Some(v) = t.strip_prefix("firstInstallTime=")
        {
            first_install_time = Some(v.trim().to_string());
        } else if last_update_time.is_none()
            && let Some(v) = t.strip_prefix("lastUpdateTime=")
        {
            last_update_time = Some(v.trim().to_string());
        } else if installer_package.is_none()
            && let Some(v) = t.strip_prefix("installerPackageName=")
        {
            let val = v.trim();
            if val != "null" && !val.is_empty() {
                installer_package = Some(val.to_string());
            }
        } else if code_path.is_none()
            && let Some(v) = t.strip_prefix("codePath=")
        {
            code_path = Some(v.trim().to_string());
        } else if t.starts_with("pkgFlags=[") || t.starts_with("flags=[") {
            if t.contains("SYSTEM") {
                is_system_flag = true;
            }
            if t.contains("UPDATED_SYSTEM_APP") {
                is_updated_system_flag = true;
            }
        } else if t.starts_with(&user_prefix) {
            for tok in t.split_whitespace() {
                if let Some(v) = tok.strip_prefix("installed=") {
                    user_installed = Some(v == "true");
                } else if let Some(v) = tok.strip_prefix("enabled=") {
                    user_enabled_state = v.parse::<i32>().ok();
                }
            }
        } else if t.contains("granted=true")
            && let Some((perm, _)) = t.split_once(':')
        {
            let perm = perm.trim();
            if perm.contains('.') && !granted_permissions.iter().any(|p| p == perm) {
                granted_permissions.push(perm.to_string());
            }
        }
    }

    granted_permissions.sort();

    PackageDetails {
        package_id: package_id.clone(),
        version_name,
        version_code,
        min_sdk,
        target_sdk,
        first_install_time,
        last_update_time,
        installer_package,
        code_path,
        apk_paths,
        apk_paths_hash,
        total_apk_size_bytes: None,
        is_system_flag,
        is_updated_system_flag,
        user_installed,
        user_enabled_state,
        granted_permissions,
    }
}

/// Computes a hex SHA-256 digest over sorted APK paths (base + splits) for cache invalidation.
pub fn compute_apk_paths_hash(sorted_paths: &[String]) -> String {
    let mut hasher = Sha256::new();
    for p in sorted_paths {
        hasher.update(p.as_bytes());
        hasher.update(b"\n");
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dumpsys_package_and_hashes_split_apks() {
        let dumpsys = "\
Packages:
  Package [com.google.android.youtube] (abcdef):
    codePath=/data/app/~~123==/com.google.android.youtube-456==
    versionCode=1545321000 minSdk=26 targetSdk=34
    versionName=19.45.36
    pkgFlags=[ SYSTEM HAS_CODE ALLOW_CLEAR_USER_DATA UPDATED_SYSTEM_APP ALLOW_BACKUP ]
    firstInstallTime=2023-01-10 08:00:00
    lastUpdateTime=2026-10-01 12:34:56
    installerPackageName=com.android.vending
    User 0: ceDataInode=123 installed=true hidden=false suspended=false distractionFlags=0 stopped=false notLaunched=false enabled=0 instant=false virtual=false
      install permissions:
        android.permission.INTERNET: granted=true
        android.permission.CAMERA: granted=false
      runtime permissions:
        android.permission.POST_NOTIFICATIONS: granted=true, flags=[ USER_SET ]
Hidden system packages:
  Package [com.google.android.youtube] (old):
    versionCode=1500000000 minSdk=26 targetSdk=33
    versionName=18.01.00
";
        let pid = PackageId::parse("com.google.android.youtube").ok();
        let pid = pid.as_ref();
        assert!(pid.is_some());
        if let Some(pid) = pid {
            let paths1 = vec![
                "/data/app/yt/base.apk".to_string(),
                "/data/app/yt/split_config.arm64_v8a.apk".to_string(),
            ];
            let paths2 = vec![
                "/data/app/yt/base.apk".to_string(),
                "/data/app/yt/split_config.arm64_v8a.apk".to_string(),
                "/data/app/yt/split_config.vi.apk".to_string(),
            ];
            let d1 = parse_dumpsys_package(pid, 0, dumpsys, paths1);
            let d2 = parse_dumpsys_package(pid, 0, dumpsys, paths2);
            assert_eq!(d1.version_name.as_deref(), Some("19.45.36"));
            assert_eq!(d1.version_code, Some(1_545_321_000));
            assert_eq!(d1.min_sdk, Some(26));
            assert_eq!(d1.target_sdk, Some(34));
            assert!(d1.is_system_flag);
            assert!(d1.is_updated_system_flag);
            assert_eq!(d1.user_installed, Some(true));
            assert_eq!(d1.user_enabled_state, Some(0));
            assert_eq!(
                d1.granted_permissions,
                vec![
                    "android.permission.INTERNET".to_string(),
                    "android.permission.POST_NOTIFICATIONS".to_string(),
                ]
            );
            assert_ne!(d1.apk_paths_hash, d2.apk_paths_hash);
        }
    }
}
