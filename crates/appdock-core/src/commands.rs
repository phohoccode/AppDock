//! SDK-aware ADB package command builders, OEM error classification, and targeted
//! single-package live state verification (1 round-trip, never full-device rescan).

use crate::error::CoreResult;
use appdock_adb::AdbTransport;
use appdock_android::{
    PackageId, PackageInstallState, PackageListMembership, PackageOrigin, classify_package,
};
use appdock_safety::PackageAction;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// Observed live state of a single package for a specific Android user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SinglePackageLiveState {
    /// Package exists on the device for this user (or in system image as `UninstalledForUser`).
    Present {
        origin: PackageOrigin,
        state: PackageInstallState,
        base_apk_path: String,
    },
    /// Package does not exist at all on the device (e.g. a User app after uninstall).
    Absent,
}

impl SinglePackageLiveState {
    pub fn state_label(&self) -> &'static str {
        match self {
            Self::Absent => "Absent",
            Self::Present { state, .. } => install_state_label(*state),
        }
    }
}

pub const fn install_state_label(state: PackageInstallState) -> &'static str {
    match state {
        PackageInstallState::Enabled => "Enabled",
        PackageInstallState::Disabled => "Disabled",
        PackageInstallState::UninstalledForUser => "UninstalledForUser",
    }
}

pub const fn origin_label(origin: PackageOrigin) -> &'static str {
    match origin {
        PackageOrigin::User => "User",
        PackageOrigin::System => "System",
        PackageOrigin::UpdatedSystem => "UpdatedSystem",
    }
}

/// Generates exact, shell-safe ADB shell commands for a validated `package_id` and `user_id`.
///
/// Always scopes commands with `--user <user_id>` on SDK >= 21 (never hardcodes user 0).
/// Deliberately does NOT auto-append `pm clear` to `Disable` so user data is never wiped silently.
pub fn build_action_commands(
    action: PackageAction,
    package_id: &PackageId,
    user_id: u32,
    sdk_int: u32,
) -> Vec<String> {
    let pkg = package_id.as_str();
    let user_flag = if sdk_int == 0 || sdk_int >= 21 {
        format!(" --user {user_id}")
    } else {
        String::new()
    };

    match action {
        PackageAction::Disable => {
            if sdk_int > 0 && sdk_int < 23 {
                vec![format!("pm hide{user_flag} {pkg}")]
            } else {
                vec![
                    format!("pm disable-user{user_flag} {pkg}"),
                    format!("am force-stop{user_flag} {pkg}"),
                ]
            }
        }
        PackageAction::Enable => {
            if sdk_int > 0 && sdk_int < 23 {
                vec![format!("pm unhide{user_flag} {pkg}")]
            } else {
                vec![format!("pm enable{user_flag} {pkg}")]
            }
        }
        PackageAction::UninstallForUser { keep_data } => {
            if sdk_int > 0 && sdk_int < 23 {
                vec![format!("pm hide{user_flag} {pkg}")]
            } else if keep_data {
                vec![format!("pm uninstall -k{user_flag} {pkg}")]
            } else {
                vec![format!("pm uninstall{user_flag} {pkg}")]
            }
        }
        PackageAction::RestoreExisting => {
            if sdk_int > 0 && sdk_int < 23 {
                vec![format!("pm unhide{user_flag} {pkg}")]
            } else if (23..26).contains(&sdk_int) {
                vec![format!("pm install-existing{user_flag} {pkg}")]
            } else {
                vec![format!("cmd package install-existing{user_flag} {pkg}")]
            }
        }
        PackageAction::UninstallSystemUpdate => {
            // Uninstalling once on an UpdatedSystem app scoped to `--user <U>` removes the update.
            vec![format!("pm uninstall{user_flag} {pkg}")]
        }
    }
}

/// Detects command failures even when Android's `pm` returns exit code `0` with `Failure [...]`
/// on stdout, and maps well-known OEM error codes to clear explanations.
pub fn classify_oem_command_error(stdout: &str, stderr: &str, exit_code: i32) -> Option<String> {
    let combined = format!("{stdout}\n{stderr}");
    let trimmed = combined.trim();

    if combined.contains("DELETE_FAILED_USER_RESTRICTED") {
        return Some(format!(
            "OEM/Knox restriction blocked uninstall (DELETE_FAILED_USER_RESTRICTED). Try Disable instead. Raw: {trimmed}"
        ));
    }
    if combined.contains("DELETE_FAILED_DEVICE_POLICY_MANAGER") {
        return Some(format!(
            "Package is managed by Device Policy / MDM (DELETE_FAILED_DEVICE_POLICY_MANAGER). Raw: {trimmed}"
        ));
    }
    if combined.contains("NOT_INSTALLED_FOR_USER") || combined.contains("not installed for") {
        return Some(format!(
            "Package is not installed for the target Android user (NOT_INSTALLED_FOR_USER). Raw: {trimmed}"
        ));
    }
    if combined.contains("Failure [-1000]") || combined.contains("DELETE_FAILED_INTERNAL_ERROR") {
        return Some(format!(
            "OEM restricted package modification (Failure [-1000] / DELETE_FAILED_INTERNAL_ERROR, common on ColorOS/OPlus). Raw: {trimmed}"
        ));
    }
    if combined.contains("MANAGE_APP_OPS_MODES") {
        return Some(
            "OEM blocked ADB AppOps changes (MANAGE_APP_OPS_MODES). On OPPO/ColorOS/Realme/OnePlus, enable 'Disable permission monitoring' in Developer Options."
                .to_string(),
        );
    }
    if combined.contains("SecurityException") || combined.contains("Permission denied") {
        let brief = extract_exception_summary(trimmed, "SecurityException");
        return Some(format!(
            "Insufficient shell permissions / OEM policy denied action: {brief}"
        ));
    }
    if combined.contains("Failure")
        || combined.contains("Exception")
        || combined.contains("Error:")
        || exit_code != 0
    {
        let brief = extract_exception_summary(trimmed, trimmed);
        return Some(format!(
            "ADB command failed (exit_code={exit_code}): {brief}"
        ));
    }

    None
}

/// Extracts the most informative exception summary line from Android `pm`/`cmd` output.
///
/// Android often prints a wrapper line like `Exception occurred while executing 'enable':`
/// followed by `java.lang.SecurityException: ...` on the next line. Prefer the concrete
/// exception line so technical diagnostics are never truncated at a trailing colon.
fn extract_exception_summary(trimmed: &str, fallback: &str) -> String {
    let meaningful: Vec<&str> = trimmed
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("at "))
        .collect();

    if let Some(exc_line) = meaningful.iter().copied().find(|l| {
        l.contains("SecurityException")
            || l.contains("IllegalArgumentException")
            || l.contains("IllegalStateException")
            || l.contains("RemoteException")
            || l.contains("Permission denied")
    }) {
        return exc_line.to_string();
    }

    match meaningful.as_slice() {
        [] => fallback.to_string(),
        [only] => (*only).to_string(),
        [first, second, ..] if first.ends_with(':') => format!("{first} {second}"),
        [first, ..] => (*first).to_string(),
    }
}

/// Verifies the live hardware serial (`ro.serialno` / `ro.boot.serialno`) on `transport_serial`
/// in 1 lightweight round-trip to guard against device swap or misrouted transports.
pub async fn verify_device_physical_serial<T: AdbTransport + ?Sized>(
    transport: &T,
    transport_serial: &str,
    timeout: Duration,
    cancel: CancellationToken,
) -> CoreResult<String> {
    let out = transport
        .shell(
            transport_serial,
            "echo S1=$(getprop ro.serialno); echo S2=$(getprop ro.boot.serialno)",
            Some(timeout),
            cancel,
        )
        .await?;

    let mut s1 = None;
    let mut s2 = None;
    for line in out.stdout.lines() {
        let t = line.trim();
        if let Some(v) = t.strip_prefix("S1=") {
            let v = v.trim();
            if !v.is_empty() && !v.eq_ignore_ascii_case("unknown") {
                s1 = Some(v.to_string());
            }
        } else if let Some(v) = t.strip_prefix("S2=") {
            let v = v.trim();
            if !v.is_empty() && !v.eq_ignore_ascii_case("unknown") {
                s2 = Some(v.to_string());
            }
        }
    }

    Ok(s1.or(s2).unwrap_or_else(|| transport_serial.to_string()))
}

/// Verifies the exact live state of a single `package_id` for `user_id` in 1 round-trip
/// (never triggers a full-device rescan). Uses exact package-ID matching so prefix-similar
/// package names cannot collide.
pub async fn verify_single_package_state<T: AdbTransport + ?Sized>(
    transport: &T,
    transport_serial: &str,
    package_id: &PackageId,
    user_id: u32,
    sdk_int: u32,
    timeout: Duration,
    cancel: CancellationToken,
) -> CoreResult<SinglePackageLiveState> {
    let pkg = package_id.as_str();
    let user_flag = if sdk_int == 0 || sdk_int >= 21 {
        format!(" --user {user_id}")
    } else {
        String::new()
    };

    let cmd = format!(
        "echo ===ALL_U===; pm list packages -f -u{user_flag} {pkg}; \
         echo ===USER3===; pm list packages -3 -u{user_flag} {pkg}; \
         echo ===INST===; pm list packages{user_flag} {pkg}; \
         echo ===DIS===; pm list packages -d{user_flag} {pkg}; \
         echo ===SYS===; pm list packages -s -u{user_flag} {pkg}"
    );

    let out = transport
        .shell(transport_serial, &cmd, Some(timeout), cancel)
        .await?;
    Ok(parse_single_package_state(package_id, &out.stdout))
}

pub fn parse_single_package_state(package_id: &PackageId, raw: &str) -> SinglePackageLiveState {
    #[derive(Clone, Copy)]
    enum Sec {
        None,
        AllU,
        User3,
        Inst,
        Dis,
        Sys,
    }

    let target = package_id.as_str();
    let mut sec = Sec::None;
    let mut base_apk: Option<String> = None;
    let mut in_user3 = false;
    let mut in_inst = false;
    let mut in_dis = false;
    let mut in_sys = false;

    for line in raw.lines() {
        let t = line.trim().trim_end_matches('\r');
        match t {
            "===ALL_U===" => {
                sec = Sec::AllU;
                continue;
            }
            "===USER3===" => {
                sec = Sec::User3;
                continue;
            }
            "===INST===" => {
                sec = Sec::Inst;
                continue;
            }
            "===DIS===" => {
                sec = Sec::Dis;
                continue;
            }
            "===SYS===" => {
                sec = Sec::Sys;
                continue;
            }
            _ => {}
        }
        let Some(body) = t.strip_prefix("package:") else {
            continue;
        };
        match sec {
            Sec::None => {}
            Sec::AllU => {
                if let Some((apk, name)) = body.rsplit_once('=')
                    && name.trim() == target
                {
                    base_apk = Some(apk.trim().to_string());
                }
            }
            Sec::User3 => {
                if body.trim() == target {
                    in_user3 = true;
                }
            }
            Sec::Inst => {
                if body.trim() == target {
                    in_inst = true;
                }
            }
            Sec::Dis => {
                if body.trim() == target {
                    in_dis = true;
                }
            }
            Sec::Sys => {
                if body.trim() == target {
                    in_sys = true;
                }
            }
        }
    }

    let Some(base_apk_path) = base_apk else {
        return SinglePackageLiveState::Absent;
    };

    let (origin, state) = classify_package(
        &base_apk_path,
        PackageListMembership {
            in_user3,
            in_system: in_sys,
            in_installed: in_inst,
            in_disabled: in_dis,
        },
    );
    SinglePackageLiveState::Present {
        origin,
        state,
        base_apk_path,
    }
}

/// Parses and strictly validates the `<package>/<activity>` component output by
/// `cmd package resolve-activity --brief`. Rejects shell metacharacters and `"No activity found"`.
pub fn parse_resolved_launcher_component(raw: &str, expected_pkg: &PackageId) -> Option<String> {
    let expected = expected_pkg.as_str();
    for line in raw.lines().rev() {
        let trimmed = line.trim().trim_end_matches('\r');
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("no activity found") {
            continue;
        }
        let Some((pkg_part, act_part)) = trimmed.split_once('/') else {
            continue;
        };
        if pkg_part != expected || act_part.is_empty() {
            continue;
        }
        let valid_act = act_part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'$' | b'-'));
        if valid_act {
            return Some(format!("{pkg_part}/{act_part}"));
        }
    }
    None
}

/// Determines primary and fallback intent categories for launching apps based on device form
/// factor and Leanback capability (never hardcodes OEM activities or packages).
pub const fn resolve_launcher_category_order(
    device: &appdock_android::DeviceFingerprint,
) -> (&'static str, &'static str) {
    if device.is_tv_environment() {
        (
            "android.intent.category.LEANBACK_LAUNCHER",
            "android.intent.category.LAUNCHER",
        )
    } else {
        (
            "android.intent.category.LAUNCHER",
            "android.intent.category.LEANBACK_LAUNCHER",
        )
    }
}

/// Parses batched `===PRIMARY===` / `===FALLBACK===` `resolve-activity` output, preferring the
/// primary category component for this device type and falling back cleanly when absent.
pub fn parse_dual_resolved_launcher_component(
    raw: &str,
    expected_pkg: &PackageId,
) -> Option<String> {
    let mut primary_lines = String::new();
    let mut fallback_lines = String::new();
    let mut in_fallback = false;
    let mut saw_markers = false;

    for line in raw.lines() {
        let t = line.trim();
        if t == "===PRIMARY===" {
            saw_markers = true;
            in_fallback = false;
            continue;
        }
        if t == "===FALLBACK===" {
            saw_markers = true;
            in_fallback = true;
            continue;
        }
        if in_fallback {
            fallback_lines.push_str(line);
            fallback_lines.push('\n');
        } else {
            primary_lines.push_str(line);
            primary_lines.push('\n');
        }
    }

    if !saw_markers {
        return parse_resolved_launcher_component(raw, expected_pkg);
    }

    parse_resolved_launcher_component(&primary_lines, expected_pkg)
        .or_else(|| parse_resolved_launcher_component(&fallback_lines, expected_pkg))
}

/// Launches a validated package on `(device, user_id)` after verifying live `physical_serial`.
/// Resolves `LEANBACK_LAUNCHER` first on TV environments with fallback to `LAUNCHER` (and vice
/// versa on phones/tablets), scoped strictly to `--user {user_id}` with zero hardcoded activities.
/// Does not mutate package installation state.
pub async fn launch_package<T: AdbTransport + ?Sized>(
    transport: &T,
    device: &appdock_android::DeviceFingerprint,
    user_id: u32,
    package_id: &PackageId,
    cancel: CancellationToken,
) -> CoreResult<String> {
    let live_serial = verify_device_physical_serial(
        transport,
        &device.transport_serial,
        Duration::from_secs(8),
        cancel.clone(),
    )
    .await?;
    if live_serial != device.physical_serial {
        return Err(crate::error::CoreError::DeviceIdentityMismatch {
            transport: device.transport_serial.clone(),
            expected: device.physical_serial.clone(),
            actual: live_serial,
        });
    }

    let pkg = package_id.as_str();
    let (primary_cat, fallback_cat) = resolve_launcher_category_order(device);
    if device.sdk_int == 0 || device.sdk_int >= 24 {
        // Single-round-trip dual-category resolution avoids extra latency and never hardcodes OEM activities.
        let resolve_cmd = format!(
            "echo ===PRIMARY===; cmd package resolve-activity --brief --user {user_id} -a android.intent.action.MAIN -c {primary_cat} {pkg} 2>/dev/null; \
             echo ===FALLBACK===; cmd package resolve-activity --brief --user {user_id} -a android.intent.action.MAIN -c {fallback_cat} {pkg} 2>/dev/null"
        );
        let resolved = transport
            .shell(
                &device.transport_serial,
                &resolve_cmd,
                Some(Duration::from_secs(10)),
                cancel.clone(),
            )
            .await?;

        let Some(component) = parse_dual_resolved_launcher_component(&resolved.stdout, package_id)
        else {
            return Err(crate::error::CoreError::InvalidState(format!(
                "No launchable activity found for '{pkg}' (user {user_id})."
            )));
        };

        let start_cmd = format!("am start --user {user_id} -n {component}");
        let out = transport
            .shell(
                &device.transport_serial,
                &start_cmd,
                Some(Duration::from_secs(12)),
                cancel,
            )
            .await?;
        let msg = format!("{}{}", out.stdout.trim(), out.stderr.trim());
        if !out.is_success() || msg.contains("Error:") || msg.contains("Exception") {
            return Err(crate::error::CoreError::InvalidState(format!(
                "Failed to launch '{pkg}': {msg}"
            )));
        }
        return Ok(if msg.is_empty() {
            format!("Launched {pkg} (user {user_id})")
        } else {
            msg
        });
    }

    // Legacy Android (SDK < 24) fallback without `cmd package resolve-activity`.
    for cat in [primary_cat, fallback_cat] {
        let cmd = format!("monkey -p {pkg} -c {cat} 1");
        let out = transport
            .shell(
                &device.transport_serial,
                &cmd,
                Some(Duration::from_secs(12)),
                cancel.clone(),
            )
            .await?;
        let msg = format!("{}{}", out.stdout.trim(), out.stderr.trim());
        if out.is_success()
            && !msg.contains("Error:")
            && !msg.contains("Exception")
            && !msg.contains("No activities found")
        {
            return Ok(if msg.is_empty() {
                format!("Launched {pkg} (user {user_id})")
            } else {
                msg
            });
        }
    }

    Err(crate::error::CoreError::InvalidState(format!(
        "No launchable activity found for '{pkg}' (user {user_id})."
    )))
}

/// Force-stops a validated package on `(device, user_id)` after verifying live `physical_serial`.
/// Does not modify enabled/installed state or clear application data.
pub async fn force_stop_package<T: AdbTransport + ?Sized>(
    transport: &T,
    device: &appdock_android::DeviceFingerprint,
    user_id: u32,
    package_id: &PackageId,
    cancel: CancellationToken,
) -> CoreResult<()> {
    let live_serial = verify_device_physical_serial(
        transport,
        &device.transport_serial,
        Duration::from_secs(8),
        cancel.clone(),
    )
    .await?;
    if live_serial != device.physical_serial {
        return Err(crate::error::CoreError::DeviceIdentityMismatch {
            transport: device.transport_serial.clone(),
            expected: device.physical_serial.clone(),
            actual: live_serial,
        });
    }

    let pkg = package_id.as_str();
    let user_flag = if device.sdk_int == 0 || device.sdk_int >= 21 {
        format!(" --user {user_id}")
    } else {
        String::new()
    };
    let cmd = format!("am force-stop{user_flag} {pkg}");
    let out = transport
        .shell(
            &device.transport_serial,
            &cmd,
            Some(Duration::from_secs(10)),
            cancel,
        )
        .await?;
    if !out.is_success() {
        return Err(crate::error::CoreError::InvalidState(format!(
            "Failed to force-stop '{pkg}': {} {}",
            out.stdout.trim(),
            out.stderr.trim()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_sdk_and_user_scoped_commands_without_hardcoding_user_zero() {
        let pkg = PackageId::parse("com.oem.bloat").ok();
        if let Some(pkg) = pkg {
            assert_eq!(
                build_action_commands(PackageAction::Disable, &pkg, 10, 34),
                vec![
                    "pm disable-user --user 10 com.oem.bloat",
                    "am force-stop --user 10 com.oem.bloat"
                ]
            );
            assert_eq!(
                build_action_commands(PackageAction::RestoreExisting, &pkg, 10, 34),
                vec!["cmd package install-existing --user 10 com.oem.bloat"]
            );
            assert_eq!(
                build_action_commands(PackageAction::RestoreExisting, &pkg, 10, 24),
                vec!["pm install-existing --user 10 com.oem.bloat"]
            );
            assert_eq!(
                build_action_commands(PackageAction::RestoreExisting, &pkg, 10, 22),
                vec!["pm unhide --user 10 com.oem.bloat"]
            );
            assert_eq!(
                build_action_commands(
                    PackageAction::UninstallForUser { keep_data: true },
                    &pkg,
                    999,
                    33
                ),
                vec!["pm uninstall -k --user 999 com.oem.bloat"]
            );
        }
    }

    #[test]
    fn parses_resolved_launcher_component_and_rejects_malformed_or_missing() {
        let pkg = PackageId::parse("com.example.demo").ok();
        if let Some(pkg) = pkg {
            assert_eq!(
                parse_resolved_launcher_component(
                    "priority=0 preferredOrder=0 match=0x108000 specificIndex=-1 isDefault=true\ncom.example.demo/.MainActivity\n",
                    &pkg
                ),
                Some("com.example.demo/.MainActivity".to_string())
            );
            assert_eq!(
                parse_resolved_launcher_component("No activity found\n", &pkg),
                None
            );
            assert_eq!(
                parse_resolved_launcher_component("com.example.demo/.Main;rm -rf /\n", &pkg),
                None
            );
            assert_eq!(
                parse_resolved_launcher_component("com.other.pkg/.Main\n", &pkg),
                None
            );

            // Dual-category resolution prefers PRIMARY (e.g. LEANBACK_LAUNCHER on TV)
            assert_eq!(
                parse_dual_resolved_launcher_component(
                    "===PRIMARY===\ncom.example.demo/.TvActivity\n===FALLBACK===\ncom.example.demo/.PhoneActivity\n",
                    &pkg
                ),
                Some("com.example.demo/.TvActivity".to_string())
            );
            // Falls back cleanly to FALLBACK when PRIMARY returns No activity found
            assert_eq!(
                parse_dual_resolved_launcher_component(
                    "===PRIMARY===\nNo activity found\n===FALLBACK===\ncom.example.demo/.PhoneActivity\n",
                    &pkg
                ),
                Some("com.example.demo/.PhoneActivity".to_string())
            );
        }
    }

    #[test]
    fn resolves_leanback_first_for_tv_and_standard_first_for_phone() {
        let mut dev = appdock_android::DeviceFingerprint {
            transport_serial: "TV1".into(),
            physical_serial: "TV1".into(),
            display_name: "Test Device".into(),
            manufacturer: "Test".into(),
            brand: "Test".into(),
            model: "M1".into(),
            market_name: None,
            android_release: "12".into(),
            sdk_int: 31,
            build_fingerprint: String::new(),
            build_display_id: String::new(),
            locale: "en-US".into(),
            rom_family: appdock_android::RomFamily::GenericAosp,
            form_factor: appdock_android::DeviceFormFactor::GoogleTv,
            capabilities: appdock_android::DeviceCapabilities::default(),
            battery_percent: None,
            connection: appdock_adb::AdbConnectionKind::WifiTcpIp,
        };
        assert_eq!(
            resolve_launcher_category_order(&dev),
            (
                "android.intent.category.LEANBACK_LAUNCHER",
                "android.intent.category.LAUNCHER"
            )
        );

        dev.form_factor = appdock_android::DeviceFormFactor::Unknown;
        dev.capabilities.has_leanback = true;
        assert_eq!(
            resolve_launcher_category_order(&dev),
            (
                "android.intent.category.LEANBACK_LAUNCHER",
                "android.intent.category.LAUNCHER"
            )
        );

        dev.form_factor = appdock_android::DeviceFormFactor::Phone;
        dev.capabilities.has_leanback = false;
        assert_eq!(
            resolve_launcher_category_order(&dev),
            (
                "android.intent.category.LAUNCHER",
                "android.intent.category.LEANBACK_LAUNCHER"
            )
        );
    }

    #[tokio::test]
    #[allow(clippy::unwrap_used, clippy::expect_used)]
    async fn launch_package_resolves_leanback_on_tv_and_falls_back_to_launcher_for_user() {
        use appdock_adb::{
            AdbDeviceEntry, AdbError, AdbResult, AdbServerInfo, AdbTransport, DeviceFeatures,
            RemoteStat, ShellOutput,
        };
        use std::future::Future;
        use std::path::Path;
        use std::pin::Pin;
        use std::sync::Mutex;

        struct MockLaunchAdb {
            cmds: Mutex<Vec<String>>,
            leanback_available: bool,
        }

        impl AdbTransport for MockLaunchAdb {
            fn ensure_server_ready<'life0, 'async_trait>(
                &'life0 self,
            ) -> Pin<Box<dyn Future<Output = AdbResult<AdbServerInfo>> + Send + 'async_trait>>
            where
                'life0: 'async_trait,
                Self: 'async_trait,
            {
                Box::pin(async {
                    Err(AdbError::Protocol {
                        context: "ensure_server_ready".to_string(),
                        detail: "unused in launch test".into(),
                    })
                })
            }

            fn list_devices<'life0, 'async_trait>(
                &'life0 self,
            ) -> Pin<Box<dyn Future<Output = AdbResult<Vec<AdbDeviceEntry>>> + Send + 'async_trait>>
            where
                'life0: 'async_trait,
                Self: 'async_trait,
            {
                Box::pin(async { Ok(Vec::new()) })
            }

            fn device_features<'life0, 'life1, 'async_trait>(
                &'life0 self,
                _serial: &'life1 str,
            ) -> Pin<Box<dyn Future<Output = AdbResult<DeviceFeatures>> + Send + 'async_trait>>
            where
                'life0: 'async_trait,
                'life1: 'async_trait,
                Self: 'async_trait,
            {
                Box::pin(async { Ok(DeviceFeatures::default()) })
            }

            fn shell<'life0, 'life1, 'life2, 'async_trait>(
                &'life0 self,
                _serial: &'life1 str,
                command: &'life2 str,
                _timeout: Option<Duration>,
                _cancel: CancellationToken,
            ) -> Pin<Box<dyn Future<Output = AdbResult<ShellOutput>> + Send + 'async_trait>>
            where
                'life0: 'async_trait,
                'life1: 'async_trait,
                'life2: 'async_trait,
                Self: 'async_trait,
            {
                let cmd_owned = command.to_string();
                self.cmds.lock().unwrap().push(cmd_owned.clone());
                let lb = self.leanback_available;
                Box::pin(async move {
                    if cmd_owned.contains("getprop ro.serialno") {
                        return Ok(ShellOutput {
                            stdout: "S1=TVSER1\nS2=TVSER1\n".into(),
                            stderr: String::new(),
                            exit_code: 0,
                            used_v2: true,
                        });
                    }
                    if cmd_owned.contains("===PRIMARY===") {
                        let stdout = if lb {
                            "===PRIMARY===\ncom.netflix.ninja/.MainActivity\n===FALLBACK===\nNo activity found\n"
                        } else {
                            "===PRIMARY===\nNo activity found\n===FALLBACK===\ncom.sideload.app/.PhoneMain\n"
                        };
                        return Ok(ShellOutput {
                            stdout: stdout.into(),
                            stderr: String::new(),
                            exit_code: 0,
                            used_v2: true,
                        });
                    }
                    Ok(ShellOutput {
                        stdout: "Starting: Intent { cmp=ok }\n".into(),
                        stderr: String::new(),
                        exit_code: 0,
                        used_v2: true,
                    })
                })
            }

            fn sync_stat<'life0, 'life1, 'life2, 'async_trait>(
                &'life0 self,
                _serial: &'life1 str,
                _remote_path: &'life2 str,
            ) -> Pin<Box<dyn Future<Output = AdbResult<Option<RemoteStat>>> + Send + 'async_trait>>
            where
                'life0: 'async_trait,
                'life1: 'async_trait,
                'life2: 'async_trait,
                Self: 'async_trait,
            {
                Box::pin(async { Ok(None) })
            }

            fn sync_send_file<'life0, 'life1, 'life2, 'life3, 'async_trait>(
                &'life0 self,
                _serial: &'life1 str,
                _local_path: &'life2 Path,
                _remote_path: &'life3 str,
                _mode: u32,
                _cancel: CancellationToken,
            ) -> Pin<Box<dyn Future<Output = AdbResult<u64>> + Send + 'async_trait>>
            where
                'life0: 'async_trait,
                'life1: 'async_trait,
                'life2: 'async_trait,
                'life3: 'async_trait,
                Self: 'async_trait,
            {
                Box::pin(async { Ok(0) })
            }

            fn sync_recv_file<'life0, 'life1, 'life2, 'life3, 'async_trait>(
                &'life0 self,
                _serial: &'life1 str,
                _remote_path: &'life2 str,
                _local_path: &'life3 Path,
                _cancel: CancellationToken,
            ) -> Pin<Box<dyn Future<Output = AdbResult<u64>> + Send + 'async_trait>>
            where
                'life0: 'async_trait,
                'life1: 'async_trait,
                'life2: 'async_trait,
                'life3: 'async_trait,
                Self: 'async_trait,
            {
                Box::pin(async { Ok(0) })
            }
        }

        let tv = appdock_android::DeviceFingerprint {
            transport_serial: "192.168.1.90:5555".into(),
            physical_serial: "TVSER1".into(),
            display_name: "Google TV".into(),
            manufacturer: "Google".into(),
            brand: "google".into(),
            model: "Chromecast".into(),
            market_name: None,
            android_release: "12".into(),
            sdk_int: 31,
            build_fingerprint: String::new(),
            build_display_id: String::new(),
            locale: "en-US".into(),
            rom_family: appdock_android::RomFamily::GenericAosp,
            form_factor: appdock_android::DeviceFormFactor::GoogleTv,
            capabilities: appdock_android::DeviceCapabilities {
                has_leanback: true,
                ..appdock_android::DeviceCapabilities::default()
            },
            battery_percent: None,
            connection: appdock_adb::AdbConnectionKind::WifiTcpIp,
        };

        // 1. TV Leanback app launches via LEANBACK_LAUNCHER scoped to user 10
        let leanback_adb = MockLaunchAdb {
            cmds: Mutex::new(Vec::new()),
            leanback_available: true,
        };
        let netflix = PackageId::parse("com.netflix.ninja").unwrap();
        launch_package(&leanback_adb, &tv, 10, &netflix, CancellationToken::new())
            .await
            .unwrap();
        let leanback_cmds = leanback_adb.cmds.lock().unwrap().clone();
        assert!(
            leanback_cmds[1].contains("LEANBACK_LAUNCHER")
                && leanback_cmds[1].contains("--user 10"),
            "must query LEANBACK_LAUNCHER first for user 10"
        );
        assert_eq!(
            leanback_cmds[2],
            "am start --user 10 -n com.netflix.ninja/.MainActivity"
        );

        // 2. Sideloaded non-Leanback app on TV falls back cleanly to standard LAUNCHER
        let fallback_adb = MockLaunchAdb {
            cmds: Mutex::new(Vec::new()),
            leanback_available: false,
        };
        let sideload = PackageId::parse("com.sideload.app").unwrap();
        launch_package(&fallback_adb, &tv, 0, &sideload, CancellationToken::new())
            .await
            .unwrap();
        let fallback_cmds = fallback_adb.cmds.lock().unwrap().clone();
        assert_eq!(
            fallback_cmds[2],
            "am start --user 0 -n com.sideload.app/.PhoneMain"
        );
    }

    #[test]
    fn single_package_parser_matches_exact_package_name_only() {
        let target = PackageId::parse("com.foo.bar").ok();
        if let Some(target) = target {
            let raw = "\
===ALL_U===
package:/system/app/BarExt/base.apk=com.foo.bar.ext
package:/system/app/Bar/base.apk=com.foo.bar
===USER3===
===INST===
package:com.foo.bar.ext
package:com.foo.bar
===DIS===
package:com.foo.bar.ext
===SYS===
package:com.foo.bar.ext
package:com.foo.bar
";
            let st = parse_single_package_state(&target, raw);
            assert_eq!(
                st,
                SinglePackageLiveState::Present {
                    origin: PackageOrigin::System,
                    state: PackageInstallState::Enabled,
                    base_apk_path: "/system/app/Bar/base.apk".to_string(),
                }
            );
        }
    }

    #[test]
    fn classify_oem_error_preserves_multiline_security_exception_reason() {
        let stderr = "Exception occurred while executing 'enable':\n\
java.lang.SecurityException: Shell cannot change component state for com.rsupport.rs.activity.rsupport.aas2/null to 1\n\
    at com.android.server.pm.PackageManagerService.setEnabledSetting(PackageManagerService.java:100)\n";
        let err = classify_oem_command_error("", stderr, 255).unwrap_or_default();
        assert!(
            err.contains("java.lang.SecurityException: Shell cannot change component state"),
            "unexpected error summary: {err}"
        );
        assert!(!err.ends_with("'enable':"));
    }
}
