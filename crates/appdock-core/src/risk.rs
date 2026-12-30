//! Explainable, offline Privacy & App Risk Analyzer for AppDock.
//!
//! IMPORTANT:
//! - This is a **Privacy / Risk Analyzer**, NOT an antivirus or malware scanner.
//! - NEVER labels an app as "malware" solely because it was sideloaded or requests sensitive permissions.
//! - NEVER automatically disables, removes, or revokes permissions.
//! - Operates 100% locally with zero network requests.

use appdock_android::{DeviceRiskSignals, PackageDetails, PackageOrigin, ScannedPackage};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RiskLevel {
    Low,
    Moderate,
    Elevated,
    High,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RiskFinding {
    pub code: &'static str,
    pub severity: RiskLevel,
    pub title_en: &'static str,
    pub title_vi: &'static str,
    pub evidence_en: String,
    pub evidence_vi: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRiskReport {
    pub package_id: String,
    pub level: RiskLevel,
    pub score: u32,
    pub popup_ad_candidate: bool,
    pub findings: Vec<RiskFinding>,
}

const TRUSTED_STORES: &[&str] = &[
    "com.android.vending",
    "com.google.android.feedback",
    "com.heytap.market",
    "com.oppo.market",
    "com.oplus.sau",
    "com.sec.android.app.samsungapps",
    "com.xiaomi.mipicks",
    "com.amazon.venezia",
];

const SENSITIVE_PERMS: &[&str] = &[
    "android.permission.CAMERA",
    "android.permission.RECORD_AUDIO",
    "android.permission.ACCESS_FINE_LOCATION",
    "android.permission.READ_CONTACTS",
    "android.permission.READ_SMS",
    "android.permission.READ_CALL_LOG",
    "android.permission.QUERY_ALL_PACKAGES",
];

fn is_trusted_store(installer: &str) -> bool {
    TRUSTED_STORES.contains(&installer)
}

/// Evaluates explainable privacy & pop-up-ad risk signals for a single package.
pub fn analyze_app_risk(
    pkg: &ScannedPackage,
    details: Option<&PackageDetails>,
    signals: Option<&DeviceRiskSignals>,
    recently_installed_days_prefix: Option<&str>,
) -> AppRiskReport {
    let id = pkg.package_id.as_str();
    let mut findings: Vec<RiskFinding> = Vec::new();
    let mut score: u32 = 0;

    let is_user_app = pkg.origin == PackageOrigin::User;
    let mut sideloaded = false;
    let mut has_overlay = false;
    let mut has_install_unknown = false;
    let mut has_a11y = false;
    let mut has_admin = false;
    let mut has_notif = false;
    let mut has_vpn = false;
    let mut has_ad_id = false;
    let mut sensitive_count = 0usize;

    if let Some(sig) = signals {
        if sig.accessibility_packages.contains(id) {
            has_a11y = true;
            score += 25;
            findings.push(RiskFinding {
                code: "ENABLED_ACCESSIBILITY",
                severity: RiskLevel::Elevated,
                title_en: "Active Accessibility Service",
                title_vi: "Đang bật quyền Trợ năng",
                evidence_en: "This app can read screen content and perform taps on your behalf."
                    .into(),
                evidence_vi: "Ứng dụng này có thể đọc nội dung màn hình và thao tác thay bạn."
                    .into(),
            });
        }
        if sig.notification_listener_packages.contains(id) {
            has_notif = true;
            score += 18;
            findings.push(RiskFinding {
                code: "ENABLED_NOTIFICATION_LISTENER",
                severity: RiskLevel::Moderate,
                title_en: "Notification Reader Active",
                title_vi: "Đang đọc thông báo của máy",
                evidence_en: "Can read incoming notifications including messages and OTP previews."
                    .into(),
                evidence_vi: "Có thể đọc thông báo đến như tin nhắn và mã xác thực.".into(),
            });
        }
        if sig.device_admin_packages.contains(id) {
            has_admin = true;
            score += 20;
            findings.push(RiskFinding {
                code: "DEVICE_ADMIN",
                severity: RiskLevel::Elevated,
                title_en: "Device Administrator",
                title_vi: "Quyền Quản trị thiết bị",
                evidence_en: "Active Device Admin policy prevents normal uninstall until deactivated.".into(),
                evidence_vi: "Cần tắt quyền Quản trị thiết bị trước khi có thể gỡ ứng dụng.".into(),
            });
        }
    }

    if let Some(det) = details {
        // 1. Installer source (only flagged for user-installed apps to avoid system noise).
        if is_user_app {
            match det.installer_package.as_deref() {
                None => {
                    sideloaded = true;
                    score += 15;
                    findings.push(RiskFinding {
                        code: "UNKNOWN_INSTALLER",
                        severity: RiskLevel::Moderate,
                        title_en: "Unknown Install Source",
                        title_vi: "Không rõ nguồn cài đặt",
                        evidence_en:
                            "No app store recorded as installer (sideloaded or preloaded).".into(),
                        evidence_vi:
                            "Không ghi nhận cài từ cửa hàng ứng dụng (có thể cài từ tệp APK ngoài)."
                                .into(),
                    });
                }
                Some(inst) if !is_trusted_store(inst) => {
                    sideloaded = true;
                    score += 12;
                    findings.push(RiskFinding {
                        code: "NON_STORE_INSTALLER",
                        severity: RiskLevel::Moderate,
                        title_en: "Installed Outside Play Store",
                        title_vi: "Cài đặt ngoài cửa hàng chính",
                        evidence_en: format!("Installer: {inst}"),
                        evidence_vi: format!("Nguồn cài: {inst}"),
                    });
                }
                _ => {}
            }
        }

        // 2. Recently installed hint (ISO prefix match, e.g. current YYYY-MM).
        if is_user_app
            && let Some(prefix) = recently_installed_days_prefix
            && let Some(ref fit) = det.first_install_time
            && fit.starts_with(prefix)
        {
            score += 5;
            findings.push(RiskFinding {
                code: "RECENTLY_INSTALLED",
                severity: RiskLevel::Low,
                title_en: "Recently Installed",
                title_vi: "Mới cài đặt gần đây",
                evidence_en: format!("Installed: {fit}"),
                evidence_vi: format!("Ngày cài: {fit}"),
            });
        }

        // 3. Special overlay & install-unknown permissions (check AppOps when available).
        let overlay_declared = det
            .declared_permissions
            .iter()
            .any(|p| p == "android.permission.SYSTEM_ALERT_WINDOW")
            || det
                .granted_permissions
                .iter()
                .any(|p| p == "android.permission.SYSTEM_ALERT_WINDOW");
        let overlay_allowed = det.app_ops.iter().any(|o| {
            o.op == "SYSTEM_ALERT_WINDOW"
                && matches!(o.effective_mode.as_str(), "allow" | "foreground")
        });
        if overlay_allowed || (is_user_app && overlay_declared) {
            has_overlay = overlay_allowed;
            let pts = if overlay_allowed { 28 } else { 12 };
            score += pts;
            findings.push(RiskFinding {
                code: if overlay_allowed {
                    "OVERLAY_ALLOWED"
                } else {
                    "OVERLAY_DECLARED"
                },
                severity: if overlay_allowed {
                    RiskLevel::Elevated
                } else {
                    RiskLevel::Moderate
                },
                title_en: if overlay_allowed {
                    "Allowed to Draw Over Apps"
                } else {
                    "Requests Overlay Permission"
                },
                title_vi: if overlay_allowed {
                    "Đang được phép hiển thị đè màn hình"
                } else {
                    "Có khai báo quyền hiển thị đè màn hình"
                },
                evidence_en: if overlay_allowed {
                    "Commonly used by floating widgets or intrusive pop-up ads.".into()
                } else {
                    "Declared in manifest (not currently set to Allow in AppOps).".into()
                },
                evidence_vi: if overlay_allowed {
                    "Thường gặp ở cửa sổ nổi hoặc ứng dụng bật quảng cáo toàn màn hình.".into()
                } else {
                    "Có xin quyền nhưng hiện chưa được bật Cho phép.".into()
                },
            });
        }

        let install_declared = det
            .declared_permissions
            .iter()
            .any(|p| p == "android.permission.REQUEST_INSTALL_PACKAGES");
        let install_allowed = det
            .app_ops
            .iter()
            .any(|o| o.op == "REQUEST_INSTALL_PACKAGES" && o.effective_mode == "allow");
        if install_allowed || (is_user_app && install_declared) {
            has_install_unknown = true;
            score += if install_allowed { 20 } else { 8 };
            findings.push(RiskFinding {
                code: "INSTALL_UNKNOWN_APPS",
                severity: if install_allowed {
                    RiskLevel::Elevated
                } else {
                    RiskLevel::Low
                },
                title_en: "Can Install Other Apps",
                title_vi: "Có thể cài đặt ứng dụng khác",
                evidence_en: "Permission REQUEST_INSTALL_PACKAGES present.".into(),
                evidence_vi: "Ứng dụng có quyền yêu cầu cài thêm tệp APK khác.".into(),
            });
        }

        if det.has_vpn_service {
            has_vpn = true;
            score += 10;
            findings.push(RiskFinding {
                code: "VPN_SERVICE",
                severity: RiskLevel::Low,
                title_en: "Declares VPN Service",
                title_vi: "Có dịch vụ mạng VPN",
                evidence_en: "Declares BIND_VPN_SERVICE (can route network traffic if activated)."
                    .into(),
                evidence_vi: "Có thể định tuyến lưu lượng mạng nếu người dùng kích hoạt VPN."
                    .into(),
            });
        }

        if det
            .declared_permissions
            .iter()
            .any(|p| p == "com.google.android.gms.permission.AD_ID")
        {
            has_ad_id = true;
            score += 4;
            findings.push(RiskFinding {
                code: "ADVERTISING_ID",
                severity: RiskLevel::Low,
                title_en: "Uses Advertising ID",
                title_vi: "Dùng mã định danh quảng cáo",
                evidence_en: "Common in ad-supported free apps.".into(),
                evidence_vi: "Thường thấy ở các ứng dụng miễn phí có hiển thị quảng cáo.".into(),
            });
        }

        // 4. Granted sensitive permission cluster.
        for s in SENSITIVE_PERMS {
            if det.granted_permissions.iter().any(|p| p == s) {
                sensitive_count += 1;
            }
        }
        if sensitive_count >= 4 {
            score += 14;
            findings.push(RiskFinding {
                code: "HIGH_SENSITIVE_COUNT",
                severity: RiskLevel::Moderate,
                title_en: "Broad Sensitive Access",
                title_vi: "Đang nắm nhiều quyền nhạy cảm",
                evidence_en: format!("{sensitive_count} sensitive permissions currently granted."),
                evidence_vi: format!("Hiện đang được cấp {sensitive_count} quyền nhạy cảm."),
            });
        }
    }

    // Pop-up ad candidate heuristic: explainable combination, never auto-labeled malware.
    let popup_ad_candidate = is_user_app
        && ((has_overlay && (sideloaded || has_ad_id))
            || (sideloaded && has_install_unknown)
            || (has_overlay && has_a11y));

    if popup_ad_candidate {
        score += 12;
        findings.push(RiskFinding {
            code: "POPUP_AD_COMBINATION",
            severity: RiskLevel::Elevated,
            title_en: "Possible Pop-up Ad Pattern",
            title_vi: "Có dấu hiệu dễ gây quảng cáo nổi",
            evidence_en: "Combination of overlay/install permissions with ad ID or non-store install. Verify manually before taking action.".into(),
            evidence_vi: "Kết hợp quyền hiển thị đè/cài app ngoài với nguồn cài ngoài hoặc mã quảng cáo. Hãy tự kiểm tra trước khi tắt/gỡ.".into(),
        });
    }

    let capped = score.min(100);
    let level = if has_admin && has_a11y || capped >= 60 {
        RiskLevel::High
    } else if capped >= 32 || popup_ad_candidate || has_overlay || has_a11y {
        RiskLevel::Elevated
    } else if capped >= 12 || has_notif || has_vpn || sideloaded {
        RiskLevel::Moderate
    } else {
        RiskLevel::Low
    };

    AppRiskReport {
        package_id: id.to_string(),
        level,
        score: capped,
        popup_ad_candidate,
        findings,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use appdock_android::{AppOpEntry, PackageId, PackageInstallState, parse_dumpsys_package};

    fn user_pkg(id: &str) -> ScannedPackage {
        ScannedPackage {
            package_id: PackageId::parse(id).unwrap(),
            origin: PackageOrigin::User,
            state: PackageInstallState::Enabled,
            base_apk_path: format!("/data/app/{id}/base.apk"),
            apk_size_bytes: None,
            has_launcher: true,
            has_leanback_launcher: false,
        }
    }

    #[test]
    fn flags_sideloaded_overlay_ad_id_combination_as_popup_candidate() {
        let pkg = user_pkg("com.free.cleaner");
        let mut det = parse_dumpsys_package(
            &pkg.package_id,
            0,
            "requested permissions:\n  android.permission.SYSTEM_ALERT_WINDOW\n  com.google.android.gms.permission.AD_ID\n",
            vec![pkg.base_apk_path.clone()],
        );
        det.app_ops.push(AppOpEntry {
            op: "SYSTEM_ALERT_WINDOW".into(),
            uid_mode: None,
            pkg_mode: Some("allow".into()),
            effective_mode: "allow".into(),
            last_access: None,
            last_reject: None,
        });
        let report = analyze_app_risk(&pkg, Some(&det), None, None);
        assert!(report.popup_ad_candidate);
        assert!(report.level >= RiskLevel::Elevated);
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.code == "POPUP_AD_COMBINATION")
        );
    }

    #[test]
    fn does_not_falsely_flag_play_store_app_without_overlay() {
        let pkg = user_pkg("com.example.notes");
        let det = parse_dumpsys_package(
            &pkg.package_id,
            0,
            "installerPackageName=com.android.vending\nrequested permissions:\n  android.permission.POST_NOTIFICATIONS\n",
            vec![pkg.base_apk_path.clone()],
        );
        let report = analyze_app_risk(&pkg, Some(&det), None, None);
        assert!(!report.popup_ad_candidate);
        assert_eq!(report.level, RiskLevel::Low);
    }
}
