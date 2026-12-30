//! Immutable Hard Blocklist of boot-critical Android & OEM packages.
//!
//! No mode (including `SafetyMode::Expert`), CLI flag, external catalog, or user
//! profile may bypass this blocklist for destructive/restrictive actions.

use appdock_android::{DeviceFingerprint, PackageId, RomFamily};

struct BlockEntry {
    package_id: &'static str,
    reason: &'static str,
}

/// Universal Android core system packages whose removal or disabling risks bootloop,
/// loss of lockscreen/UI, inability to install/restore packages, or loss of emergency calls.
const CORE_HARD_BLOCKLIST: &[BlockEntry] = &[
    BlockEntry {
        package_id: "android",
        reason: "Core Android Framework (framework-res); disabling or removing causes immediate bootloop.",
    },
    BlockEntry {
        package_id: "com.android.systemui",
        reason: "Android SystemUI (lockscreen, status bar, navigation); disabling causes unusable OS or bootloop.",
    },
    BlockEntry {
        package_id: "com.android.settings",
        reason: "Android System Settings; required for system configuration and recovery.",
    },
    BlockEntry {
        package_id: "com.android.shell",
        reason: "ADB Shell host package (UID 2000); disabling breaks ADB recovery access.",
    },
    BlockEntry {
        package_id: "com.android.providers.settings",
        reason: "Settings storage provider; core Android boot dependency.",
    },
    BlockEntry {
        package_id: "com.android.packageinstaller",
        reason: "AOSP Package Installer; required to install and manage applications.",
    },
    BlockEntry {
        package_id: "com.google.android.packageinstaller",
        reason: "Google Package Installer; required to install and manage applications.",
    },
    BlockEntry {
        package_id: "com.android.permissioncontroller",
        reason: "AOSP Permission Controller; core runtime permission subsystem.",
    },
    BlockEntry {
        package_id: "com.google.android.permissioncontroller",
        reason: "Google Permission Controller; core runtime permission subsystem.",
    },
    BlockEntry {
        package_id: "com.android.keychain",
        reason: "System KeyChain & cryptographic credential store.",
    },
    BlockEntry {
        package_id: "com.android.se",
        reason: "Secure Element service; core security subsystem.",
    },
    BlockEntry {
        package_id: "com.android.credentialmanager",
        reason: "Android Credential Manager.",
    },
    BlockEntry {
        package_id: "com.android.phone",
        reason: "Android Telephony / Phone service (calls & emergency calling).",
    },
    BlockEntry {
        package_id: "com.android.server.telecom",
        reason: "Android Telecom framework (call routing & emergency calls).",
    },
    BlockEntry {
        package_id: "com.android.providers.telephony",
        reason: "Telephony/SMS storage provider.",
    },
    BlockEntry {
        package_id: "com.android.networkstack",
        reason: "Android NetworkStack (Wi-Fi/DHCP/network connectivity).",
    },
    BlockEntry {
        package_id: "com.google.android.networkstack",
        reason: "Google NetworkStack (Wi-Fi/DHCP/network connectivity).",
    },
    BlockEntry {
        package_id: "com.android.externalstorage",
        reason: "External Storage provider; required for shared storage access.",
    },
    BlockEntry {
        package_id: "com.android.providers.media",
        reason: "MediaStore provider; core storage subsystem.",
    },
    BlockEntry {
        package_id: "com.android.providers.media.module",
        reason: "Android MediaProvider mainline module.",
    },
    BlockEntry {
        package_id: "com.google.android.providers.media.module",
        reason: "Google MediaProvider mainline module.",
    },
    BlockEntry {
        package_id: "com.android.documentsui",
        reason: "AOSP Storage Access Framework (Files picker).",
    },
    BlockEntry {
        package_id: "com.google.android.documentsui",
        reason: "Google Storage Access Framework (Files picker).",
    },
    BlockEntry {
        package_id: "com.android.inputdevices",
        reason: "System input device definitions.",
    },
    BlockEntry {
        package_id: "com.android.location.fused",
        reason: "Fused Location system provider.",
    },
    // Single-segment OEM framework resource overlays
    BlockEntry {
        package_id: "oplus",
        reason: "OPlus (ColorOS/OxygenOS/RealmeUI) core framework resources; removing causes bootloop.",
    },
    BlockEntry {
        package_id: "miui",
        reason: "MIUI/HyperOS core framework resources; removing causes bootloop.",
    },
    BlockEntry {
        package_id: "androidhwext",
        reason: "Huawei/Honor EMUI framework extension resources; removing causes bootloop.",
    },
    BlockEntry {
        package_id: "honor",
        reason: "Honor MagicOS framework resources; removing causes bootloop.",
    },
    BlockEntry {
        package_id: "vivo",
        reason: "Vivo OriginOS/FuntouchOS core framework resources; removing causes bootloop.",
    },
    BlockEntry {
        package_id: "mediatek",
        reason: "MediaTek framework resource overlay; removing causes bootloop.",
    },
    BlockEntry {
        package_id: "flyme",
        reason: "Meizu Flyme core framework resources; removing causes bootloop.",
    },
];

const MIUI_HYPEROS_BLOCKLIST: &[BlockEntry] = &[
    BlockEntry {
        package_id: "com.miui.securitycenter",
        reason: "MIUI/HyperOS Security Center is deeply coupled to boot & permissions; removing causes bootloop.",
    },
    BlockEntry {
        package_id: "com.xiaomi.finddevice",
        reason: "Xiaomi Find Device is required during MIUI/HyperOS boot verification; removing causes bootloop.",
    },
    BlockEntry {
        package_id: "com.miui.core",
        reason: "MIUI/HyperOS core runtime library.",
    },
    BlockEntry {
        package_id: "com.miui.rom",
        reason: "MIUI/HyperOS ROM core package.",
    },
];

const ONEUI_BLOCKLIST: &[BlockEntry] = &[
    BlockEntry {
        package_id: "com.samsung.android.knox.containercore",
        reason: "Samsung Knox container core service.",
    },
    BlockEntry {
        package_id: "com.sec.android.providers.security",
        reason: "Samsung security settings provider.",
    },
];

const EMUI_MAGICOS_BLOCKLIST: &[BlockEntry] = &[BlockEntry {
    package_id: "com.huawei.systemmanager",
    reason: "Huawei/Honor System Manager is coupled to OS boot & permissions.",
}];

/// Critical Android TV / Google TV / TV Box system packages whose removal or disabling breaks
/// TV settings, Bluetooth remote control, HDMI/TV Input Framework, Google TV launcher IPC, or setup.
const TV_CORE_HARD_BLOCKLIST: &[BlockEntry] = &[
    BlockEntry {
        package_id: "com.android.tv.settings",
        reason: "Android TV / Google TV System Settings; disabling blocks TV configuration and ADB recovery.",
    },
    BlockEntry {
        package_id: "com.android.bluetooth",
        reason: "Bluetooth stack required for Android TV / Google TV remote controls and HID input.",
    },
    BlockEntry {
        package_id: "com.google.android.bluetooth",
        reason: "Google Bluetooth stack required for Android TV / Google TV remote controls and HID input.",
    },
    BlockEntry {
        package_id: "com.android.providers.tv",
        reason: "TV Input Framework (TIF) database provider required for HDMI and live TV inputs.",
    },
    BlockEntry {
        package_id: "com.google.android.tv.remote.service",
        reason: "Android TV Remote Control Service required for mobile/network remote control input.",
    },
    BlockEntry {
        package_id: "com.google.android.gms",
        reason: "Google Play Services; core dependency for Google TV / Android TV authentication, remote IPC, and launcher.",
    },
    BlockEntry {
        package_id: "com.google.android.gsf",
        reason: "Google Services Framework; required core runtime dependency on Android TV / Google TV.",
    },
    BlockEntry {
        package_id: "com.google.android.tungsten.setupwraith",
        reason: "Android TV / Google TV Setup Wizard; removing can break device provisioning and recovery.",
    },
];

/// Returns `Some(reason)` if `package_id` is permanently hard-blocked on `rom_family`.
pub fn hard_block_reason(package_id: &PackageId, rom_family: RomFamily) -> Option<&'static str> {
    let name = package_id.as_str();
    if let Some(e) = CORE_HARD_BLOCKLIST.iter().find(|e| e.package_id == name) {
        return Some(e.reason);
    }

    let oem_list: &[BlockEntry] = match rom_family {
        RomFamily::Miui | RomFamily::HyperOs => MIUI_HYPEROS_BLOCKLIST,
        RomFamily::OneUi => ONEUI_BLOCKLIST,
        RomFamily::Emui | RomFamily::MagicOs => EMUI_MAGICOS_BLOCKLIST,
        _ => &[],
    };

    oem_list
        .iter()
        .find(|e| e.package_id == name)
        .map(|e| e.reason)
}

/// Returns `Some(reason)` if `package_id` is permanently hard-blocked on `device`, activating
/// TV-critical protections whenever either `device.form_factor` OR `device.capabilities`
/// indicates an Android TV / Google TV / TV Box environment.
pub fn hard_block_reason_for_device(
    package_id: &PackageId,
    device: &DeviceFingerprint,
) -> Option<&'static str> {
    if let Some(reason) = hard_block_reason(package_id, device.rom_family) {
        return Some(reason);
    }
    if device.is_tv_environment()
        && let Some(e) = TV_CORE_HARD_BLOCKLIST
            .iter()
            .find(|e| e.package_id == package_id.as_str())
    {
        return Some(e.reason);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hard_blocks_core_and_rom_specific_critical_packages() {
        let sysui = PackageId::parse("com.android.systemui").ok();
        let oplus = PackageId::parse("oplus").ok();
        let miui_sec = PackageId::parse("com.miui.securitycenter").ok();
        let bloat = PackageId::parse("com.facebook.katana").ok();

        if let (Some(sysui), Some(oplus), Some(miui_sec), Some(bloat)) =
            (sysui, oplus, miui_sec, bloat)
        {
            assert!(hard_block_reason(&sysui, RomFamily::Pixel).is_some());
            assert!(hard_block_reason(&oplus, RomFamily::ColorOs).is_some());
            assert!(hard_block_reason(&miui_sec, RomFamily::HyperOs).is_some());
            assert!(hard_block_reason(&miui_sec, RomFamily::Pixel).is_none());
            assert!(hard_block_reason(&bloat, RomFamily::OneUi).is_none());
        }
    }
}
