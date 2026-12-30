//! Guided, safety-enforced Android TV / Google TV Launcher Wizard.
//!
//! Guarantees:
//! - Never bypasses `HardBlocklist` or `DynamicProtectionSnapshot` (`DynamicActiveLauncher` / `DynamicLastLauncher`).
//! - Verifies at least one working alternative launcher is installed, enabled, and Active Home
//!   BEFORE permitting a `PackageAction::Disable` Dry-Run plan for the stock TV launcher.
//! - Only ever proposes `Disable` (never `UninstallForUser`) so stock launcher recovery remains immediate.

use crate::error::{CoreError, CoreResult};
use appdock_android::{DeviceFingerprint, PackageInstallState, PackageOrigin, ScannedPackage};
use appdock_safety::{DynamicProtectionSnapshot, hard_block_reason_for_device};
use serde::{Deserialize, Serialize};

const KNOWN_STOCK_TV_LAUNCHERS: &[&str] = &[
    "com.google.android.tvlauncher",
    "com.google.android.apps.tv.launcherx",
    "com.google.android.leanbacklauncher",
    "com.mitv.tvhome",
    "com.tcl.tv.launcher",
    "com.sony.dtv.osat.launcher",
    "com.droidlogic.launcher",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)]
pub struct TvLauncherCandidate {
    pub package_id: String,
    pub is_stock: bool,
    pub is_active_home: bool,
    pub enabled: bool,
    pub has_leanback_launcher: bool,
    pub safety_locked: bool,
    pub lock_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TvLauncherWizardReport {
    pub is_tv_environment: bool,
    pub protection_verified: bool,
    pub unverified_domains: Vec<String>,
    pub active_launcher: Option<String>,
    pub stock_launchers: Vec<TvLauncherCandidate>,
    pub alternative_launchers: Vec<TvLauncherCandidate>,
    pub ready_to_disable_stock: bool,
    pub disable_stock_candidates: Vec<String>,
    pub blocker_reason_en: Option<String>,
    pub blocker_reason_vi: Option<String>,
    pub recovery_note_en: String,
    pub recovery_note_vi: String,
}

pub fn inspect_tv_launcher_wizard(
    device: &DeviceFingerprint,
    dynamic: &DynamicProtectionSnapshot,
    packages: &[ScannedPackage],
) -> CoreResult<TvLauncherWizardReport> {
    let is_tv = device.is_tv_environment();
    if !is_tv {
        return Err(CoreError::InvalidState(
            "TV Launcher Wizard is only available for Android TV / Google TV / TV Box devices."
                .into(),
        ));
    }

    let protection_verified =
        dynamic.health.all_mandatory_verified() && dynamic.health.tv_probes_requested;
    let unverified_domains: Vec<String> = dynamic
        .health
        .unverified_domains()
        .into_iter()
        .map(ToString::to_string)
        .collect();

    let active_launcher = dynamic
        .active_launcher
        .as_ref()
        .map(|p| p.as_str().to_string());

    let mut stock_launchers = Vec::new();
    let mut alternative_launchers = Vec::new();
    let mut disable_stock_candidates = Vec::new();

    for pkg in packages {
        let pid = pkg.package_id.as_str();
        let is_home_candidate = dynamic.all_launchers.contains(&pkg.package_id)
            || KNOWN_STOCK_TV_LAUNCHERS.contains(&pid);
        if !is_home_candidate {
            continue;
        }
        let is_stock = KNOWN_STOCK_TV_LAUNCHERS.contains(&pid)
            || (pkg.origin != PackageOrigin::User && pid.contains("launcher"));
        let is_active = active_launcher.as_deref() == Some(pid);
        let enabled = pkg.state == PackageInstallState::Enabled;
        let hard_reason = hard_block_reason_for_device(&pkg.package_id, device);
        let safety_locked = hard_reason.is_some() || is_active || !protection_verified;
        let lock_reason = hard_reason
            .map(ToString::to_string)
            .or_else(|| is_active.then(|| "Currently active Home launcher".to_string()));

        let cand = TvLauncherCandidate {
            package_id: pid.to_string(),
            is_stock,
            is_active_home: is_active,
            enabled,
            has_leanback_launcher: pkg.has_leanback_launcher,
            safety_locked,
            lock_reason,
        };
        if is_stock {
            if enabled && !safety_locked {
                disable_stock_candidates.push(pid.to_string());
            }
            stock_launchers.push(cand);
        } else if enabled {
            alternative_launchers.push(cand);
        }
    }

    let has_active_alt = alternative_launchers
        .iter()
        .any(|a| a.enabled && a.is_active_home);
    let enabled_alt_exists = alternative_launchers.iter().any(|a| a.enabled);

    let (ready_to_disable_stock, blocker_en, blocker_vi) = if !protection_verified {
        (
            false,
            Some(format!(
                "Mandatory TV protection probes unverified: {}",
                unverified_domains.join(", ")
            )),
            Some(format!(
                "Chưa xác minh đầy đủ lớp bảo vệ TV: {}",
                unverified_domains.join(", ")
            )),
        )
    } else if !enabled_alt_exists {
        (
            false,
            Some("Install and enable an alternative TV launcher (e.g., Projectivy or FLauncher) first.".into()),
            Some("Hãy cài đặt và bật một Launcher thay thế (ví dụ Projectivy hoặc FLauncher) trước.".into()),
        )
    } else if !has_active_alt {
        (
            false,
            Some("Your alternative launcher is installed, but NOT yet set as the Active Home launcher on the TV. Test opening it and set it as Home first.".into()),
            Some("Launcher thay thế đã cài nhưng CHƯA được đặt làm Màn hình chính (Active Home) trên TV. Hãy mở thử và đặt làm mặc định trước.".into()),
        )
    } else if disable_stock_candidates.is_empty() {
        (
            false,
            Some("No stock launcher is eligible to disable (already disabled or protected by Safety Engine).".into()),
            Some("Không có Launcher gốc nào cần tắt (đã tắt sẵn hoặc được Safety Engine bảo vệ).".into()),
        )
    } else {
        (true, None, None)
    };

    Ok(TvLauncherWizardReport {
        is_tv_environment: true,
        protection_verified,
        unverified_domains,
        active_launcher,
        stock_launchers,
        alternative_launchers,
        ready_to_disable_stock,
        disable_stock_candidates,
        blocker_reason_en: blocker_en,
        blocker_reason_vi: blocker_vi,
        recovery_note_en: "Wizard ONLY uses reversible Disable (never Uninstall). You can re-enable the stock launcher via AppDock Recovery or ADB anytime.".into(),
        recovery_note_vi: "Trình hướng dẫn CHỈ dùng Tắt (có thể bật lại), tuyệt đối không Gỡ bỏ. Bạn có thể bật lại launcher gốc bất cứ lúc nào.".into(),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use appdock_adb::AdbConnectionKind;
    use appdock_android::{DeviceCapabilities, DeviceFormFactor, PackageId, RomFamily};

    fn tv_dev() -> DeviceFingerprint {
        DeviceFingerprint {
            physical_serial: "TV1".into(),
            transport_serial: "TV1".into(),
            connection: AdbConnectionKind::Usb,
            manufacturer: "Google".into(),
            brand: "google".into(),
            model: "Chromecast".into(),
            market_name: None,
            android_release: "12".into(),
            sdk_int: 31,
            build_display_id: "TV".into(),
            build_fingerprint: "fp".into(),
            locale: "en-US".into(),
            rom_family: RomFamily::GenericAosp,
            form_factor: DeviceFormFactor::GoogleTv,
            capabilities: DeviceCapabilities {
                has_leanback: true,
                ..DeviceCapabilities::default()
            },
            battery_percent: None,
            display_name: "Chromecast".into(),
        }
    }

    #[test]
    fn tv_wizard_blocks_disabling_stock_when_stock_is_still_active_home() {
        let dev = tv_dev();
        let stock = PackageId::parse("com.google.android.apps.tv.launcherx").unwrap();
        let alt = PackageId::parse("com.spocky.projengmenu").unwrap();

        let mut dyn_snap = DynamicProtectionSnapshot {
            user_id: 0,
            active_launcher: Some(stock.clone()),
            ..DynamicProtectionSnapshot::default()
        };
        dyn_snap.all_launchers.insert(stock.clone());
        dyn_snap.all_launchers.insert(alt.clone());
        dyn_snap.health.launcher_verified = true;
        dyn_snap.health.ime_verified = true;
        dyn_snap.health.webview_verified = true;
        dyn_snap.health.device_policy_verified = true;
        dyn_snap.health.tv_probes_requested = true;
        dyn_snap.health.settings_verified = true;
        dyn_snap.health.tv_services_verified = true;

        let pkgs = vec![
            ScannedPackage {
                package_id: stock.clone(),
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk_path: "/system/priv-app/launcherx.apk".into(),
                has_launcher: true,
                has_leanback_launcher: true,
                apk_size_bytes: None,
            },
            ScannedPackage {
                package_id: alt.clone(),
                origin: PackageOrigin::User,
                state: PackageInstallState::Enabled,
                base_apk_path: "/data/app/projectivy.apk".into(),
                has_launcher: true,
                has_leanback_launcher: true,
                apk_size_bytes: None,
            },
        ];

        // While stock is active home, ready_to_disable_stock MUST be false!
        let r1 = inspect_tv_launcher_wizard(&dev, &dyn_snap, &pkgs).unwrap();
        assert!(!r1.ready_to_disable_stock);
        assert_eq!(r1.disable_stock_candidates, Vec::<String>::new());

        // Once alternative launcher becomes active_launcher, stock becomes eligible for Disable!
        dyn_snap.active_launcher = Some(alt);
        let r2 = inspect_tv_launcher_wizard(&dev, &dyn_snap, &pkgs).unwrap();
        assert!(r2.ready_to_disable_stock);
        assert_eq!(
            r2.disable_stock_candidates,
            vec!["com.google.android.apps.tv.launcherx"]
        );
    }
}
