//! Read-only Android package scanner and 5-state classification engine.
//!
//! Classifies every package for a specific `(device, user_id)` into:
//! - Origin: `User`, `System`, `UpdatedSystem`
//! - Install state: `Enabled`, `Disabled`, `UninstalledForUser`
//!
//! Explicitly reports actual ADB round-trip counts and elapsed time; never claims
//! that full deep metadata (icons/permissions/labels) comes from a single round-trip.

use crate::error::{AndroidError, AndroidResult};
use crate::package_id::PackageId;
use appdock_adb::AdbTransport;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Instant;
use tokio_util::sync::CancellationToken;
use tracing::warn;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PackageOrigin {
    User,
    System,
    UpdatedSystem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PackageInstallState {
    Enabled,
    Disabled,
    UninstalledForUser,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScannedPackage {
    pub package_id: PackageId,
    pub origin: PackageOrigin,
    pub state: PackageInstallState,
    pub base_apk_path: String,
    pub apk_size_bytes: Option<u64>,
    #[serde(default)]
    pub has_launcher: bool,
    #[serde(default)]
    pub has_leanback_launcher: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageStateCounts {
    pub total: usize,
    pub user: usize,
    pub system: usize,
    pub updated_system: usize,
    pub enabled: usize,
    pub disabled: usize,
    pub uninstalled_for_user: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageScanReport {
    pub transport_serial: String,
    pub user_id: u32,
    pub packages: Vec<ScannedPackage>,
    pub counts: PackageStateCounts,
    pub round_trips: u32,
    pub elapsed_ms: u64,
    pub warnings: Vec<String>,
}

/// Scans all packages belonging to `user_id` on `serial` (read-only).
///
/// - Pass 1 (1 round-trip): collects `-f -u`, `-3 -u`, installed, `-d`, `-s -u`
///   to classify `User`, `System`, `UpdatedSystem`, `Disabled`, `UninstalledForUser`.
/// - Optional Pass 2 (`include_base_apk_sizes = true`): batches `stat -c '%s %n'`
///   in chunks to measure `base.apk` file sizes (adds `ceil(N / 80)` round-trips).
pub async fn scan_packages_for_user<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    user_id: u32,
    sdk_int: u32,
    include_base_apk_sizes: bool,
    cancel: CancellationToken,
) -> AndroidResult<PackageScanReport> {
    let started = Instant::now();
    let user_flag = if sdk_int == 0 || sdk_int >= 21 {
        format!(" --user {user_id}")
    } else {
        String::new()
    };

    let scan_cmd = format!(
        "echo ===ALL_U===; pm list packages -f -u{user_flag}; \
         echo ===USER3===; pm list packages -3 -u{user_flag}; \
         echo ===INST===; pm list packages{user_flag}; \
         echo ===DIS===; pm list packages -d{user_flag}; \
         echo ===SYS===; pm list packages -s -u{user_flag}; \
         echo ===LAUNCHER===; cmd package query-activities{user_flag} -a android.intent.action.MAIN -c android.intent.category.LAUNCHER 2>/dev/null; \
         echo ===LEANBACK===; cmd package query-activities{user_flag} -a android.intent.action.MAIN -c android.intent.category.LEANBACK_LAUNCHER 2>/dev/null"
    );

    let out = transport
        .shell(serial, &scan_cmd, None, cancel.clone())
        .await?;
    let mut round_trips = 1u32;

    if out.stdout.contains("SecurityException")
        || out.stderr.contains("SecurityException")
        || out.stdout.contains("is not running")
    {
        return Err(AndroidError::UserInaccessible {
            serial: serial.to_string(),
            user_id,
            detail: if out.stderr.is_empty() {
                out.stdout.trim().to_string()
            } else {
                out.stderr.trim().to_string()
            },
        });
    }

    let (mut packages, mut warnings) = parse_package_scan_output(&out.stdout);

    if include_base_apk_sizes && !packages.is_empty() {
        let mut size_map: HashMap<String, u64> = HashMap::new();
        // Only stat paths with safe characters (no quotes/shell metacharacters).
        let safe_paths: Vec<String> = packages
            .iter()
            .filter(|p| is_safe_apk_path(&p.base_apk_path))
            .map(|p| p.base_apk_path.clone())
            .collect();

        for chunk in safe_paths.chunks(80) {
            if cancel.is_cancelled() {
                break;
            }
            let quoted: Vec<String> = chunk.iter().map(|p| format!("'{p}'")).collect();
            let stat_cmd = format!("stat -c '%s %n' {} 2>/dev/null", quoted.join(" "));
            match transport
                .shell(serial, &stat_cmd, None, cancel.clone())
                .await
            {
                Ok(stat_out) => {
                    round_trips += 1;
                    parse_stat_sizes(&stat_out.stdout, &mut size_map);
                }
                Err(e) => {
                    warnings.push(format!("APK size stat chunk failed: {e}"));
                    break;
                }
            }
        }

        for pkg in &mut packages {
            if let Some(&sz) = size_map.get(&pkg.base_apk_path) {
                pkg.apk_size_bytes = Some(sz);
            }
        }
    }

    let counts = compute_counts(&packages);
    Ok(PackageScanReport {
        transport_serial: serial.to_string(),
        user_id,
        packages,
        counts,
        round_trips,
        elapsed_ms: started.elapsed().as_millis() as u64,
        warnings,
    })
}

/// Membership flags observed from `pm list packages` sub-queries for a single package.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct PackageListMembership {
    pub in_user3: bool,
    pub in_system: bool,
    pub in_installed: bool,
    pub in_disabled: bool,
}

/// Pure deterministic classification of a single package's origin and install state.
pub fn classify_package(
    base_apk_path: &str,
    m: PackageListMembership,
) -> (PackageOrigin, PackageInstallState) {
    let is_data_app = base_apk_path.starts_with("/data/app");
    let origin = if m.in_system {
        if is_data_app {
            PackageOrigin::UpdatedSystem
        } else {
            PackageOrigin::System
        }
    } else if m.in_user3 || is_data_app {
        PackageOrigin::User
    } else {
        // Fallback when `-s` wasn't populated (e.g. APEX/overlay/system partition path).
        PackageOrigin::System
    };

    let state = if !m.in_installed {
        PackageInstallState::UninstalledForUser
    } else if m.in_disabled {
        PackageInstallState::Disabled
    } else {
        PackageInstallState::Enabled
    };

    (origin, state)
}

/// Parses the multi-section stdout produced by [`scan_packages_for_user`].
pub fn parse_package_scan_output(raw: &str) -> (Vec<ScannedPackage>, Vec<String>) {
    #[derive(Clone, Copy)]
    enum Section {
        None,
        AllU,
        User3,
        Inst,
        Dis,
        Sys,
        Launcher,
        Leanback,
    }

    let mut section = Section::None;
    let mut all_paths: BTreeMap<PackageId, String> = BTreeMap::new();
    let mut user3_set: HashSet<String> = HashSet::new();
    let mut inst_set: HashSet<String> = HashSet::new();
    let mut dis_set: HashSet<String> = HashSet::new();
    let mut sys_set: HashSet<String> = HashSet::new();
    let mut launcher_set: HashSet<String> = HashSet::new();
    let mut leanback_set: HashSet<String> = HashSet::new();
    let mut skipped_nonstandard = 0usize;

    for line in raw.lines() {
        let trimmed = line.trim().trim_end_matches('\r');
        match trimmed {
            "===ALL_U===" => {
                section = Section::AllU;
                continue;
            }
            "===USER3===" => {
                section = Section::User3;
                continue;
            }
            "===INST===" => {
                section = Section::Inst;
                continue;
            }
            "===DIS===" => {
                section = Section::Dis;
                continue;
            }
            "===SYS===" => {
                section = Section::Sys;
                continue;
            }
            "===LAUNCHER===" => {
                section = Section::Launcher;
                continue;
            }
            "===LEANBACK===" => {
                section = Section::Leanback;
                continue;
            }
            _ => {}
        }

        if matches!(section, Section::Launcher | Section::Leanback) {
            if let Some(pkg_name) = trimmed.strip_prefix("packageName=") {
                let clean = pkg_name.trim();
                if !clean.is_empty() {
                    if matches!(section, Section::Launcher) {
                        launcher_set.insert(clean.to_string());
                    } else {
                        leanback_set.insert(clean.to_string());
                    }
                }
            }
            continue;
        }

        let Some(body) = trimmed.strip_prefix("package:") else {
            continue;
        };

        match section {
            Section::None | Section::Launcher | Section::Leanback => {}
            Section::AllU => {
                // Format: `/path/to/base.apk=com.example.pkg` (path itself may contain `=`).
                if let Some((apk_path, pkg_name)) = body.rsplit_once('=') {
                    if let Ok(pid) = PackageId::parse(pkg_name.trim()) {
                        all_paths.insert(pid, apk_path.trim().to_string());
                    } else {
                        skipped_nonstandard += 1;
                        warn!(raw_pkg = pkg_name, "Skipping nonstandard package name");
                    }
                }
            }
            Section::User3 => {
                user3_set.insert(body.trim().to_string());
            }
            Section::Inst => {
                inst_set.insert(body.trim().to_string());
            }
            Section::Dis => {
                dis_set.insert(body.trim().to_string());
            }
            Section::Sys => {
                sys_set.insert(body.trim().to_string());
            }
        }
    }

    let mut warnings = Vec::new();
    if skipped_nonstandard > 0 {
        warnings.push(format!(
            "Skipped {skipped_nonstandard} nonstandard package identifier(s) during scan"
        ));
    }

    let packages: Vec<ScannedPackage> = all_paths
        .into_iter()
        .map(|(package_id, base_apk_path)| {
            let name = package_id.as_str();
            let has_leanback_launcher = leanback_set.contains(name);
            let has_launcher = launcher_set.contains(name) || has_leanback_launcher;
            let (origin, state) = classify_package(
                &base_apk_path,
                PackageListMembership {
                    in_user3: user3_set.contains(name),
                    in_system: sys_set.contains(name),
                    in_installed: inst_set.contains(name),
                    in_disabled: dis_set.contains(name),
                },
            );
            ScannedPackage {
                package_id,
                origin,
                state,
                base_apk_path,
                apk_size_bytes: None,
                has_launcher,
                has_leanback_launcher,
            }
        })
        .collect();

    (packages, warnings)
}

fn parse_stat_sizes(raw: &str, out: &mut HashMap<String, u64>) {
    for line in raw.lines() {
        let trimmed = line.trim();
        let Some((size_str, path)) = trimmed.split_once(' ') else {
            continue;
        };
        if let Ok(sz) = size_str.parse::<u64>() {
            out.insert(path.trim().to_string(), sz);
        }
    }
}

fn is_safe_apk_path(path: &str) -> bool {
    !path.is_empty()
        && path.starts_with('/')
        && path.len() <= 512
        && path.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(b, b'/' | b'.' | b'_' | b'-' | b'+' | b'=' | b'~' | b'@')
        })
}

fn compute_counts(packages: &[ScannedPackage]) -> PackageStateCounts {
    let mut c = PackageStateCounts {
        total: packages.len(),
        ..PackageStateCounts::default()
    };
    for p in packages {
        match p.origin {
            PackageOrigin::User => c.user += 1,
            PackageOrigin::System => c.system += 1,
            PackageOrigin::UpdatedSystem => c.updated_system += 1,
        }
        match p.state {
            PackageInstallState::Enabled => c.enabled += 1,
            PackageInstallState::Disabled => c.disabled += 1,
            PackageInstallState::UninstalledForUser => c.uninstalled_for_user += 1,
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_all_five_package_categories_accurately() {
        let sample = "\
===ALL_U===
package:/data/app/~~abc==/com.user.app-xyz==/base.apk=com.user.app
package:/system/priv-app/SystemUI/SystemUI.apk=com.android.systemui
package:/data/app/~~def==/com.google.android.youtube-123==/base.apk=com.google.android.youtube
package:/product/app/BloatDisabled/BloatDisabled.apk=com.oem.disabled
package:/system/app/BloatRemoved/BloatRemoved.apk=com.oem.removed
package:/system/app/Bad/Bad.apk=not a valid pkg
===USER3===
package:com.user.app
===INST===
package:com.user.app
package:com.android.systemui
package:com.google.android.youtube
package:com.oem.disabled
===DIS===
package:com.oem.disabled
===SYS===
package:com.android.systemui
package:com.google.android.youtube
package:com.oem.disabled
package:com.oem.removed
===LAUNCHER===
  Activity #0:
    packageName=com.user.app
    name=com.user.app.MainActivity
  Activity #1:
    packageName=com.google.android.youtube
";

        let (pkgs, warnings) = parse_package_scan_output(sample);
        assert_eq!(pkgs.len(), 5);
        assert_eq!(warnings.len(), 1);

        let by_id: HashMap<&str, &ScannedPackage> =
            pkgs.iter().map(|p| (p.package_id.as_str(), p)).collect();

        assert_eq!(by_id["com.user.app"].origin, PackageOrigin::User);
        assert_eq!(by_id["com.user.app"].state, PackageInstallState::Enabled);
        assert!(by_id["com.user.app"].has_launcher);

        assert_eq!(by_id["com.android.systemui"].origin, PackageOrigin::System);
        assert_eq!(
            by_id["com.android.systemui"].state,
            PackageInstallState::Enabled
        );
        assert!(!by_id["com.android.systemui"].has_launcher);

        assert_eq!(
            by_id["com.google.android.youtube"].origin,
            PackageOrigin::UpdatedSystem
        );
        assert_eq!(
            by_id["com.google.android.youtube"].state,
            PackageInstallState::Enabled
        );
        assert!(by_id["com.google.android.youtube"].has_launcher);

        assert_eq!(by_id["com.oem.disabled"].origin, PackageOrigin::System);
        assert_eq!(
            by_id["com.oem.disabled"].state,
            PackageInstallState::Disabled
        );

        assert_eq!(by_id["com.oem.removed"].origin, PackageOrigin::System);
        assert_eq!(
            by_id["com.oem.removed"].state,
            PackageInstallState::UninstalledForUser
        );
    }

    #[test]
    fn deduplicates_standard_and_leanback_launchers_and_preserves_non_launcher_apps() {
        let sample = "\
===ALL_U===
package:/data/app/com.netflix.ninja/base.apk=com.netflix.ninja
package:/data/app/com.both.app/base.apk=com.both.app
package:/data/app/com.phone.only/base.apk=com.phone.only
package:/system/priv-app/TvRemote/TvRemote.apk=com.google.android.tv.remote.service
===USER3===
package:com.netflix.ninja
package:com.both.app
package:com.phone.only
===INST===
package:com.netflix.ninja
package:com.both.app
package:com.phone.only
package:com.google.android.tv.remote.service
===DIS===
===SYS===
package:com.google.android.tv.remote.service
===LAUNCHER===
  Activity #0:
    packageName=com.both.app
  Activity #1:
    packageName=com.phone.only
===LEANBACK===
  Activity #0:
    packageName=com.netflix.ninja
  Activity #1:
    packageName=com.both.app
";
        let (pkgs, warnings) = parse_package_scan_output(sample);
        assert_eq!(warnings.len(), 0);
        assert_eq!(pkgs.len(), 4);
        let by_id: HashMap<&str, &ScannedPackage> =
            pkgs.iter().map(|p| (p.package_id.as_str(), p)).collect();

        // Leanback-only TV app
        assert!(by_id["com.netflix.ninja"].has_launcher);
        assert!(by_id["com.netflix.ninja"].has_leanback_launcher);
        // Appears in both LAUNCHER and LEANBACK_LAUNCHER -> deduplicated to 1 entry
        assert!(by_id["com.both.app"].has_launcher);
        assert!(by_id["com.both.app"].has_leanback_launcher);
        // Standard launcher only
        assert!(by_id["com.phone.only"].has_launcher);
        assert!(!by_id["com.phone.only"].has_leanback_launcher);
        // Background service with neither launcher
        assert!(!by_id["com.google.android.tv.remote.service"].has_launcher);
        assert!(!by_id["com.google.android.tv.remote.service"].has_leanback_launcher);
    }
}
