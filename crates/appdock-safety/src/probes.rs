//! Dynamic live-device protection probes (Launcher, IME, WebView, Device/Profile Owner,
//! Dialer/SMS roles, Accessibility).
//!
//! Strictly read-only. Tracks per-probe verification health so [`crate::SafetyEngine`]
//! can fail-closed whenever a mandatory protection probe cannot be verified.

use crate::error::SafetyResult;
use appdock_adb::AdbTransport;
use appdock_android::PackageId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use tokio_util::sync::CancellationToken;

/// Verification status of each mandatory dynamic protection domain.
/// If any mandatory probe is `false`, `SafetyEngine` fails closed on destructive actions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct ProbeHealth {
    pub launcher_verified: bool,
    pub ime_verified: bool,
    pub webview_verified: bool,
    pub device_policy_verified: bool,
    pub notes: Vec<String>,
}

impl ProbeHealth {
    pub fn all_mandatory_verified(&self) -> bool {
        self.launcher_verified
            && self.ime_verified
            && self.webview_verified
            && self.device_policy_verified
    }

    pub fn unverified_domains(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if !self.launcher_verified {
            out.push("Launcher");
        }
        if !self.ime_verified {
            out.push("IME (Keyboard)");
        }
        if !self.webview_verified {
            out.push("WebView Provider");
        }
        if !self.device_policy_verified {
            out.push("Device/Profile Owner (MDM)");
        }
        out
    }
}

/// Live security/role state probed directly from `(transport_serial, user_id)`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DynamicProtectionSnapshot {
    pub user_id: u32,
    pub active_launcher: Option<PackageId>,
    pub all_launchers: BTreeSet<PackageId>,
    pub active_ime: Option<PackageId>,
    pub enabled_imes: BTreeSet<PackageId>,
    pub active_webview: Option<PackageId>,
    pub valid_webviews: BTreeSet<PackageId>,
    pub device_owner: Option<PackageId>,
    pub profile_owners: BTreeSet<PackageId>,
    pub default_dialers: BTreeSet<PackageId>,
    pub default_sms_apps: BTreeSet<PackageId>,
    pub accessibility_packages: BTreeSet<PackageId>,
    pub health: ProbeHealth,
    pub round_trips: u32,
}

impl DynamicProtectionSnapshot {
    pub fn is_mdm_owner(&self, pkg: &PackageId) -> bool {
        self.device_owner.as_ref() == Some(pkg) || self.profile_owners.contains(pkg)
    }
}

/// Executes a single batched read-only shell probe to capture all dynamic protection state
/// for `(serial, user_id)`.
pub async fn probe_dynamic_protections<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    user_id: u32,
    sdk_int: u32,
    cancel: CancellationToken,
) -> SafetyResult<DynamicProtectionSnapshot> {
    let user_flag = if sdk_int == 0 || sdk_int >= 21 {
        format!(" --user {user_id}")
    } else {
        String::new()
    };

    let role_part = if sdk_int == 0 || sdk_int >= 29 {
        format!(
            "echo ===DIALER===; cmd role get-role-holders{user_flag} android.app.role.DIALER 2>/dev/null; \
             echo ===SMS===; cmd role get-role-holders{user_flag} android.app.role.SMS 2>/dev/null; "
        )
    } else {
        String::new()
    };

    let cmd = format!(
        "echo ===HOME_ACTIVE===; cmd package resolve-activity --brief{user_flag} -a android.intent.action.MAIN -c android.intent.category.HOME 2>/dev/null; \
         echo ===HOME_ALL===; cmd package query-activities --brief{user_flag} -a android.intent.action.MAIN -c android.intent.category.HOME 2>/dev/null; \
         echo ===IME_ACTIVE===; settings get{user_flag} secure default_input_method 2>/dev/null; \
         echo ===IME_ALL===; ime list -s{user_flag} 2>/dev/null; \
         echo ===WEBVIEW===; dumpsys webviewupdate 2>/dev/null; \
         echo ===DEVPOLICY===; dumpsys device_policy 2>/dev/null; \
         {role_part}\
         echo ===ACCESSIBILITY===; settings get{user_flag} secure enabled_accessibility_services 2>/dev/null"
    );

    let out = transport.shell(serial, &cmd, None, cancel).await?;
    let mut snap = parse_dynamic_protection_probe(user_id, &out.stdout);
    snap.round_trips = 1;
    Ok(snap)
}

/// Pure deterministic parser for [`probe_dynamic_protections`] stdout.
pub fn parse_dynamic_protection_probe(user_id: u32, raw: &str) -> DynamicProtectionSnapshot {
    #[derive(Clone, Copy)]
    enum Sec {
        None,
        HomeActive,
        HomeAll,
        ImeActive,
        ImeAll,
        WebView,
        DevPolicy,
        Dialer,
        Sms,
        Accessibility,
    }

    let mut sec = Sec::None;
    let mut snap = DynamicProtectionSnapshot {
        user_id,
        ..DynamicProtectionSnapshot::default()
    };

    let mut saw_webview_header = false;
    let mut saw_devpolicy_header = false;
    let mut in_device_owner_block = false;
    let mut in_profile_owner_block = false;

    for line in raw.lines() {
        let t = line.trim();
        match t {
            "===HOME_ACTIVE===" => {
                sec = Sec::HomeActive;
                continue;
            }
            "===HOME_ALL===" => {
                sec = Sec::HomeAll;
                continue;
            }
            "===IME_ACTIVE===" => {
                sec = Sec::ImeActive;
                continue;
            }
            "===IME_ALL===" => {
                sec = Sec::ImeAll;
                continue;
            }
            "===WEBVIEW===" => {
                sec = Sec::WebView;
                continue;
            }
            "===DEVPOLICY===" => {
                sec = Sec::DevPolicy;
                in_device_owner_block = false;
                in_profile_owner_block = false;
                continue;
            }
            "===DIALER===" => {
                sec = Sec::Dialer;
                continue;
            }
            "===SMS===" => {
                sec = Sec::Sms;
                continue;
            }
            "===ACCESSIBILITY===" => {
                sec = Sec::Accessibility;
                continue;
            }
            _ => {}
        }

        if t.is_empty() {
            continue;
        }

        match sec {
            Sec::None => {}
            Sec::HomeActive => {
                if let Some(pkg) = extract_component_package(t) {
                    if snap.active_launcher.is_none() {
                        snap.active_launcher = Some(pkg.clone());
                    }
                    snap.all_launchers.insert(pkg);
                }
            }
            Sec::HomeAll => {
                if let Some(pkg) = extract_component_package(t) {
                    snap.all_launchers.insert(pkg);
                }
            }
            Sec::ImeActive => {
                if t != "null"
                    && let Some(pkg) = extract_component_package(t)
                {
                    snap.active_ime = Some(pkg.clone());
                    snap.enabled_imes.insert(pkg);
                }
            }
            Sec::ImeAll => {
                if let Some(pkg) = extract_component_package(t) {
                    snap.enabled_imes.insert(pkg);
                }
            }
            Sec::WebView => {
                if t.contains("Current WebView Update Service state")
                    || t.contains("Current WebView package")
                    || t.contains("Fallback logic enabled")
                {
                    saw_webview_header = true;
                }
                if let Some(rest) = t.strip_prefix("Current WebView package")
                    && let Some(pkg) = extract_parenthesized_or_token_package(rest)
                {
                    snap.active_webview = Some(pkg.clone());
                    snap.valid_webviews.insert(pkg);
                } else if t.starts_with("Valid package ")
                    && let Some(pkg) = extract_first_package_token(&t["Valid package ".len()..])
                {
                    snap.valid_webviews.insert(pkg);
                }
            }
            Sec::DevPolicy => {
                if t.contains("Current Device Policy Manager state")
                    || t.contains("Device Owner:")
                    || t.contains("Profile Owner")
                    || t.contains("Enabled Device Admins")
                {
                    saw_devpolicy_header = true;
                }
                if t.starts_with("Device Owner:") {
                    in_device_owner_block = true;
                    in_profile_owner_block = false;
                    if let Some(pkg) = extract_component_from_admin_line(t) {
                        snap.device_owner = Some(pkg);
                    }
                    continue;
                }
                if t.starts_with("Profile Owner") {
                    in_device_owner_block = false;
                    in_profile_owner_block = true;
                    if let Some(pkg) = extract_component_from_admin_line(t) {
                        snap.profile_owners.insert(pkg);
                    }
                    continue;
                }
                if t.starts_with("Enabled Device Admins")
                    || t.starts_with("mPasswordOwner")
                    || t.starts_with("User ")
                {
                    in_device_owner_block = false;
                    in_profile_owner_block = false;
                }
                if in_device_owner_block && let Some(pkg) = extract_component_from_admin_line(t) {
                    snap.device_owner = Some(pkg);
                } else if in_profile_owner_block
                    && let Some(pkg) = extract_component_from_admin_line(t)
                {
                    snap.profile_owners.insert(pkg);
                }
            }
            Sec::Dialer => {
                for tok in t.split(|c: char| c.is_whitespace() || c == ',') {
                    if let Ok(pkg) = PackageId::parse(tok.trim()) {
                        snap.default_dialers.insert(pkg);
                    }
                }
            }
            Sec::Sms => {
                for tok in t.split(|c: char| c.is_whitespace() || c == ',') {
                    if let Ok(pkg) = PackageId::parse(tok.trim()) {
                        snap.default_sms_apps.insert(pkg);
                    }
                }
            }
            Sec::Accessibility => {
                if t != "null" {
                    for item in t.split(':') {
                        if let Some(pkg) = extract_component_package(item.trim()) {
                            snap.accessibility_packages.insert(pkg);
                        }
                    }
                }
            }
        }
    }

    snap.health.launcher_verified =
        snap.active_launcher.is_some() || !snap.all_launchers.is_empty();
    if !snap.health.launcher_verified {
        snap.health
            .notes
            .push("Could not verify active or installed Home Launcher".to_string());
    }

    snap.health.ime_verified = snap.active_ime.is_some() || !snap.enabled_imes.is_empty();
    if !snap.health.ime_verified {
        snap.health
            .notes
            .push("Could not verify active or enabled Input Method (IME)".to_string());
    }

    snap.health.webview_verified =
        saw_webview_header && (snap.active_webview.is_some() || !snap.valid_webviews.is_empty());
    if !snap.health.webview_verified {
        snap.health
            .notes
            .push("Could not verify active WebView provider via dumpsys webviewupdate".to_string());
    }

    snap.health.device_policy_verified = saw_devpolicy_header;
    if !snap.health.device_policy_verified {
        snap.health.notes.push(
            "Could not verify Device/Profile Owner state via dumpsys device_policy".to_string(),
        );
    }

    snap
}

/// Extracts `com.pkg` from component strings like `com.pkg/.MainActivity`,
/// `ComponentInfo{com.pkg/com.pkg.Cls}`, `admin=ComponentInfo{com.pkg/com.pkg.Cls}`,
/// or `priority=0 ... com.pkg/.Home`.
fn extract_component_package(line: &str) -> Option<PackageId> {
    for tok in line.split_whitespace() {
        let without_kv = tok.rsplit_once('=').map_or(tok, |(_, rhs)| rhs);
        let cleaned = without_kv
            .trim_start_matches("ComponentInfo{")
            .trim_end_matches(['}', ',', ';']);
        if let Some((pkg_part, _cls)) = cleaned.split_once('/')
            && let Ok(pid) = PackageId::parse(pkg_part)
        {
            return Some(pid);
        }
    }
    None
}

fn extract_parenthesized_or_token_package(rest: &str) -> Option<PackageId> {
    // Handles: `(name, version): (com.google.android.webview, 130.0.0)`
    // or `com.google.android.webview`
    let after_colon = rest.rsplit_once(':').map_or(rest, |(_, rhs)| rhs);
    extract_first_package_token(after_colon)
}

fn extract_first_package_token(text: &str) -> Option<PackageId> {
    for tok in text.split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | ',' | ';')) {
        let trimmed = tok.trim();
        if let Ok(pid) = PackageId::parse(trimmed) {
            return Some(pid);
        }
    }
    None
}

fn extract_component_from_admin_line(line: &str) -> Option<PackageId> {
    if let Some(pkg) = extract_component_package(line) {
        return Some(pkg);
    }
    if let Some(after) = line.split_once("packageName=").map(|(_, r)| r) {
        return extract_first_package_token(after);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_healthy_dynamic_probes_accurately() {
        let sample = "\
===HOME_ACTIVE===
priority=0 preferredOrder=0 match=0x108000 specificIndex=-1 isDefault=true
com.android.launcher/.Launcher
===HOME_ALL===
com.android.launcher/.Launcher
com.teslacoilsw.launcher/.NovaLauncher
===IME_ACTIVE===
com.google.android.inputmethod.latin/com.android.inputmethod.latin.LatinIME
===IME_ALL===
com.google.android.inputmethod.latin/com.android.inputmethod.latin.LatinIME
===WEBVIEW===
Current WebView Update Service state
  Fallback logic enabled: false
  Valid package com.google.android.webview (versionName: 130.0, versionCode: 6723000) is installed/enabled for all users
  Current WebView package (name, version): (com.google.android.webview, 130.0)
===DEVPOLICY===
Current Device Policy Manager state:
  Device Owner:
    admin=ComponentInfo{com.corp.mdm/com.corp.mdm.AdminReceiver}
  Profile Owner (User 10):
    admin=ComponentInfo{com.work.policy/com.work.policy.Owner}
  Enabled Device Admins (User 0, provisioningState: 0):
===DIALER===
com.google.android.dialer
===SMS===
com.google.android.apps.messaging
===ACCESSIBILITY===
com.example.a11y/.Service:com.other.a11y/.Svc
";
        let snap = parse_dynamic_protection_probe(0, sample);
        assert!(snap.health.all_mandatory_verified());
        assert_eq!(
            snap.active_launcher.as_ref().map(PackageId::as_str),
            Some("com.android.launcher")
        );
        assert_eq!(snap.all_launchers.len(), 2);
        assert_eq!(
            snap.active_ime.as_ref().map(PackageId::as_str),
            Some("com.google.android.inputmethod.latin")
        );
        assert_eq!(
            snap.active_webview.as_ref().map(PackageId::as_str),
            Some("com.google.android.webview")
        );
        assert_eq!(
            snap.device_owner.as_ref().map(PackageId::as_str),
            Some("com.corp.mdm")
        );
        assert!(
            snap.profile_owners
                .iter()
                .any(|p| p.as_str() == "com.work.policy")
        );
        assert_eq!(snap.accessibility_packages.len(), 2);
    }

    #[test]
    fn degraded_probe_marks_health_unverified_for_fail_closed() {
        let broken = "===HOME_ACTIVE===\n===IME_ACTIVE===\n===WEBVIEW===\n===DEVPOLICY===\n";
        let snap = parse_dynamic_protection_probe(0, broken);
        assert!(!snap.health.all_mandatory_verified());
        assert_eq!(snap.health.unverified_domains().len(), 4);
    }
}
