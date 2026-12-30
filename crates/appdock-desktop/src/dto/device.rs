//! Device, user profile, wireless pairing, storage/risk, and OTA drift DTOs.

use appdock_adb::{AdbConnectionKind, AdbServerInfo, WirelessAdbService, WirelessServiceKind};
use appdock_android::{
    AndroidUser, DeviceCapabilities, DeviceFingerprint, DeviceRiskSignals, LogicalDevice,
    PackageStorageBytes, StorageOverview,
};
use appdock_core::{CuratedProfileSummary, UpdateCheckResult};
use appdock_safety::DynamicProtectionSnapshot;
use serde::Serialize;
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfoDto {
    pub addr: String,
    pub protocol_version: u32,
    pub ownership: String,
}

impl From<&AdbServerInfo> for ServerInfoDto {
    fn from(s: &AdbServerInfo) -> Self {
        Self {
            addr: s.addr.clone(),
            protocol_version: s.protocol_version,
            ownership: format!("{:?}", s.ownership),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)]
pub struct DeviceCapabilitiesDto {
    pub features_probed: bool,
    pub has_leanback: bool,
    pub has_live_tv: bool,
    pub has_tv_tuner: bool,
    pub has_hdmi_cec: bool,
    pub has_touchscreen: bool,
    pub has_telephony: bool,
    pub has_camera: bool,
    pub has_ethernet: bool,
    pub has_battery: Option<bool>,
    pub supports_wireless_adb_tls: Option<bool>,
    pub supports_qr_pairing: Option<bool>,
    pub supports_private_dns: Option<bool>,
}

impl From<&DeviceCapabilities> for DeviceCapabilitiesDto {
    fn from(c: &DeviceCapabilities) -> Self {
        Self {
            features_probed: c.features_probed,
            has_leanback: c.has_leanback,
            has_live_tv: c.has_live_tv,
            has_tv_tuner: c.has_tv_tuner,
            has_hdmi_cec: c.has_hdmi_cec,
            has_touchscreen: c.has_touchscreen,
            has_telephony: c.has_telephony,
            has_camera: c.has_camera,
            has_ethernet: c.has_ethernet,
            has_battery: c.has_battery,
            supports_wireless_adb_tls: c.supports_wireless_adb_tls,
            supports_qr_pairing: c.supports_qr_pairing,
            supports_private_dns: c.supports_private_dns,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceDto {
    pub physical_serial: String,
    pub transport_serial: String,
    pub display_name: String,
    pub manufacturer: String,
    pub model: String,
    pub android_release: String,
    pub sdk_int: u32,
    pub connection: &'static str,
    pub form_factor: &'static str,
    pub is_tv_environment: bool,
    pub capabilities: DeviceCapabilitiesDto,
}

impl From<&DeviceFingerprint> for DeviceDto {
    fn from(d: &DeviceFingerprint) -> Self {
        let connection = match d.connection {
            AdbConnectionKind::Usb => "usb",
            AdbConnectionKind::WifiTcpIp => "wifi",
            AdbConnectionKind::WifiTls => "wifiTls",
        };
        Self {
            physical_serial: d.physical_serial.clone(),
            transport_serial: d.transport_serial.clone(),
            display_name: d.display_name.clone(),
            manufacturer: d.manufacturer.clone(),
            model: d.model.clone(),
            android_release: d.android_release.clone(),
            sdk_int: d.sdk_int,
            connection,
            form_factor: d.form_factor.as_str(),
            is_tv_environment: d.is_tv_environment(),
            capabilities: DeviceCapabilitiesDto::from(&d.capabilities),
        }
    }
}

impl From<&LogicalDevice> for DeviceDto {
    fn from(d: &LogicalDevice) -> Self {
        Self::from(&d.primary)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserDto {
    pub id: u32,
    pub name: String,
    pub accessible: bool,
}

impl From<&AndroidUser> for UserDto {
    fn from(u: &AndroidUser) -> Self {
        Self {
            id: u.id,
            name: u.name.clone(),
            accessible: u.accessible,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamicProtectionDto {
    pub all_mandatory_verified: bool,
    pub unverified_domains: Vec<String>,
    pub active_launcher: Option<String>,
    pub active_ime: Option<String>,
    pub active_webview: Option<String>,
}

impl From<&DynamicProtectionSnapshot> for DynamicProtectionDto {
    fn from(d: &DynamicProtectionSnapshot) -> Self {
        Self {
            all_mandatory_verified: d.health.all_mandatory_verified(),
            unverified_domains: d
                .health
                .unverified_domains()
                .into_iter()
                .map(String::from)
                .collect(),
            active_launcher: d.active_launcher.as_ref().map(|p| p.as_str().to_string()),
            active_ime: d.active_ime.as_ref().map(|p| p.as_str().to_string()),
            active_webview: d.active_webview.as_ref().map(|p| p.as_str().to_string()),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageOverviewDto {
    pub supported: bool,
    pub packages: std::collections::HashMap<String, PackageStorageBytes>,
    pub data_free_kb: Option<u64>,
    pub data_total_kb: Option<u64>,
}

impl From<StorageOverview> for StorageOverviewDto {
    fn from(s: StorageOverview) -> Self {
        Self {
            supported: s.supported,
            packages: s.packages,
            data_free_kb: s.data_free_kb,
            data_total_kb: s.data_total_kb,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RiskSignalsDto {
    pub accessibility_packages: Vec<String>,
    pub notification_listener_packages: Vec<String>,
    pub device_admin_packages: Vec<String>,
}

impl From<&DeviceRiskSignals> for RiskSignalsDto {
    fn from(s: &DeviceRiskSignals) -> Self {
        Self {
            accessibility_packages: s.accessibility_packages.iter().cloned().collect(),
            notification_listener_packages: s
                .notification_listener_packages
                .iter()
                .cloned()
                .collect(),
            device_admin_packages: s.device_admin_packages.iter().cloned().collect(),
        }
    }
}

#[allow(dead_code)]
pub type _CuratedProfileReexport = CuratedProfileSummary;
#[allow(dead_code)]
pub type _UpdateCheckReexport = UpdateCheckResult;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WirelessServiceDto {
    pub instance_name: String,
    pub ip: String,
    pub port: u16,
    pub endpoint: String,
    pub kind: &'static str,
}

impl From<&WirelessAdbService> for WirelessServiceDto {
    fn from(s: &WirelessAdbService) -> Self {
        Self {
            instance_name: s.instance_name.clone(),
            ip: s.ip.to_string(),
            port: s.port,
            endpoint: s.endpoint(),
            kind: match s.kind {
                WirelessServiceKind::TlsConnect => "tlsConnect",
                WirelessServiceKind::TlsPairing => "tlsPairing",
            },
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceSelectedDto {
    pub view_gen: u64,
    pub session_gen: u64,
    pub device: DeviceDto,
    pub users: Vec<UserDto>,
    pub preferred_user_id: Option<u32>,
    pub unresolved_journal_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DevicesUpdatedDto {
    pub devices: Vec<DeviceDto>,
    pub unauthorized_serials: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OtaDriftItemDto {
    pub package_id: String,
    pub friendly_name: String,
    pub previous_action: String,
    pub acted_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OtaDriftDto {
    pub view_gen: u64,
    pub items: Vec<OtaDriftItemDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QrPairingSessionDto {
    pub qr_text: String,
    pub service_name: String,
    pub timeout_secs: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QrPairingStatusDto {
    pub stage: &'static str,
    pub endpoint: Option<String>,
    pub message_en: String,
    pub message_vi: String,
}
