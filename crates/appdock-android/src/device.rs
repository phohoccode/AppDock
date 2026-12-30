//! Read-only Android device fingerprinting and USB+Wi-Fi physical deduplication.
//!
//! Single-round-trip `getprop` probing pattern and `physical_serial` separation
//! adapted from iDock (`crates/idock-android/src/device.rs`, MIT OR Apache-2.0)
//! and extended with ROM family, build fingerprint, and device locale probing.

use crate::error::{AndroidError, AndroidResult};
use appdock_adb::{AdbConnectionKind, AdbDeviceEntry, AdbDeviceState, AdbTransport};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RomFamily {
    Pixel,
    OneUi,
    HyperOs,
    Miui,
    ColorOs,
    OxygenOs,
    RealmeUi,
    OriginOs,
    FuntouchOs,
    MagicOs,
    Emui,
    LineageOs,
    GenericAosp,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DeviceFormFactor {
    Phone,
    Tablet,
    AndroidTv,
    GoogleTv,
    TvBox,
    #[default]
    Unknown,
}

impl DeviceFormFactor {
    pub const fn is_tv(self) -> bool {
        matches!(self, Self::AndroidTv | Self::GoogleTv | Self::TvBox)
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Phone => "phone",
            Self::Tablet => "tablet",
            Self::AndroidTv => "androidTv",
            Self::GoogleTv => "googleTv",
            Self::TvBox => "tvBox",
            Self::Unknown => "unknown",
        }
    }
}

/// Directly observed device hardware & software capabilities from read-only ADB probes.
/// Fields typed `Option<bool>` remain `None` when not directly observed — never inferred
/// solely from SDK version or camera presence.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct DeviceCapabilities {
    #[serde(default)]
    pub features_probed: bool,
    #[serde(default)]
    pub has_leanback: bool,
    #[serde(default)]
    pub has_live_tv: bool,
    #[serde(default)]
    pub has_tv_tuner: bool,
    #[serde(default)]
    pub has_hdmi_cec: bool,
    #[serde(default)]
    pub has_touchscreen: bool,
    #[serde(default)]
    pub has_telephony: bool,
    #[serde(default)]
    pub has_camera: bool,
    #[serde(default)]
    pub has_ethernet: bool,
    #[serde(default)]
    pub has_battery: Option<bool>,
    #[serde(default)]
    pub supports_wireless_adb_tls: Option<bool>,
    #[serde(default)]
    pub supports_qr_pairing: Option<bool>,
    #[serde(default)]
    pub supports_private_dns: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceFingerprint {
    /// Transport-level ADB serial (`R58M...`, `192.168.x.y:5555`, or `adb-..._adb-tls-connect`).
    pub transport_serial: String,
    /// Canonical hardware serial (`ro.serialno` / `ro.boot.serialno`) for deduplication
    /// and target binding.
    pub physical_serial: String,
    pub display_name: String,
    pub manufacturer: String,
    pub brand: String,
    pub model: String,
    pub market_name: Option<String>,
    pub android_release: String,
    pub sdk_int: u32,
    pub build_fingerprint: String,
    pub build_display_id: String,
    pub locale: String,
    pub rom_family: RomFamily,
    #[serde(default)]
    pub form_factor: DeviceFormFactor,
    #[serde(default)]
    pub capabilities: DeviceCapabilities,
    pub battery_percent: Option<u8>,
    pub connection: AdbConnectionKind,
}

impl DeviceFingerprint {
    /// Returns `true` when either the detected form factor OR observed TV hardware/software
    /// capabilities indicate an Android TV / Google TV / TV Box environment.
    pub const fn is_tv_environment(&self) -> bool {
        self.form_factor.is_tv()
            || self.capabilities.has_leanback
            || self.capabilities.has_live_tv
            || self.capabilities.has_tv_tuner
            || self.capabilities.has_hdmi_cec
    }
}

/// Deduplicated view of a physical Android device that may be attached simultaneously
/// over USB and Wireless ADB.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogicalDevice {
    pub primary: DeviceFingerprint,
    pub secondary_transports: Vec<String>,
}

/// Probes immutable device properties, ROM indicators, locale, and battery level
/// in a single read-only shell round-trip.
pub async fn probe_device_fingerprint<T: AdbTransport + ?Sized>(
    transport: &T,
    entry: &AdbDeviceEntry,
    cancel: CancellationToken,
) -> AndroidResult<DeviceFingerprint> {
    if entry.state != AdbDeviceState::Device {
        return Err(AndroidError::DeviceNotReady {
            serial: entry.serial.clone(),
            state: format!("{:?}", entry.state),
        });
    }

    let probe_cmd = concat!(
        "echo SERIAL=$(getprop ro.serialno);",
        "echo BOOTSER=$(getprop ro.boot.serialno);",
        "echo MFR=$(getprop ro.product.manufacturer);",
        "echo BRAND=$(getprop ro.product.brand);",
        "echo MODEL=$(getprop ro.product.model);",
        "echo MKT=$(getprop ro.product.marketname);",
        "echo OPPO_MKT=$(getprop ro.vendor.oplus.market.name);",
        "echo REL=$(getprop ro.build.version.release);",
        "echo SDK=$(getprop ro.build.version.sdk);",
        "echo FP=$(getprop ro.build.fingerprint);",
        "echo DISP=$(getprop ro.build.display.id);",
        "echo LOCALE=$(getprop persist.sys.locale);",
        "echo PROPLOC=$(getprop ro.product.locale);",
        "echo CHARS=$(getprop ro.build.characteristics);",
        "echo ONEUI=$(getprop ro.build.version.oneui);",
        "echo MIUI=$(getprop ro.miui.ui.version.name);",
        "echo HYPER=$(getprop ro.mi.os.version.name);",
        "echo COLOROS=$(getprop ro.build.version.oplusrom);",
        "echo COLOROS_OLD=$(getprop ro.build.version.opporom);",
        "echo OXYGEN=$(getprop ro.oxygen.version);",
        "echo REALME=$(getprop ro.build.version.realmeui);",
        "echo LINEAGE=$(getprop ro.lineage.version);",
        "echo EMUI=$(getprop ro.build.version.emui);",
        "echo MAGIC=$(getprop ro.build.version.magic);",
        "echo VIVO=$(getprop ro.vivo.os.name);",
        "echo ADB_TLS=$(getprop persist.adb.tls_server.enable);",
        "echo PDNS=$(settings get global private_dns_mode 2>/dev/null);",
        "echo ===FEATURES===; pm list features 2>/dev/null;",
        "echo ===HOME===; cmd package resolve-activity --brief -a android.intent.action.MAIN -c android.intent.category.HOME 2>/dev/null;",
        "echo ===WM===; wm size 2>/dev/null; wm density 2>/dev/null;",
        "echo ===BATTERY===; dumpsys battery 2>/dev/null | grep -E 'present:|level:'"
    );

    let out = transport
        .shell(&entry.serial, probe_cmd, None, cancel)
        .await?;
    Ok(parse_device_probe(&out.stdout, entry))
}

/// Parses the stdout of [`probe_device_fingerprint`] into a [`DeviceFingerprint`].
pub fn parse_device_probe(raw: &str, entry: &AdbDeviceEntry) -> DeviceFingerprint {
    #[derive(Clone, Copy)]
    enum Section {
        Props,
        Features,
        Home,
        Wm,
        Battery,
    }

    let mut sec = Section::Props;
    let mut kv: BTreeMap<&str, String> = BTreeMap::new();
    let mut battery_level: Option<u8> = None;
    let mut battery_present: Option<bool> = None;
    let mut caps = DeviceCapabilities::default();
    let mut has_television_feature = false;
    let mut active_home_pkg: Option<String> = None;
    let mut wm_size: Option<(u32, u32)> = None;
    let mut wm_density: Option<u32> = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        match trimmed {
            "===FEATURES===" => {
                sec = Section::Features;
                continue;
            }
            "===HOME===" => {
                sec = Section::Home;
                continue;
            }
            "===WM===" => {
                sec = Section::Wm;
                continue;
            }
            "===BATTERY===" => {
                sec = Section::Battery;
                continue;
            }
            _ => {}
        }

        if trimmed.is_empty() {
            continue;
        }

        match sec {
            Section::Props => {
                if let Some(level) = trimmed.strip_prefix("level:") {
                    battery_level = level.trim().parse::<u8>().ok().map(|b| b.min(100));
                    continue;
                }
                if let Some(pres) = trimmed.strip_prefix("present:") {
                    match pres.trim().to_ascii_lowercase().as_str() {
                        "true" => battery_present = Some(true),
                        "false" => battery_present = Some(false),
                        _ => {}
                    }
                    continue;
                }
                if let Some((k, v)) = trimmed.split_once('=') {
                    let val = v.trim();
                    if !val.is_empty() {
                        kv.insert(k.trim(), val.to_string());
                    }
                }
            }
            Section::Features => {
                let Some(feat_raw) = trimmed.strip_prefix("feature:") else {
                    continue;
                };
                caps.features_probed = true;
                let feat = feat_raw.split('=').next().unwrap_or(feat_raw).trim();
                match feat {
                    "android.software.leanback" | "android.software.leanback_only" => {
                        caps.has_leanback = true;
                    }
                    "android.hardware.type.television" => {
                        has_television_feature = true;
                    }
                    "android.software.live_tv" => {
                        caps.has_live_tv = true;
                    }
                    "android.hardware.tv.tuner" => {
                        caps.has_tv_tuner = true;
                    }
                    "android.hardware.hdmi.cec" => {
                        caps.has_hdmi_cec = true;
                    }
                    "android.hardware.touchscreen" => {
                        caps.has_touchscreen = true;
                    }
                    "android.hardware.telephony" => {
                        caps.has_telephony = true;
                    }
                    "android.hardware.camera"
                    | "android.hardware.camera.any"
                    | "android.hardware.camera.front" => {
                        caps.has_camera = true;
                    }
                    "android.hardware.ethernet" => {
                        caps.has_ethernet = true;
                    }
                    _ => {}
                }
            }
            Section::Home => {
                if active_home_pkg.is_none()
                    && let Some(pkg) = parse_home_component_pkg(trimmed)
                {
                    active_home_pkg = Some(pkg);
                }
            }
            Section::Wm => {
                if let Some(rest) = trimmed
                    .strip_prefix("Override size:")
                    .or_else(|| trimmed.strip_prefix("Physical size:"))
                {
                    if let Some((w_s, h_s)) = rest.trim().split_once('x')
                        && let (Ok(w), Ok(h)) =
                            (w_s.trim().parse::<u32>(), h_s.trim().parse::<u32>())
                        && w > 0
                        && h > 0
                    {
                        wm_size = Some((w, h));
                    }
                } else if let Some(rest) = trimmed
                    .strip_prefix("Override density:")
                    .or_else(|| trimmed.strip_prefix("Physical density:"))
                    && let Ok(d) = rest.trim().parse::<u32>()
                    && d > 0
                {
                    wm_density = Some(d);
                }
            }
            Section::Battery => {
                if let Some(level) = trimmed.strip_prefix("level:") {
                    battery_level = level.trim().parse::<u8>().ok().map(|b| b.min(100));
                } else if let Some(pres) = trimmed.strip_prefix("present:") {
                    match pres.trim().to_ascii_lowercase().as_str() {
                        "true" => battery_present = Some(true),
                        "false" => battery_present = Some(false),
                        _ => {}
                    }
                }
            }
        }
    }

    let get = |k: &str| kv.get(k).cloned();

    let physical_serial = get("SERIAL")
        .or_else(|| get("BOOTSER"))
        .filter(|s| !s.eq_ignore_ascii_case("unknown"))
        .unwrap_or_else(|| entry.serial.clone());

    let manufacturer = get("MFR").unwrap_or_default();
    let brand = get("BRAND").unwrap_or_else(|| manufacturer.clone());
    let model = get("MODEL")
        .or_else(|| entry.model.clone())
        .unwrap_or_else(|| "Android Device".to_string());
    let market_name = get("MKT").or_else(|| get("OPPO_MKT"));
    let preferred_name = market_name.as_deref().unwrap_or(&model);

    let display_name = if !manufacturer.is_empty()
        && !preferred_name
            .to_ascii_lowercase()
            .starts_with(&manufacturer.to_ascii_lowercase())
    {
        format!("{manufacturer} {preferred_name}")
    } else {
        preferred_name.to_string()
    };

    let sdk_int = get("SDK").and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    let android_release = get("REL").unwrap_or_else(|| "?".to_string());
    let build_fingerprint = get("FP").unwrap_or_default();
    let build_display_id = get("DISP").unwrap_or_default();
    let locale = get("LOCALE")
        .or_else(|| get("PROPLOC"))
        .unwrap_or_else(|| "en-US".to_string());

    let rom_family = detect_rom_family(&manufacturer, &brand, &kv);

    caps.has_battery = battery_present;
    // On AC-powered TVs/TV Boxes reporting `present: false` with dummy `level: 100`, do not show fake 100% battery.
    let battery_percent = if battery_present == Some(false) {
        None
    } else {
        battery_level
    };

    // Directly observed capabilities only (NEVER infer TLS / QR / Private DNS solely from SDK or camera).
    caps.supports_private_dns = match get("PDNS").as_deref().map(str::trim) {
        Some("off" | "opportunistic" | "hostname") => Some(true),
        _ if sdk_int > 0 && sdk_int < 28 => Some(false),
        _ => None,
    };

    let tls_prop_enabled = get("ADB_TLS")
        .as_deref()
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
    caps.supports_wireless_adb_tls =
        if entry.connection == AdbConnectionKind::WifiTls || tls_prop_enabled {
            Some(true)
        } else if sdk_int > 0 && sdk_int < 30 {
            Some(false)
        } else {
            None
        };

    let smallest_width_dp = match (wm_size, wm_density) {
        (Some((w, h)), Some(d)) if d > 0 => Some((f64::from(w.min(h)) * 160.0) / f64::from(d)),
        _ => None,
    };

    let characteristics = get("CHARS").unwrap_or_default();
    let form_factor = detect_device_form_factor(
        &characteristics,
        has_television_feature,
        active_home_pkg.as_deref(),
        smallest_width_dp,
        &caps,
    );

    // QR pairing is provably unsupported if TLS debugging is unsupported or no camera exists;
    // otherwise keep `None` (never assume supported solely from SDK + camera).
    caps.supports_qr_pairing = if caps.supports_wireless_adb_tls == Some(false)
        || (caps.features_probed && !caps.has_camera)
    {
        Some(false)
    } else {
        None
    };

    DeviceFingerprint {
        transport_serial: entry.serial.clone(),
        physical_serial,
        display_name,
        manufacturer,
        brand,
        model,
        market_name,
        android_release,
        sdk_int,
        build_fingerprint,
        build_display_id,
        locale,
        rom_family,
        form_factor,
        capabilities: caps,
        battery_percent,
        connection: entry.connection,
    }
}

fn parse_home_component_pkg(line: &str) -> Option<String> {
    for tok in line.split_whitespace() {
        if let Some((pkg, cls)) = tok.split_once('/')
            && !pkg.is_empty()
            && !cls.is_empty()
            && pkg.contains('.')
            && pkg
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_'))
        {
            return Some(pkg.to_string());
        }
    }
    None
}

/// Strictly evidence-based form factor classification using Android system properties,
/// `pm list features`, active Home launcher, and display smallest-width (`sw`).
/// Never relies solely on manufacturer/model names and falls back to `Unknown` when evidence is weak.
fn detect_device_form_factor(
    characteristics: &str,
    has_television_feature: bool,
    active_home_pkg: Option<&str>,
    smallest_width_dp: Option<f64>,
    caps: &DeviceCapabilities,
) -> DeviceFormFactor {
    let char_tokens: Vec<String> = characteristics
        .split(',')
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    let char_tv = char_tokens.iter().any(|c| c == "tv");
    let char_tablet = char_tokens.iter().any(|c| c == "tablet");

    let is_google_tv_launcher = active_home_pkg == Some("com.google.android.apps.tv.launcherx");
    let is_android_tv_launcher = matches!(
        active_home_pkg,
        Some("com.google.android.tvlauncher" | "com.google.android.leanbacklauncher")
    );

    let has_strong_tv_signal = caps.has_leanback
        || has_television_feature
        || is_google_tv_launcher
        || is_android_tv_launcher;

    if has_strong_tv_signal {
        if is_google_tv_launcher {
            return DeviceFormFactor::GoogleTv;
        }
        if caps.has_live_tv || caps.has_tv_tuner {
            return DeviceFormFactor::AndroidTv;
        }
        if caps.features_probed {
            // Certified TV Box / streaming dongle: Leanback/TV UI without Live TV tuner hardware,
            // corroborated by AC power, HDMI-CEC, Ethernet, or non-touch/non-telephony hardware.
            let box_corroborated = caps.has_battery == Some(false)
                || caps.has_hdmi_cec
                || caps.has_ethernet
                || (!caps.has_touchscreen && !caps.has_telephony);
            if box_corroborated {
                return DeviceFormFactor::TvBox;
            }
        }
        return DeviceFormFactor::Unknown;
    }

    // Uncertified AOSP TV Box (missing leanback/television feature): require strong multi-signal
    // hardware evidence (no touchscreen, no telephony, no battery, plus HDMI-CEC or Ethernet).
    if caps.features_probed
        && !caps.has_touchscreen
        && !caps.has_telephony
        && caps.has_battery == Some(false)
        && (caps.has_hdmi_cec || caps.has_ethernet || char_tv)
    {
        return DeviceFormFactor::TvBox;
    }

    if char_tv {
        // `ro.build.characteristics=tv` alone without features or launcher confirmation -> Unknown.
        return DeviceFormFactor::Unknown;
    }

    if char_tablet
        || (caps.features_probed
            && caps.has_touchscreen
            && smallest_width_dp.is_some_and(|sw| sw >= 600.0))
    {
        return DeviceFormFactor::Tablet;
    }

    if caps.has_telephony
        || (caps.features_probed
            && caps.has_touchscreen
            && smallest_width_dp.is_some_and(|sw| sw < 600.0))
        || (caps.features_probed
            && caps.has_touchscreen
            && caps.has_battery == Some(true)
            && smallest_width_dp.is_none())
    {
        return DeviceFormFactor::Phone;
    }

    DeviceFormFactor::Unknown
}

fn detect_rom_family(manufacturer: &str, brand: &str, kv: &BTreeMap<&str, String>) -> RomFamily {
    if kv.contains_key("LINEAGE") {
        return RomFamily::LineageOs;
    }
    if kv.contains_key("ONEUI") {
        return RomFamily::OneUi;
    }
    if kv.contains_key("HYPER") {
        return RomFamily::HyperOs;
    }
    if kv.contains_key("MIUI") {
        return RomFamily::Miui;
    }
    if kv.contains_key("REALME") {
        return RomFamily::RealmeUi;
    }
    if kv.contains_key("OXYGEN") {
        return RomFamily::OxygenOs;
    }
    if kv.contains_key("COLOROS") || kv.contains_key("COLOROS_OLD") {
        return RomFamily::ColorOs;
    }
    if kv.contains_key("MAGIC") {
        return RomFamily::MagicOs;
    }
    if kv.contains_key("EMUI") {
        return RomFamily::Emui;
    }
    if let Some(vivo) = kv.get("VIVO") {
        if vivo.to_ascii_lowercase().contains("origin") {
            return RomFamily::OriginOs;
        }
        return RomFamily::FuntouchOs;
    }

    let mfr = manufacturer.to_ascii_lowercase();
    let br = brand.to_ascii_lowercase();
    if mfr.contains("google") || br == "google" {
        RomFamily::Pixel
    } else if mfr.contains("samsung") {
        RomFamily::OneUi
    } else if mfr.contains("oppo") {
        RomFamily::ColorOs
    } else if mfr.contains("oneplus") {
        RomFamily::OxygenOs
    } else if mfr.contains("realme") {
        RomFamily::RealmeUi
    } else {
        RomFamily::GenericAosp
    }
}

/// Deduplicates multiple ADB transports pointing to the same physical device (`physical_serial`),
/// preferring USB over Wi-Fi as the primary transport.
pub fn deduplicate_devices(devices: Vec<DeviceFingerprint>) -> Vec<LogicalDevice> {
    let mut by_physical: BTreeMap<String, Vec<DeviceFingerprint>> = BTreeMap::new();
    for dev in devices {
        by_physical
            .entry(dev.physical_serial.clone())
            .or_default()
            .push(dev);
    }

    by_physical
        .into_values()
        .filter_map(|mut group| {
            group.sort_by_key(|d| match d.connection {
                AdbConnectionKind::Usb => 0u8,
                AdbConnectionKind::WifiTls => 1u8,
                AdbConnectionKind::WifiTcpIp => 2u8,
            });
            let mut it = group.into_iter();
            let primary = it.next()?;
            let secondary_transports = it.map(|d| d.transport_serial).collect();
            Some(LogicalDevice {
                primary,
                secondary_transports,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_coloros_device_probe_and_deduplicates_usb_wifi() {
        let probe = "\
SERIAL=ABC123456
MFR=OPPO
BRAND=OPPO
MODEL=CPH2251
OPPO_MKT=OPPO Reno6 5G
REL=13
SDK=33
FP=OPPO/CPH2251/OP4F83L1:13/TP1A.220905.001/S.123:user/release-keys
DISP=CPH2251_11_F.45
LOCALE=vi-VN
COLOROS=V13.1
  level: 78
";
        let wifi_entry = AdbDeviceEntry {
            serial: "192.168.2.194:5555".into(),
            state: AdbDeviceState::Device,
            connection: AdbConnectionKind::WifiTcpIp,
            model: Some("CPH2251".into()),
            device_codename: Some("OP4F83L1".into()),
            product: Some("CPH2251T2".into()),
            transport_id: Some("5".into()),
        };
        let usb_entry = AdbDeviceEntry {
            serial: "ABC123456".into(),
            state: AdbDeviceState::Device,
            connection: AdbConnectionKind::Usb,
            model: Some("CPH2251".into()),
            device_codename: Some("OP4F83L1".into()),
            product: Some("CPH2251T2".into()),
            transport_id: Some("1".into()),
        };

        let d_wifi = parse_device_probe(probe, &wifi_entry);
        let d_usb = parse_device_probe(probe, &usb_entry);
        assert_eq!(d_wifi.rom_family, RomFamily::ColorOs);
        assert_eq!(d_wifi.sdk_int, 33);
        assert_eq!(d_wifi.locale, "vi-VN");
        assert_eq!(d_wifi.battery_percent, Some(78));
        assert_eq!(d_wifi.display_name, "OPPO Reno6 5G");

        let deduped = deduplicate_devices(vec![d_wifi, d_usb]);
        assert_eq!(deduped.len(), 1);
        assert_eq!(deduped[0].primary.connection, AdbConnectionKind::Usb);
        assert_eq!(
            deduped[0].secondary_transports,
            vec!["192.168.2.194:5555".to_string()]
        );
        // Legacy probe without features/characteristics falls back safely to Unknown
        assert_eq!(deduped[0].primary.form_factor, DeviceFormFactor::Unknown);
    }

    fn dummy_entry(serial: &str, conn: AdbConnectionKind) -> AdbDeviceEntry {
        AdbDeviceEntry {
            serial: serial.into(),
            state: AdbDeviceState::Device,
            connection: conn,
            model: None,
            device_codename: None,
            product: None,
            transport_id: Some("1".into()),
        }
    }

    #[test]
    fn detects_google_tv_android_tv_tv_box_tablet_phone_and_unknown_strictly_from_evidence() {
        // 1. Google TV (Chromecast / Google TV Sony/TCL): leanback + launcherx
        let gtv_probe = "\
SERIAL=GTV001
MFR=Google
MODEL=Chromecast
REL=12
SDK=31
CHARS=tv,nosdcard
PDNS=off
===FEATURES===
feature:android.software.leanback
feature:android.hardware.type.television
feature:android.hardware.hdmi.cec
===HOME===
com.google.android.apps.tv.launcherx/.home.HomeActivity
===WM===
Physical size: 1920x1080
Physical density: 320
===BATTERY===
  present: false
  level: 100
";
        let gtv = parse_device_probe(
            gtv_probe,
            &dummy_entry("192.168.1.50:5555", AdbConnectionKind::WifiTcpIp),
        );
        assert_eq!(gtv.form_factor, DeviceFormFactor::GoogleTv);
        assert!(gtv.is_tv_environment());
        assert_eq!(gtv.capabilities.has_battery, Some(false));
        assert_eq!(gtv.battery_percent, None);
        assert_eq!(gtv.capabilities.supports_private_dns, Some(true));
        // SDK 31 without observed TLS/camera: TLS stays None (not guessed from SDK), QR is Some(false) (no camera)
        assert_eq!(gtv.capabilities.supports_wireless_adb_tls, None);
        assert_eq!(gtv.capabilities.supports_qr_pairing, Some(false));

        // 2. Android TV (with live_tv & tuner hardware)
        let atv_probe = "\
SERIAL=SONYTV01
MFR=Sony
MODEL=BRAVIA 4K UR3
REL=11
SDK=30
CHARS=tv
===FEATURES===
feature:android.software.leanback
feature:android.software.live_tv
feature:android.hardware.tv.tuner
feature:android.hardware.hdmi.cec
===HOME===
com.google.android.tvlauncher/.MainActivity
===BATTERY===
  present: false
";
        let atv = parse_device_probe(
            atv_probe,
            &dummy_entry("192.168.1.51:5555", AdbConnectionKind::WifiTcpIp),
        );
        assert_eq!(atv.form_factor, DeviceFormFactor::AndroidTv);
        assert!(atv.is_tv_environment());
        assert_eq!(atv.capabilities.supports_private_dns, None);

        // 3. Certified TV Box (Leanback, no live_tv/tuner, AC powered)
        let box_probe = "\
SERIAL=MIBOX01
MFR=Xiaomi
MODEL=MIBOX4
REL=9
SDK=28
CHARS=tv
===FEATURES===
feature:android.software.leanback
feature:android.hardware.type.television
feature:android.hardware.hdmi.cec
===HOME===
com.google.android.tvlauncher/.MainActivity
===BATTERY===
  present: false
";
        let tvbox = parse_device_probe(
            box_probe,
            &dummy_entry("192.168.1.52:5555", AdbConnectionKind::WifiTcpIp),
        );
        assert_eq!(tvbox.form_factor, DeviceFormFactor::TvBox);
        assert!(tvbox.is_tv_environment());
        assert_eq!(tvbox.capabilities.supports_wireless_adb_tls, Some(false));

        // 4. Uncertified AOSP TV Box (no leanback, no touchscreen/telephony/battery, has ethernet)
        let aosp_box = "\
SERIAL=AOSPBOX01
MFR=Generic
MODEL=X96Max
REL=11
SDK=30
===FEATURES===
feature:android.hardware.ethernet
feature:android.hardware.hdmi.cec
===BATTERY===
  present: false
";
        let ubox = parse_device_probe(
            aosp_box,
            &dummy_entry("192.168.1.53:5555", AdbConnectionKind::WifiTcpIp),
        );
        assert_eq!(ubox.form_factor, DeviceFormFactor::TvBox);
        assert!(ubox.is_tv_environment());

        // 5. Tablet (touchscreen + sw >= 600dp)
        let tab_probe = "\
SERIAL=TAB01
MFR=Samsung
MODEL=SM-X700
REL=14
SDK=34
CHARS=tablet
===FEATURES===
feature:android.hardware.touchscreen
feature:android.hardware.camera.any
===WM===
Physical size: 2560x1600
Physical density: 280
===BATTERY===
  present: true
  level: 82
";
        let tab = parse_device_probe(tab_probe, &dummy_entry("TAB01", AdbConnectionKind::Usb));
        assert_eq!(tab.form_factor, DeviceFormFactor::Tablet);
        assert!(!tab.is_tv_environment());
        assert_eq!(tab.battery_percent, Some(82));
        // Even with SDK 34 + camera, TLS and QR are NOT blindly assumed Some(true)
        assert_eq!(tab.capabilities.supports_wireless_adb_tls, None);
        assert_eq!(tab.capabilities.supports_qr_pairing, None);

        // 6. Phone (telephony + touchscreen + sw < 600dp)
        let phone_probe = "\
SERIAL=PHN01
MFR=OPPO
MODEL=CPH2251
REL=13
SDK=33
PDNS=opportunistic
ADB_TLS=1
===FEATURES===
feature:android.hardware.touchscreen
feature:android.hardware.telephony
feature:android.hardware.camera.any
===WM===
Physical size: 1080x2400
Physical density: 480
===BATTERY===
  present: true
  level: 65
";
        let phn = parse_device_probe(phone_probe, &dummy_entry("PHN01", AdbConnectionKind::Usb));
        assert_eq!(phn.form_factor, DeviceFormFactor::Phone);
        assert!(!phn.is_tv_environment());
        assert_eq!(phn.capabilities.supports_wireless_adb_tls, Some(true));
        assert_eq!(phn.capabilities.supports_private_dns, Some(true));

        // 7. Brand/model says "Smart TV" but zero system feature/launcher evidence -> MUST stay Unknown!
        let fake_brand_only = "\
SERIAL=UNK01
MFR=Sony
MODEL=BRAVIA Smart TV Box
REL=12
SDK=31
";
        let unk = parse_device_probe(
            fake_brand_only,
            &dummy_entry("UNK01", AdbConnectionKind::Usb),
        );
        assert_eq!(unk.form_factor, DeviceFormFactor::Unknown);
        assert!(!unk.is_tv_environment());
    }
}
