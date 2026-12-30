//! Read-only single-package deep inspection (`dumpsys package <pkg>` & `pm path`).
//!
//! Computes a deterministic `apk_paths_hash` (SHA-256 over sorted APK + split APK paths)
//! so metadata and icon caches invalidate cleanly on split-APK changes and app updates.

use crate::error::AndroidResult;
use crate::metadata::PackageStorageBytes;
use crate::package_id::PackageId;
use appdock_adb::AdbTransport;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio_util::sync::CancellationToken;

/// Runtime permission state observed in `dumpsys package` for a specific Android user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimePermissionState {
    pub name: String,
    pub granted: bool,
    pub flags: Vec<String>,
    pub is_fixed: bool,
}

/// Parsed AppOps entry from `appops get --user <uid> <pkg>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppOpEntry {
    pub op: String,
    pub uid_mode: Option<String>,
    pub pkg_mode: Option<String>,
    pub effective_mode: String,
    pub last_access: Option<String>,
    pub last_reject: Option<String>,
}

/// Android App Standby Bucket (`am get-standby-bucket` / `am set-standby-bucket`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StandbyBucket {
    Exempted,
    Active,
    WorkingSet,
    Frequent,
    Rare,
    Restricted,
    Never,
}

impl StandbyBucket {
    pub const fn as_cli_name(self) -> &'static str {
        match self {
            Self::Exempted => "exempted",
            Self::Active => "active",
            Self::WorkingSet => "working_set",
            Self::Frequent => "frequent",
            Self::Rare => "rare",
            Self::Restricted => "restricted",
            Self::Never => "never",
        }
    }

    pub fn from_raw(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "exempted" | "5" => Some(Self::Exempted),
            "active" | "10" => Some(Self::Active),
            "working_set" | "20" => Some(Self::WorkingSet),
            "frequent" | "30" => Some(Self::Frequent),
            "rare" | "40" => Some(Self::Rare),
            "restricted" | "45" => Some(Self::Restricted),
            "never" | "50" => Some(Self::Never),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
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
    #[serde(default)]
    pub disabled_caller: Option<String>,
    #[serde(default)]
    pub deep_sleeping: bool,
    pub granted_permissions: Vec<String>,
    #[serde(default)]
    pub declared_permissions: Vec<String>,
    #[serde(default)]
    pub install_permissions: Vec<String>,
    #[serde(default)]
    pub runtime_permissions: Vec<RuntimePermissionState>,
    #[serde(default)]
    pub denied_permissions: Vec<String>,
    #[serde(default)]
    pub app_ops: Vec<AppOpEntry>,
    #[serde(default)]
    pub standby_bucket: Option<StandbyBucket>,
    #[serde(default)]
    pub storage_bytes: Option<PackageStorageBytes>,
    #[serde(default)]
    pub has_vpn_service: bool,
    #[serde(default)]
    pub has_accessibility_service: bool,
    #[serde(default)]
    pub has_notification_listener: bool,
    #[serde(default)]
    pub uses_libraries: Vec<String>,
    #[serde(default)]
    pub uses_optional_libraries: Vec<String>,
    #[serde(default)]
    pub uses_static_libraries: Vec<String>,
    #[serde(default)]
    pub shared_user_id: Option<String>,
    #[serde(default)]
    pub overlay_target: Option<String>,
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
         echo ===DUMPSYS===; dumpsys package {pkg}; \
         echo ===APPOPS===; appops get{user_flag} {pkg} 2>/dev/null; \
         echo ===STANDBY===; am get-standby-bucket{user_flag} {pkg} 2>/dev/null"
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
    #[derive(Clone, Copy)]
    enum Sec {
        None,
        Paths,
        Dumpsys,
        AppOps,
        Standby,
    }

    let mut paths = Vec::new();
    let mut dumpsys_body = String::new();
    let mut appops_body = String::new();
    let mut standby_raw = String::new();
    let mut sec = Sec::None;

    for line in raw.lines() {
        let trimmed = line.trim();
        match trimmed {
            "===PATHS===" => {
                sec = Sec::Paths;
                continue;
            }
            "===DUMPSYS===" => {
                sec = Sec::Dumpsys;
                continue;
            }
            "===APPOPS===" => {
                sec = Sec::AppOps;
                continue;
            }
            "===STANDBY===" => {
                sec = Sec::Standby;
                continue;
            }
            _ => {}
        }
        match sec {
            Sec::None => {}
            Sec::Paths => {
                if let Some(p) = trimmed.strip_prefix("package:") {
                    let cleaned = p.trim();
                    if !cleaned.is_empty() {
                        paths.push(cleaned.to_string());
                    }
                }
            }
            Sec::Dumpsys => {
                dumpsys_body.push_str(line);
                dumpsys_body.push('\n');
            }
            Sec::AppOps => {
                appops_body.push_str(line);
                appops_body.push('\n');
            }
            Sec::Standby => {
                if standby_raw.is_empty() && !trimmed.is_empty() {
                    standby_raw.push_str(trimmed);
                }
            }
        }
    }

    let mut details = parse_dumpsys_package(package_id, user_id, &dumpsys_body, paths);
    details.app_ops = parse_appops_output(&appops_body);
    details.standby_bucket = parse_standby_bucket(&standby_raw);
    details
}

/// Parses `am get-standby-bucket` stdout into a typed [`StandbyBucket`].
pub fn parse_standby_bucket(raw: &str) -> Option<StandbyBucket> {
    raw.lines().find_map(|l| StandbyBucket::from_raw(l.trim()))
}

/// Parses `appops get [--user U] <pkg>` output into structured [`AppOpEntry`] items.
pub fn parse_appops_output(raw: &str) -> Vec<AppOpEntry> {
    use std::collections::BTreeMap;
    let mut uid_modes: BTreeMap<String, String> = BTreeMap::new();
    let mut entries: BTreeMap<String, AppOpEntry> = BTreeMap::new();
    let mut in_uid_mode = false;

    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() || t.eq_ignore_ascii_case("No operations.") {
            continue;
        }
        let body = if let Some(rest) = t.strip_prefix("Uid mode:") {
            in_uid_mode = true;
            rest.trim()
        } else {
            t
        };

        let Some((op_raw, rest)) = body.split_once(':') else {
            continue;
        };
        let op = op_raw.trim().to_string();
        if op.is_empty()
            || !op
                .chars()
                .all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit())
        {
            continue;
        }
        let mut mode: Option<String> = None;
        let mut last_access: Option<String> = None;
        let mut last_reject: Option<String> = None;
        for (i, seg) in rest.split(';').enumerate() {
            let s = seg.trim();
            if i == 0 && !s.is_empty() {
                mode = Some(s.to_ascii_lowercase());
            } else if let Some(v) = s.strip_prefix("time=") {
                last_access = Some(v.trim().to_string());
            } else if let Some(v) = s.strip_prefix("rejectTime=") {
                last_reject = Some(v.trim().to_string());
            }
        }
        let Some(mode_val) = mode else {
            continue;
        };

        if in_uid_mode
            && last_access.is_none()
            && last_reject.is_none()
            && !rest.contains("duration=")
        {
            uid_modes.insert(op.clone(), mode_val.clone());
            entries.entry(op.clone()).or_insert_with(|| AppOpEntry {
                op,
                uid_mode: Some(mode_val.clone()),
                pkg_mode: None,
                effective_mode: mode_val,
                last_access: None,
                last_reject: None,
            });
        } else {
            in_uid_mode = false;
            let uid_m = uid_modes.get(&op).cloned();
            let effective = if mode_val == "default" {
                uid_m.clone().unwrap_or_else(|| mode_val.clone())
            } else {
                mode_val.clone()
            };
            entries.insert(
                op.clone(),
                AppOpEntry {
                    op,
                    uid_mode: uid_m,
                    pkg_mode: Some(mode_val),
                    effective_mode: effective,
                    last_access,
                    last_reject,
                },
            );
        }
    }

    entries.into_values().collect()
}

/// Pure parser for `dumpsys package <pkg>` output across Android 9–16 and major OEMs.
pub fn parse_dumpsys_package(
    package_id: &PackageId,
    user_id: u32,
    dumpsys_raw: &str,
    mut apk_paths: Vec<String>,
) -> PackageDetails {
    #[derive(Clone, Copy)]
    enum PermSec {
        None,
        Requested,
        Install,
        Runtime,
    }

    #[derive(Clone, Copy)]
    enum LibSec {
        None,
        Uses,
        Optional,
        Static,
    }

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
    let mut disabled_caller: Option<String> = None;
    let mut granted_permissions = Vec::new();
    let mut declared_permissions = Vec::new();
    let mut install_permissions = Vec::new();
    let mut runtime_permissions: Vec<RuntimePermissionState> = Vec::new();
    let mut denied_permissions = Vec::new();
    let mut has_vpn_service = false;
    let mut has_accessibility_service = false;
    let mut has_notification_listener = false;
    let mut uses_libraries: Vec<String> = Vec::new();
    let mut uses_optional_libraries: Vec<String> = Vec::new();
    let mut uses_static_libraries: Vec<String> = Vec::new();
    let mut shared_user_id: Option<String> = None;
    let mut overlay_target: Option<String> = None;

    let mut perm_sec = PermSec::None;
    let mut lib_sec = LibSec::None;
    let mut in_target_user_block = false;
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

        if t.contains("android.permission.BIND_VPN_SERVICE") {
            has_vpn_service = true;
        }
        if t.contains("android.permission.BIND_ACCESSIBILITY_SERVICE") {
            has_accessibility_service = true;
        }
        if t.contains("android.permission.BIND_NOTIFICATION_LISTENER_SERVICE") {
            has_notification_listener = true;
        }

        if t == "requested permissions:" {
            perm_sec = PermSec::Requested;
            lib_sec = LibSec::None;
            continue;
        } else if t == "install permissions:" {
            perm_sec = PermSec::Install;
            lib_sec = LibSec::None;
            continue;
        } else if t == "runtime permissions:" {
            perm_sec = if in_target_user_block {
                PermSec::Runtime
            } else {
                PermSec::None
            };
            lib_sec = LibSec::None;
            continue;
        } else if t == "usesLibraries:" {
            lib_sec = LibSec::Uses;
            perm_sec = PermSec::None;
            continue;
        } else if t == "usesOptionalLibraries:" {
            lib_sec = LibSec::Optional;
            perm_sec = PermSec::None;
            continue;
        } else if t == "usesStaticLibraries:" {
            lib_sec = LibSec::Static;
            perm_sec = PermSec::None;
            continue;
        } else if t.starts_with("User ") && t.contains(':') {
            in_target_user_block = t.starts_with(&user_prefix);
            perm_sec = PermSec::None;
            lib_sec = LibSec::None;
        } else if t.ends_with(':') && !t.contains("granted=") {
            perm_sec = PermSec::None;
            lib_sec = LibSec::None;
        }

        if !matches!(lib_sec, LibSec::None) {
            if t.is_empty() || t.contains('=') {
                lib_sec = LibSec::None;
            } else {
                let lib_name = t
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .trim_end_matches(':');
                if !lib_name.is_empty() && lib_name.contains('.') {
                    let target_vec = match lib_sec {
                        LibSec::Uses => &mut uses_libraries,
                        LibSec::Optional => &mut uses_optional_libraries,
                        LibSec::Static => &mut uses_static_libraries,
                        LibSec::None => unreachable!(),
                    };
                    if !target_vec.iter().any(|l| l == lib_name) {
                        target_vec.push(lib_name.to_string());
                    }
                    continue;
                }
                lib_sec = LibSec::None;
            }
        }

        match perm_sec {
            PermSec::Requested => {
                if t.contains('.')
                    && !t.contains(' ')
                    && !declared_permissions.iter().any(|p| p == t)
                {
                    declared_permissions.push(t.to_string());
                }
            }
            PermSec::Install => {
                if let Some((perm, rest)) = t.split_once(':') {
                    let perm = perm.trim();
                    if perm.contains('.') {
                        if rest.contains("granted=true") {
                            if !install_permissions.iter().any(|p| p == perm) {
                                install_permissions.push(perm.to_string());
                            }
                            if !granted_permissions.iter().any(|p| p == perm) {
                                granted_permissions.push(perm.to_string());
                            }
                        } else if rest.contains("granted=false")
                            && !denied_permissions.iter().any(|p| p == perm)
                        {
                            denied_permissions.push(perm.to_string());
                        }
                    }
                }
            }
            PermSec::Runtime => {
                if let Some((perm, rest)) = t.split_once(':') {
                    let perm = perm.trim();
                    if perm.contains('.') && rest.contains("granted=") {
                        let granted = rest.contains("granted=true");
                        let flags = parse_perm_flags(rest);
                        let is_fixed = flags.iter().any(|f| {
                            f.eq_ignore_ascii_case("SYSTEM_FIXED")
                                || f.eq_ignore_ascii_case("POLICY_FIXED")
                        });
                        if let Some(existing) =
                            runtime_permissions.iter_mut().find(|r| r.name == perm)
                        {
                            existing.granted = granted;
                            existing.flags = flags;
                            existing.is_fixed = is_fixed;
                        } else {
                            runtime_permissions.push(RuntimePermissionState {
                                name: perm.to_string(),
                                granted,
                                flags,
                                is_fixed,
                            });
                        }
                        if granted {
                            if !granted_permissions.iter().any(|p| p == perm) {
                                granted_permissions.push(perm.to_string());
                            }
                            denied_permissions.retain(|p| p != perm);
                        } else if !denied_permissions.iter().any(|p| p == perm) {
                            denied_permissions.push(perm.to_string());
                        }
                    }
                }
            }
            PermSec::None => {}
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
        } else if shared_user_id.is_none()
            && t.starts_with("sharedUser=SharedUserSetting{")
            && let Some(inner) = t
                .strip_prefix("sharedUser=SharedUserSetting{")
                .and_then(|s| s.strip_suffix('}'))
            && let Some(name_and_uid) = inner.split_whitespace().nth(1)
        {
            // Format: `sharedUser=SharedUserSetting{1a2b3c android.uid.system/1000}`
            let clean = name_and_uid
                .split('/')
                .next()
                .unwrap_or(name_and_uid)
                .trim();
            if !clean.is_empty() {
                shared_user_id = Some(clean.to_string());
            }
        } else if shared_user_id.is_none()
            && let Some(v) = t.strip_prefix("sharedUserId=")
        {
            let clean = v.trim();
            if !clean.is_empty() && clean != "0" && clean != "null" {
                shared_user_id = Some(clean.to_string());
            }
        } else if overlay_target.is_none()
            && let Some(v) = t
                .strip_prefix("overlayTarget=")
                .or_else(|| t.strip_prefix("targetPackage="))
        {
            let clean = v.split_whitespace().next().unwrap_or("").trim();
            if !clean.is_empty() && clean != "null" {
                overlay_target = Some(clean.to_string());
            }
        } else if t.starts_with("pkgFlags=[") || t.starts_with("flags=[") {
            if t.contains("SYSTEM") {
                is_system_flag = true;
            }
            if t.contains("UPDATED_SYSTEM_APP") {
                is_updated_system_flag = true;
            }
        } else if t.starts_with(&user_prefix) {
            in_target_user_block = true;
            for tok in t.split_whitespace() {
                if let Some(v) = tok.strip_prefix("installed=") {
                    user_installed = Some(v == "true");
                } else if let Some(v) = tok.strip_prefix("enabled=") {
                    user_enabled_state = v.parse::<i32>().ok();
                }
            }
        } else if t.starts_with("User ") && t.contains(':') {
            in_target_user_block = false;
        } else if in_target_user_block
            && disabled_caller.is_none()
            && let Some(v) = t.strip_prefix("lastDisabledCaller:")
        {
            let clean = v.trim();
            if !clean.is_empty() && clean != "null" {
                disabled_caller = Some(clean.to_string());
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
    declared_permissions.sort();
    install_permissions.sort();
    denied_permissions.sort();
    runtime_permissions.sort_by(|a, b| a.name.cmp(&b.name));
    uses_libraries.sort();
    uses_optional_libraries.sort();
    uses_static_libraries.sort();

    let deep_sleeping = user_enabled_state == Some(4)
        || disabled_caller
            .as_deref()
            .is_some_and(|c| c.eq_ignore_ascii_case("auto_disabler"));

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
        disabled_caller,
        deep_sleeping,
        granted_permissions,
        declared_permissions,
        install_permissions,
        runtime_permissions,
        denied_permissions,
        app_ops: Vec::new(),
        standby_bucket: None,
        storage_bytes: None,
        has_vpn_service,
        has_accessibility_service,
        has_notification_listener,
        uses_libraries,
        uses_optional_libraries,
        uses_static_libraries,
        shared_user_id,
        overlay_target,
    }
}

/// Returns `true` when `dumpsys package <pkg>` reports the package is in Android's
/// `COMPONENT_ENABLED_STATE_DISABLED_UNTIL_USED` (`enabled=4`) or disabled by Samsung's
/// Deep Sleep `auto_disabler` for `user_id`.
pub fn is_deep_sleeping_in_dumpsys(dumpsys_raw: &str, user_id: u32) -> bool {
    let user_prefix = format!("User {user_id}:");
    let mut in_hidden_section = false;
    let mut in_target_user = false;
    for line in dumpsys_raw.lines() {
        let t = line.trim();
        if t.starts_with("Hidden system packages:") {
            in_hidden_section = true;
            continue;
        }
        if in_hidden_section {
            continue;
        }
        if t.starts_with(&user_prefix) {
            in_target_user = true;
            if t.split_whitespace().any(|tok| tok == "enabled=4") {
                return true;
            }
        } else if t.starts_with("User ") && t.contains(':') {
            in_target_user = false;
        } else if in_target_user
            && let Some(caller) = t.strip_prefix("lastDisabledCaller:")
            && caller.trim().eq_ignore_ascii_case("auto_disabler")
        {
            return true;
        }
    }
    false
}

fn parse_perm_flags(rest: &str) -> Vec<String> {
    let Some(start) = rest.find("flags=[") else {
        return Vec::new();
    };
    let after = &rest[start + "flags=[".len()..];
    let Some(end) = after.find(']') else {
        return Vec::new();
    };
    after[..end]
        .split('|')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect()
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
#[allow(clippy::unwrap_used, clippy::expect_used)]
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

    #[test]
    fn parses_standby_buckets_including_exempted_and_restricted() {
        assert_eq!(parse_standby_bucket("5\n"), Some(StandbyBucket::Exempted));
        assert_eq!(
            parse_standby_bucket("exempted"),
            Some(StandbyBucket::Exempted)
        );
        assert_eq!(parse_standby_bucket("10"), Some(StandbyBucket::Active));
        assert_eq!(parse_standby_bucket("45"), Some(StandbyBucket::Restricted));
        assert_eq!(parse_standby_bucket("50"), Some(StandbyBucket::Never));
    }

    #[test]
    fn parses_libraries_shared_user_and_overlay_target() {
        let dumpsys = "\
Packages:
  Package [com.vendor.theme.overlay] (1234):
    sharedUser=SharedUserSetting{abcd com.vendor.shared/10123}
    overlayTarget=com.android.systemui
    usesLibraries:
      org.apache.http.legacy
    usesOptionalLibraries:
      androidx.window.extensions
    usesStaticLibraries:
      com.google.android.trichromelibrary version:609900003
    versionCode=10 minSdk=29 targetSdk=34
";
        let pid = PackageId::parse("com.vendor.theme.overlay").unwrap();
        let d = parse_dumpsys_package(&pid, 0, dumpsys, vec![]);
        assert_eq!(d.shared_user_id.as_deref(), Some("com.vendor.shared"));
        assert_eq!(d.overlay_target.as_deref(), Some("com.android.systemui"));
        assert_eq!(d.uses_libraries, vec!["org.apache.http.legacy".to_string()]);
        assert_eq!(
            d.uses_optional_libraries,
            vec!["androidx.window.extensions".to_string()]
        );
        assert_eq!(
            d.uses_static_libraries,
            vec!["com.google.android.trichromelibrary".to_string()]
        );
    }

    #[test]
    fn detects_samsung_deep_sleeping_app_from_dumpsys() {
        let dumpsys = "\
Packages:
  Package [com.rsupport.rs.activity.rsupport.aas2] (abcd):
    codePath=/data/app/~~abc==/com.rsupport.rs.activity.rsupport.aas2--xyz==
    User 0: ceDataInode=11529 installed=true hidden=false stopped=true enabled=4
      lastDisabledCaller: auto_disabler
";
        let pid = PackageId::parse("com.rsupport.rs.activity.rsupport.aas2").unwrap();
        let d = parse_dumpsys_package(&pid, 0, dumpsys, vec![]);
        assert_eq!(d.user_enabled_state, Some(4));
        assert_eq!(d.disabled_caller.as_deref(), Some("auto_disabler"));
        assert!(d.deep_sleeping);
        assert!(is_deep_sleeping_in_dumpsys(dumpsys, 0));
        assert!(!is_deep_sleeping_in_dumpsys(dumpsys, 10));
    }
}
