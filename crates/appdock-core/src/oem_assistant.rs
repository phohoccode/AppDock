//! Read-only OEM Smart Assistant producing ROM-specific advisories, error guidance,
//! and safe candidate lists (all mutations remain gated by `DryRunPlanner` / `Tamed Mode`).

use appdock_android::{DeviceFingerprint, PackageInstallState, RomFamily, ScannedPackage};
use appdock_safety::DynamicProtectionSnapshot;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AdvisorySeverity {
    Info,
    Warning,
    Action,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OemAdvisory {
    pub id: String,
    pub severity: AdvisorySeverity,
    pub title_en: String,
    pub title_vi: String,
    pub detail_en: String,
    pub detail_vi: String,
    pub candidate_packages: Vec<String>,
    /// Suggested action kind (`"disable"`, `"tameGentle"`, `"tameBalanced"`), never auto-executed.
    pub suggested_action: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OemAssistantReport {
    pub rom_label: String,
    pub form_factor_label: String,
    pub advisories: Vec<OemAdvisory>,
}

pub fn build_oem_advisories(
    device: &DeviceFingerprint,
    packages: &[ScannedPackage],
    dynamic: Option<&DynamicProtectionSnapshot>,
    recent_errors: &[String],
) -> OemAssistantReport {
    let enabled_set: HashSet<&str> = packages
        .iter()
        .filter(|p| p.state == PackageInstallState::Enabled)
        .map(|p| p.package_id.as_str())
        .collect();

    let mut advisories = Vec::new();
    let rom_label = format!("{:?}", device.rom_family);
    let form_factor_label = device.form_factor.as_str().to_string();

    // Error-triggered ROM guidance (read-only advice only).
    let combined_errs = recent_errors.join("\n");
    if combined_errs.contains("MANAGE_APP_OPS_MODES")
        || combined_errs.contains("SecurityException")
        || combined_errs.contains("Failure [-1000]")
    {
        match device.rom_family {
            RomFamily::ColorOs | RomFamily::RealmeUi | RomFamily::OxygenOs => {
                advisories.push(OemAdvisory {
                    id: "coloros-perm-monitoring".into(),
                    severity: AdvisorySeverity::Warning,
                    title_en: "Enable 'Disable permission monitoring' for Activity Limits".into(),
                    title_vi: "Bật 'Tắt giám sát quyền' để dùng Giới hạn hoạt động".into(),
                    detail_en: "ColorOS/RealmeUI/OxygenOS blocks ADB AppOps changes unless 'Disable permission monitoring' is turned on in Developer Options.".into(),
                    detail_vi: "ColorOS/RealmeUI/OxygenOS chặn ADB chỉnh AppOps nếu chưa bật 'Tắt giám sát quyền' trong Tùy chọn nhà phát triển.".into(),
                    candidate_packages: Vec::new(),
                    suggested_action: None,
                });
            }
            RomFamily::HyperOs | RomFamily::Miui => {
                advisories.push(OemAdvisory {
                    id: "miui-security-usb".into(),
                    severity: AdvisorySeverity::Warning,
                    title_en: "Check 'USB Debugging (Security settings)' on Xiaomi/HyperOS".into(),
                    title_vi: "Kiểm tra 'Gỡ lỗi USB (Cài đặt bảo mật)' trên Xiaomi/HyperOS".into(),
                    detail_en: "HyperOS/MIUI blocks ADB permission and AppOps writes until 'USB debugging (Security settings)' is enabled in Developer Options.".into(),
                    detail_vi: "HyperOS/MIUI chặn ADB ghi quyền/AppOps cho đến khi bật 'Gỡ lỗi USB (Cài đặt bảo mật)' trong Tùy chọn nhà phát triển.".into(),
                    candidate_packages: Vec::new(),
                    suggested_action: None,
                });
            }
            _ => {}
        }
    }

    if combined_errs.contains("DELETE_FAILED_USER_RESTRICTED") {
        advisories.push(OemAdvisory {
            id: "oem-uninstall-blocked".into(),
            severity: AdvisorySeverity::Warning,
            title_en: "Vendor blocked uninstall — prefer Disable or Activity Limits".into(),
            title_vi: "Hãng chặn gỡ bỏ — hãy dùng Tắt hoặc Giới hạn hoạt động".into(),
            detail_en: "Some vendor ROMs/Knox lock system uninstall commands. Use Disable or Activity Limits (Balanced) instead.".into(),
            detail_vi: "Một số ROM hãng/Knox khóa lệnh gỡ app hệ thống. Hãy dùng Tắt hoặc Giới hạn hoạt động (Vừa) thay thế.".into(),
            candidate_packages: Vec::new(),
            suggested_action: None,
        });
    }

    // ROM-specific proactive guidance & safe candidates.
    match device.rom_family {
        RomFamily::HyperOs | RomFamily::Miui => {
            let ad_pkgs: Vec<String> = [
                "com.miui.msa.global",
                "com.miui.analytics",
                "com.miui.daemon",
                "com.xiaomi.joyose",
            ]
            .into_iter()
            .filter(|p| enabled_set.contains(p))
            .map(ToString::to_string)
            .collect();
            if !ad_pkgs.is_empty() {
                advisories.push(OemAdvisory {
                    id: "xiaomi-ads-telemetry".into(),
                    severity: AdvisorySeverity::Action,
                    title_en: format!("{} Xiaomi ad/analytics services active", ad_pkgs.len()),
                    title_vi: format!("Có {} dịch vụ quảng cáo/theo dõi Xiaomi đang bật", ad_pkgs.len()),
                    detail_en: "Review disabling MIUI System Ads (msa) and analytics stubs safely via Dry Run.".into(),
                    detail_vi: "Bạn có thể xem trước để tắt an toàn dịch vụ quảng cáo (msa) và thống kê Xiaomi.".into(),
                    candidate_packages: ad_pkgs,
                    suggested_action: Some("disable".into()),
                });
            }
            if enabled_set.contains("com.miui.securitycenter")
                || enabled_set.contains("com.miui.powerkeeper")
            {
                advisories.push(OemAdvisory {
                    id: "xiaomi-core-warning".into(),
                    severity: AdvisorySeverity::Info,
                    title_en: "Keep Security Center & PowerKeeper enabled".into(),
                    title_vi: "Giữ nguyên Security Center & PowerKeeper".into(),
                    detail_en: "Disabling HyperOS Security Center or PowerKeeper can break permission dialogs or cause boot issues. Prefer Gentle Activity Limits on noisy companion apps instead.".into(),
                    detail_vi: "Tắt Security Center hoặc PowerKeeper trên HyperOS dễ làm hỏng hộp thoại cấp quyền hoặc treo máy. Hãy dùng Giới hạn hoạt động (Nhẹ) cho app phụ trợ thay vì xóa.".into(),
                    candidate_packages: Vec::new(),
                    suggested_action: None,
                });
            }
        }
        RomFamily::ColorOs | RomFamily::RealmeUi | RomFamily::OxygenOs => {
            let bloat: Vec<String> = [
                "com.heytap.pictorial",
                "com.oplus.statistics.rom",
                "com.oplus.logkit",
                "com.oplus.crashbox",
                "com.oppo.logkit",
                "com.facebook.system",
                "com.facebook.appmanager",
                "com.facebook.services",
            ]
            .into_iter()
            .filter(|p| enabled_set.contains(p))
            .map(ToString::to_string)
            .collect();
            if !bloat.is_empty() {
                advisories.push(OemAdvisory {
                    id: "coloros-telemetry-bloat".into(),
                    severity: AdvisorySeverity::Action,
                    title_en: format!("{} ColorOS/OPlus optional telemetry & preload stubs found", bloat.len()),
                    title_vi: format!("Phát hiện {} gói thống kê & cài sẵn không bắt buộc trên ColorOS", bloat.len()),
                    detail_en: "Review disabling lockscreen magazine, logkit, and preload stubs; keep core push/Athena services active so notifications arrive on time.".into(),
                    detail_vi: "Có thể tắt an toàn tạp chí màn hình khóa, logkit và gói cài sẵn; nên giữ lại dịch vụ push/Athena để không bị trễ thông báo.".into(),
                    candidate_packages: bloat,
                    suggested_action: Some("disable".into()),
                });
            }
            if enabled_set.contains("com.heytap.market") {
                advisories.push(OemAdvisory {
                    id: "coloros-market-tame".into(),
                    severity: AdvisorySeverity::Action,
                    title_en: "App Market (HeyTap) can be limited without breaking updates".into(),
                    title_vi: "Có thể giới hạn App Market để giảm chạy ngầm".into(),
                    detail_en: "If your phone blocks disabling App Market, Balanced Activity Limits stops its background wakeups and floating overlays.".into(),
                    detail_vi: "Nếu máy khóa không cho tắt App Market, Giới hạn hoạt động (Vừa) giúp chặn chạy ngầm và cửa sổ nổi.".into(),
                    candidate_packages: vec!["com.heytap.market".into()],
                    suggested_action: Some("tameBalanced".into()),
                });
            }
        }
        RomFamily::OneUi => {
            let sam_bloat: Vec<String> = [
                "com.samsung.android.rubin.app",
                "com.samsung.android.mapsagent",
                "com.facebook.system",
                "com.facebook.appmanager",
                "com.facebook.services",
            ]
            .into_iter()
            .filter(|p| enabled_set.contains(p))
            .map(ToString::to_string)
            .collect();
            if !sam_bloat.is_empty() {
                advisories.push(OemAdvisory {
                    id: "oneui-telemetry".into(),
                    severity: AdvisorySeverity::Action,
                    title_en: format!("{} One UI analytics & preload stubs active", sam_bloat.len()),
                    title_vi: format!("Có {} dịch vụ phân tích & cài sẵn One UI đang bật", sam_bloat.len()),
                    detail_en: "Customization Service and preload stubs can be reviewed for Disable. Keep Galaxy Store if you use Samsung Wearables or Themes.".into(),
                    detail_vi: "Có thể xem trước để tắt Customization Service và gói cài sẵn. Giữ lại Galaxy Store nếu bạn dùng Galaxy Watch hoặc Themes.".into(),
                    candidate_packages: sam_bloat,
                    suggested_action: Some("disable".into()),
                });
            }
        }
        _ => {}
    }

    if device.is_tv_environment() {
        let active_l = dynamic
            .and_then(|d| d.active_launcher.as_ref())
            .map_or("unknown", |p| p.as_str());
        advisories.push(OemAdvisory {
            id: "tv-launcher-safety".into(),
            severity: AdvisorySeverity::Info,
            title_en: format!("TV Environment detected (Active Home: {active_l})"),
            title_vi: format!("Đã nhận diện thiết bị TV (Home hiện tại: {active_l})"),
            detail_en: "Use the Android TV Launcher Wizard before disabling the stock launcher so your TV never boots to a blank screen.".into(),
            detail_vi: "Hãy dùng Trình hướng dẫn Launcher TV trước khi tắt launcher gốc để TV không bao giờ bị màn hình đen.".into(),
            candidate_packages: Vec::new(),
            suggested_action: None,
        });
    }

    if advisories.is_empty() {
        advisories.push(OemAdvisory {
            id: "rom-baseline-clean".into(),
            severity: AdvisorySeverity::Info,
            title_en: format!("{rom_label} profile looks clean"),
            title_vi: format!("Hồ sơ {rom_label} đang gọn gàng"),
            detail_en: "No unaddressed vendor ad stubs or permission errors detected. Prefer Activity Limits over removing core OEM utilities.".into(),
            detail_vi: "Không phát hiện gói quảng cáo hãng còn bật hay lỗi quyền gần đây. Nên ưu tiên Giới hạn hoạt động thay vì gỡ các tiện ích gốc của hãng.".into(),
            candidate_packages: Vec::new(),
            suggested_action: None,
        });
    }

    OemAssistantReport {
        rom_label,
        form_factor_label,
        advisories,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use appdock_adb::AdbConnectionKind;
    use appdock_android::{DeviceCapabilities, DeviceFormFactor, PackageId, PackageOrigin};

    fn mk_dev(rom: RomFamily, ff: DeviceFormFactor) -> DeviceFingerprint {
        DeviceFingerprint {
            physical_serial: "S1".into(),
            transport_serial: "S1".into(),
            connection: AdbConnectionKind::Usb,
            manufacturer: "M".into(),
            brand: "B".into(),
            model: "M1".into(),
            market_name: None,
            android_release: "14".into(),
            sdk_int: 34,
            build_display_id: "B1".into(),
            build_fingerprint: "fp".into(),
            locale: "en-US".into(),
            rom_family: rom,
            form_factor: ff,
            capabilities: DeviceCapabilities::default(),
            battery_percent: Some(80),
            display_name: "Device".into(),
        }
    }

    #[test]
    fn generates_coloros_and_error_specific_advisories() {
        let dev = mk_dev(RomFamily::ColorOs, DeviceFormFactor::Phone);
        let pkgs = vec![
            ScannedPackage {
                package_id: PackageId::parse("com.heytap.market").unwrap(),
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk_path: "/system/app/market.apk".into(),
                has_launcher: true,
                has_leanback_launcher: false,
                apk_size_bytes: None,
            },
            ScannedPackage {
                package_id: PackageId::parse("com.oplus.logkit").unwrap(),
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk_path: "/system/app/logkit.apk".into(),
                has_launcher: false,
                has_leanback_launcher: false,
                apk_size_bytes: None,
            },
        ];
        let rep = build_oem_advisories(&dev, &pkgs, None, &["MANAGE_APP_OPS_MODES missing".into()]);
        assert!(
            rep.advisories
                .iter()
                .any(|a| a.id == "coloros-perm-monitoring")
        );
        assert!(rep.advisories.iter().any(|a| a.id == "coloros-market-tame"));
        assert!(
            rep.advisories
                .iter()
                .any(|a| a.id == "coloros-telemetry-bloat")
        );
    }
}
