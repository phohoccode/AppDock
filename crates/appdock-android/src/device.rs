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
    pub battery_percent: Option<u8>,
    pub connection: AdbConnectionKind,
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
        "dumpsys battery 2>/dev/null | grep -m1 'level:'"
    );

    let out = transport
        .shell(&entry.serial, probe_cmd, None, cancel)
        .await?;
    Ok(parse_device_probe(&out.stdout, entry))
}

/// Parses the stdout of [`probe_device_fingerprint`] into a [`DeviceFingerprint`].
pub fn parse_device_probe(raw: &str, entry: &AdbDeviceEntry) -> DeviceFingerprint {
    let mut kv: BTreeMap<&str, String> = BTreeMap::new();
    let mut battery = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(level) = trimmed.strip_prefix("level:") {
            battery = level.trim().parse::<u8>().ok().map(|b| b.min(100));
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let val = v.trim();
            if !val.is_empty() {
                kv.insert(k.trim(), val.to_string());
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
        battery_percent: battery,
        connection: entry.connection,
    }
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
    }
}
