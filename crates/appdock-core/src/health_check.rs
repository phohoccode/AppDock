//! Read-only Post-Debloat Health Check.
//!
//! Strictly separates **package install/enabled state** from **observed runtime capability**
//! and explicitly uses `Unknown` / `Unsupported` whenever ADB probes cannot prove live
//! runtime behavior (such as FCM push delivery or real-time notification arrival).

use crate::error::CoreResult;
use appdock_adb::AdbTransport;
use appdock_android::{DeviceFingerprint, PackageInstallState, ScannedPackage};
use appdock_safety::probe_dynamic_protections_for_device;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HealthCheckStatus {
    Healthy,
    Warning,
    Critical,
    Unknown,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthCheckItem {
    pub id: String,
    pub status: HealthCheckStatus,
    pub title_en: String,
    pub title_vi: String,
    pub package_state_en: String,
    pub package_state_vi: String,
    pub runtime_capability_en: String,
    pub runtime_capability_vi: String,
    pub suggested_restore_package: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PostDebloatHealthReport {
    pub overall_status: HealthCheckStatus,
    pub user_id: u32,
    pub items: Vec<HealthCheckItem>,
    pub restorable_packages: Vec<String>,
}

pub async fn run_post_debloat_health_check<T: AdbTransport + ?Sized>(
    transport: &T,
    device: &DeviceFingerprint,
    user_id: u32,
    packages: &[ScannedPackage],
    cancel: CancellationToken,
) -> CoreResult<PostDebloatHealthReport> {
    let tv_env = device.is_tv_environment();
    let dyn_snap = probe_dynamic_protections_for_device(
        transport,
        &device.transport_serial,
        user_id,
        device.sdk_int,
        tv_env,
        cancel.clone(),
    )
    .await?;

    let user_flag = if device.sdk_int == 0 || device.sdk_int >= 21 {
        format!(" --user {user_id}")
    } else {
        String::new()
    };

    // Single read-only probe for PackageInstaller, DownloadManager intent resolution, and browser role.
    let probe_cmd = format!(
        "echo ===PKG_INST===; cmd package resolve-activity --brief{user_flag} -a android.intent.action.INSTALL_PACKAGE -t application/vnd.android.package-archive 2>/dev/null; \
         echo ===BROWSER===; cmd package resolve-activity --brief{user_flag} -a android.intent.action.VIEW -d https://example.com 2>/dev/null"
    );
    let probe_out = transport
        .shell(
            &device.transport_serial,
            &probe_cmd,
            Some(Duration::from_secs(8)),
            cancel,
        )
        .await
        .ok()
        .map(|o| o.stdout)
        .unwrap_or_default();

    let (resolved_installer, resolved_browser) = parse_health_probe_sections(&probe_out);

    let pkg_map: HashMap<&str, &ScannedPackage> = packages
        .iter()
        .map(|p| (p.package_id.as_str(), p))
        .collect();

    let mut items = Vec::new();
    let mut restorable = Vec::new();

    // 1. Home Launcher
    if !dyn_snap.health.launcher_verified {
        items.push(HealthCheckItem {
            id: "launcher".into(),
            status: HealthCheckStatus::Unknown,
            title_en: "Home Launcher".into(),
            title_vi: "Màn hình chính (Launcher)".into(),
            package_state_en: "Launcher probe could not verify active Home.".into(),
            package_state_vi: "Không thể xác minh trạng thái Launcher từ ADB.".into(),
            runtime_capability_en: "Unknown — Home resolution probe returned no verifiable result."
                .into(),
            runtime_capability_vi: "Chưa rõ — probe kiểm tra Home chưa xác minh được.".into(),
            suggested_restore_package: None,
        });
    } else if let Some(ref active) = dyn_snap.active_launcher {
        items.push(HealthCheckItem {
            id: "launcher".into(),
            status: HealthCheckStatus::Healthy,
            title_en: "Home Launcher".into(),
            title_vi: "Màn hình chính (Launcher)".into(),
            package_state_en: format!("Active Home package: {}", active.as_str()),
            package_state_vi: format!("Gói Home đang chọn: {}", active.as_str()),
            runtime_capability_en: "Android resolved a valid CATEGORY_HOME activity.".into(),
            runtime_capability_vi: "Hệ thống phân giải được màn hình chính hợp lệ.".into(),
            suggested_restore_package: None,
        });
    } else {
        items.push(HealthCheckItem {
            id: "launcher".into(),
            status: HealthCheckStatus::Critical,
            title_en: "Home Launcher Missing".into(),
            title_vi: "Thiếu màn hình chính (Launcher)".into(),
            package_state_en: "No active Home Launcher resolved.".into(),
            package_state_vi: "Không tìm thấy Launcher mặc định nào đang hoạt động.".into(),
            runtime_capability_en:
                "Critical: Device may show a black screen or fail to return Home.".into(),
            runtime_capability_vi:
                "Nghiêm trọng: Thiết bị có thể bị màn hình đen hoặc treo nút Home.".into(),
            suggested_restore_package: None,
        });
    }

    // 2. Keyboard (IME)
    if !dyn_snap.health.ime_verified {
        items.push(HealthCheckItem {
            id: "ime".into(),
            status: HealthCheckStatus::Unknown,
            title_en: "Keyboard (IME)".into(),
            title_vi: "Bàn phím (IME)".into(),
            package_state_en: "IME probe unverified.".into(),
            package_state_vi: "Chưa xác minh được bàn phím.".into(),
            runtime_capability_en: "Unknown — cannot read active input method.".into(),
            runtime_capability_vi: "Chưa rõ — không đọc được trạng thái bàn phím.".into(),
            suggested_restore_package: None,
        });
    } else if dyn_snap.active_ime.is_some() || !dyn_snap.enabled_imes.is_empty() {
        let name = dyn_snap
            .active_ime
            .as_ref()
            .or_else(|| dyn_snap.enabled_imes.iter().next())
            .map_or("enabled", |p| p.as_str());
        items.push(HealthCheckItem {
            id: "ime".into(),
            status: HealthCheckStatus::Healthy,
            title_en: "Keyboard (IME)".into(),
            title_vi: "Bàn phím (IME)".into(),
            package_state_en: format!("Active/enabled IME: {name}"),
            package_state_vi: format!("Bàn phím đang bật: {name}"),
            runtime_capability_en: "At least one input method is enabled for text entry.".into(),
            runtime_capability_vi: "Có ít nhất 1 bàn phím hợp lệ đang được kích hoạt.".into(),
            suggested_restore_package: None,
        });
    } else {
        items.push(HealthCheckItem {
            id: "ime".into(),
            status: HealthCheckStatus::Critical,
            title_en: "No Keyboard Enabled".into(),
            title_vi: "Không còn bàn phím nào hoạt động".into(),
            package_state_en: "Zero enabled IMEs found on this profile.".into(),
            package_state_vi: "Không có bàn phím (IME) nào đang bật.".into(),
            runtime_capability_en: "Critical: Typing passwords or search queries may fail.".into(),
            runtime_capability_vi: "Nghiêm trọng: Không thể nhập chữ hoặc mật khẩu trên máy."
                .into(),
            suggested_restore_package: None,
        });
    }

    // 3. WebView Provider
    if !dyn_snap.health.webview_verified {
        items.push(HealthCheckItem {
            id: "webview".into(),
            status: HealthCheckStatus::Unknown,
            title_en: "WebView Engine".into(),
            title_vi: "WebView hiển thị nội dung web".into(),
            package_state_en: "WebView probe unverified.".into(),
            package_state_vi: "Chưa xác minh được WebView.".into(),
            runtime_capability_en: "Unknown — dumpsys webviewupdate did not return a provider."
                .into(),
            runtime_capability_vi: "Chưa rõ — chưa đọc được nhà cung cấp WebView.".into(),
            suggested_restore_package: None,
        });
    } else if !dyn_snap.valid_webviews.is_empty() || dyn_snap.active_webview.is_some() {
        let wv = dyn_snap
            .active_webview
            .as_ref()
            .or_else(|| dyn_snap.valid_webviews.iter().next())
            .map_or("valid", |p| p.as_str());
        items.push(HealthCheckItem {
            id: "webview".into(),
            status: HealthCheckStatus::Healthy,
            title_en: "WebView Engine".into(),
            title_vi: "WebView hiển thị nội dung web".into(),
            package_state_en: format!("Active WebView: {wv}"),
            package_state_vi: format!("WebView hiện tại: {wv}"),
            runtime_capability_en:
                "In-app login pages and embedded web views have a valid provider.".into(),
            runtime_capability_vi: "Trang đăng nhập và web nhúng trong app có WebView hợp lệ."
                .into(),
            suggested_restore_package: None,
        });
    } else {
        items.push(HealthCheckItem {
            id: "webview".into(),
            status: HealthCheckStatus::Critical,
            title_en: "WebView Missing".into(),
            title_vi: "Thiếu WebView hệ thống".into(),
            package_state_en: "No valid WebView provider found.".into(),
            package_state_vi: "Không có gói WebView hợp lệ nào đang bật.".into(),
            runtime_capability_en: "Critical: Apps using embedded web login or views may crash."
                .into(),
            runtime_capability_vi: "Nghiêm trọng: Nhiều ứng dụng có thể văng khi mở đăng nhập/web."
                .into(),
            suggested_restore_package: None,
        });
    }

    // 4. Download Manager & Package Installer
    let dl_pkg = pkg_map.get("com.android.providers.downloads").copied();
    if let Some(dl) = dl_pkg {
        if dl.state == PackageInstallState::Enabled {
            items.push(HealthCheckItem {
                id: "downloads".into(),
                status: HealthCheckStatus::Healthy,
                title_en: "Download Manager".into(),
                title_vi: "Trình quản lý Tải xuống".into(),
                package_state_en: "com.android.providers.downloads is Enabled.".into(),
                package_state_vi: "Gói Download Manager đang bật.".into(),
                runtime_capability_en: "Download provider package is enabled; actual file download depends on storage permissions.".into(),
                runtime_capability_vi: "Gói hệ thống đang bật; tải tệp thực tế còn phụ thuộc quyền bộ nhớ.".into(),
                suggested_restore_package: None,
            });
        } else {
            restorable.push("com.android.providers.downloads".into());
            items.push(HealthCheckItem {
                id: "downloads".into(),
                status: HealthCheckStatus::Warning,
                title_en: "Download Manager Disabled/Removed".into(),
                title_vi: "Trình quản lý Tải xuống đã bị tắt/gỡ".into(),
                package_state_en: format!("com.android.providers.downloads is {:?}.", dl.state),
                package_state_vi: format!(
                    "com.android.providers.downloads đang ở trạng thái {:?}.",
                    dl.state
                ),
                runtime_capability_en:
                    "Browsers and Play Store downloads commonly fail without DownloadManager."
                        .into(),
                runtime_capability_vi:
                    "Trình duyệt và Play Store thường lỗi tải file khi thiếu DownloadManager."
                        .into(),
                suggested_restore_package: Some("com.android.providers.downloads".into()),
            });
        }
    } else {
        items.push(HealthCheckItem {
            id: "downloads".into(),
            status: HealthCheckStatus::Unknown,
            title_en: "Download Manager".into(),
            title_vi: "Trình quản lý Tải xuống".into(),
            package_state_en: "Standard AOSP DownloadProvider package ID not present.".into(),
            package_state_vi: "Không thấy gói DownloadProvider chuẩn trên danh sách.".into(),
            runtime_capability_en: "Unknown — OEM ROM may use a vendor-specific package name."
                .into(),
            runtime_capability_vi: "Chưa rõ — ROM hãng có thể dùng tên gói khác.".into(),
            suggested_restore_package: None,
        });
    }

    if let Some(inst) = resolved_installer {
        items.push(HealthCheckItem {
            id: "installer".into(),
            status: HealthCheckStatus::Healthy,
            title_en: "APK Package Installer".into(),
            title_vi: "Trình cài đặt gói APK".into(),
            package_state_en: format!("Resolved installer handler: {inst}"),
            package_state_vi: format!("Trình xử lý cài APK: {inst}"),
            runtime_capability_en: "System resolved INSTALL_PACKAGE intent.".into(),
            runtime_capability_vi: "Hệ thống phân giải được intent cài đặt APK.".into(),
            suggested_restore_package: None,
        });
    } else {
        items.push(HealthCheckItem {
            id: "installer".into(),
            status: HealthCheckStatus::Unknown,
            title_en: "APK Package Installer".into(),
            title_vi: "Trình cài đặt gói APK".into(),
            package_state_en: "Could not resolve INSTALL_PACKAGE activity via ADB.".into(),
            package_state_vi: "Không phân giải được activity cài APK qua ADB.".into(),
            runtime_capability_en:
                "Unknown — some OEMs restrict INSTALL_PACKAGE intent resolution from shell.".into(),
            runtime_capability_vi:
                "Chưa rõ — một số ROM giới hạn truy vấn intent cài đặt từ shell.".into(),
            suggested_restore_package: None,
        });
    }

    // 5. Default Dialer / SMS (Unsupported on non-telephony / TV / SDK < 29)
    if tv_env || !device.capabilities.has_telephony || (device.sdk_int > 0 && device.sdk_int < 29) {
        items.push(HealthCheckItem {
            id: "telephony-roles".into(),
            status: HealthCheckStatus::Unsupported,
            title_en: "Phone & SMS Roles".into(),
            title_vi: "Vai trò Điện thoại & Tin nhắn".into(),
            package_state_en: "Not applicable on this device or SDK version.".into(),
            package_state_vi: "Không áp dụng cho thiết bị không có SIM/TV hoặc Android < 10."
                .into(),
            runtime_capability_en: "Unsupported for automated role check on this form factor/SDK."
                .into(),
            runtime_capability_vi: "Không hỗ trợ kiểm tra role trên thiết bị/SDK này.".into(),
            suggested_restore_package: None,
        });
    } else if !dyn_snap.default_dialers.is_empty() && !dyn_snap.default_sms_apps.is_empty() {
        items.push(HealthCheckItem {
            id: "telephony-roles".into(),
            status: HealthCheckStatus::Healthy,
            title_en: "Phone & SMS Roles".into(),
            title_vi: "Vai trò Điện thoại & Tin nhắn".into(),
            package_state_en: "Default Dialer and SMS role holders are assigned.".into(),
            package_state_vi: "Đã có ứng dụng giữ vai trò Gọi điện và Nhắn tin mặc định.".into(),
            runtime_capability_en:
                "Role holders resolved; cellular call/SMS delivery depends on carrier/SIM.".into(),
            runtime_capability_vi:
                "Đã gắn role mặc định; nghe gọi thực tế còn phụ thuộc SIM/nhà mạng.".into(),
            suggested_restore_package: None,
        });
    } else {
        items.push(HealthCheckItem {
            id: "telephony-roles".into(),
            status: HealthCheckStatus::Warning,
            title_en: "Phone or SMS Role Unassigned".into(),
            title_vi: "Thiếu vai trò Gọi điện hoặc Tin nhắn".into(),
            package_state_en: format!(
                "Dialers: {}, SMS apps: {}",
                dyn_snap.default_dialers.len(),
                dyn_snap.default_sms_apps.len()
            ),
            package_state_vi: format!(
                "Gọi điện: {}, Tin nhắn: {}",
                dyn_snap.default_dialers.len(),
                dyn_snap.default_sms_apps.len()
            ),
            runtime_capability_en: "Verify default Phone and SMS apps in Android Settings.".into(),
            runtime_capability_vi:
                "Hãy kiểm tra lại ứng dụng Điện thoại/SMS mặc định trong Cài đặt.".into(),
            suggested_restore_package: None,
        });
    }

    // 6. Push & Notification Delivery (STRICT: never claim FCM works just because GMS is enabled!)
    if let Some(gms) = pkg_map.get("com.google.android.gms").copied() {
        if gms.state == PackageInstallState::Enabled {
            items.push(HealthCheckItem {
                id: "fcm-notifications".into(),
                status: HealthCheckStatus::Unknown,
                title_en: "Push & Notification Delivery (FCM)".into(),
                title_vi: "Nhận thông báo đẩy (FCM / Push)".into(),
                package_state_en: "Package com.google.android.gms is Enabled.".into(),
                package_state_vi: "Gói com.google.android.gms đang ở trạng thái Bật.".into(),
                runtime_capability_en: "Unknown — GMS being enabled does NOT prove live FCM push delivery or timely notifications (OEM battery optimization and network rules are not testable via read-only ADB).".into(),
                runtime_capability_vi: "Chưa thể xác minh — GMS đang bật KHÔNG đồng nghĩa thông báo đẩy (FCM) chắc chắn hoạt động (còn phụ thuộc tối ưu pin của hãng, mạng và quyền chạy nền).".into(),
                suggested_restore_package: None,
            });
        } else {
            restorable.push("com.google.android.gms".into());
            items.push(HealthCheckItem {
                id: "fcm-notifications".into(),
                status: HealthCheckStatus::Warning,
                title_en: "Google Play Services Disabled/Removed".into(),
                title_vi: "Google Play Services đã bị tắt/gỡ".into(),
                package_state_en: format!("com.google.android.gms is {:?}.", gms.state),
                package_state_vi: format!("com.google.android.gms đang ở trạng thái {:?}.", gms.state),
                runtime_capability_en: "Apps depending on Google Play Services or FCM push will likely fail notifications or sign-in.".into(),
                runtime_capability_vi: "Các app phụ thuộc Google Play Services hoặc FCM có thể mất thông báo hoặc lỗi đăng nhập.".into(),
                suggested_restore_package: Some("com.google.android.gms".into()),
            });
        }
    } else {
        items.push(HealthCheckItem {
            id: "fcm-notifications".into(),
            status: HealthCheckStatus::Unsupported,
            title_en: "Push & Notification Delivery (FCM)".into(),
            title_vi: "Nhận thông báo đẩy (FCM / Push)".into(),
            package_state_en:
                "Google Play Services (com.google.android.gms) is not present on this ROM.".into(),
            package_state_vi: "ROM này không cài đặt Google Play Services.".into(),
            runtime_capability_en: "Unsupported for GMS/FCM check on AOSP/non-GMS firmware.".into(),
            runtime_capability_vi: "Không áp dụng kiểm tra FCM trên ROM không có GMS.".into(),
            suggested_restore_package: None,
        });
    }

    // 7. Browser Link Handling
    if let Some(browser) = resolved_browser {
        items.push(HealthCheckItem {
            id: "browser".into(),
            status: HealthCheckStatus::Healthy,
            title_en: "Default Web Browser".into(),
            title_vi: "Trình duyệt mở liên kết".into(),
            package_state_en: format!("Resolved browser handler: {browser}"),
            package_state_vi: format!("Trình duyệt xử lý liên kết: {browser}"),
            runtime_capability_en: "External HTTPS links resolve to an installed browser.".into(),
            runtime_capability_vi: "Các liên kết web mở được bằng trình duyệt trên máy.".into(),
            suggested_restore_package: None,
        });
    } else {
        items.push(HealthCheckItem {
            id: "browser".into(),
            status: HealthCheckStatus::Warning,
            title_en: "No Default Web Browser Resolved".into(),
            title_vi: "Không tìm thấy trình duyệt mặc định".into(),
            package_state_en: "No activity resolved for https:// link intent.".into(),
            package_state_vi: "Không có ứng dụng nào nhận liên kết web https://.".into(),
            runtime_capability_en:
                "Clicking web links inside apps may fail until a browser is enabled/installed."
                    .into(),
            runtime_capability_vi:
                "Bấm link web trong app có thể không mở được nếu chưa bật/cài trình duyệt.".into(),
            suggested_restore_package: None,
        });
    }

    // 8. TV Core Services (TV only, Unsupported on phones)
    if !tv_env {
        items.push(HealthCheckItem {
            id: "tv-core".into(),
            status: HealthCheckStatus::Unsupported,
            title_en: "Android TV Settings & Remote".into(),
            title_vi: "Cài đặt TV & Điều khiển Bluetooth".into(),
            package_state_en: "Device is not an Android TV / Google TV / TV Box.".into(),
            package_state_vi: "Thiết bị không phải Android TV / Google TV / TV Box.".into(),
            runtime_capability_en: "Unsupported on phone/tablet form factor.".into(),
            runtime_capability_vi: "Không áp dụng cho điện thoại/máy tính bảng.".into(),
            suggested_restore_package: None,
        });
    } else if !dyn_snap.health.settings_verified || !dyn_snap.health.tv_services_verified {
        items.push(HealthCheckItem {
            id: "tv-core".into(),
            status: HealthCheckStatus::Unknown,
            title_en: "Android TV Settings & Remote".into(),
            title_vi: "Cài đặt TV & Điều khiển Bluetooth".into(),
            package_state_en:
                "TV protection probes could not fully verify TV Settings/TIF/BT remote.".into(),
            package_state_vi: "Chưa xác minh đầy đủ Cài đặt TV / HDMI / điều khiển Bluetooth."
                .into(),
            runtime_capability_en: "Unknown — TV service probe incomplete.".into(),
            runtime_capability_vi: "Chưa rõ — probe dịch vụ TV chưa đầy đủ.".into(),
            suggested_restore_package: None,
        });
    } else {
        items.push(HealthCheckItem {
            id: "tv-core".into(),
            status: HealthCheckStatus::Healthy,
            title_en: "Android TV Settings & Remote".into(),
            title_vi: "Cài đặt TV & Điều khiển Bluetooth".into(),
            package_state_en: format!(
                "TV Settings: {}, Input services: {}, BT remote services: {}",
                dyn_snap
                    .active_settings
                    .as_ref()
                    .map_or("none", |p| p.as_str()),
                dyn_snap.tv_input_services.len(),
                dyn_snap.bluetooth_remote_services.len()
            ),
            package_state_vi: format!(
                "Cài đặt TV: {}, Input TV: {}, Dịch vụ remote BT: {}",
                dyn_snap
                    .active_settings
                    .as_ref()
                    .map_or("không có", |p| p.as_str()),
                dyn_snap.tv_input_services.len(),
                dyn_snap.bluetooth_remote_services.len()
            ),
            runtime_capability_en: "Core TV Settings and input service packages resolved.".into(),
            runtime_capability_vi: "Các gói Cài đặt TV và dịch vụ ngõ vào vẫn đang hoạt động."
                .into(),
            suggested_restore_package: None,
        });
    }

    let overall_status = if items
        .iter()
        .any(|i| i.status == HealthCheckStatus::Critical)
    {
        HealthCheckStatus::Critical
    } else if items.iter().any(|i| i.status == HealthCheckStatus::Warning) {
        HealthCheckStatus::Warning
    } else if items.iter().any(|i| i.status == HealthCheckStatus::Unknown) {
        HealthCheckStatus::Unknown
    } else {
        HealthCheckStatus::Healthy
    };

    Ok(PostDebloatHealthReport {
        overall_status,
        user_id,
        items,
        restorable_packages: restorable,
    })
}

fn parse_health_probe_sections(raw: &str) -> (Option<String>, Option<String>) {
    enum Sec {
        None,
        Inst,
        Browser,
    }
    let mut sec = Sec::None;
    let mut inst = None;
    let mut browser = None;

    for line in raw.lines() {
        let t = line.trim();
        match t {
            "===PKG_INST===" => {
                sec = Sec::Inst;
                continue;
            }
            "===BROWSER===" => {
                sec = Sec::Browser;
                continue;
            }
            _ => {}
        }
        if t.is_empty() || t.starts_with("No activity") || !t.contains('/') {
            continue;
        }
        let pkg = t.split('/').next().unwrap_or("").trim();
        if !pkg.contains('.') || pkg.contains(' ') {
            continue;
        }
        match sec {
            Sec::Inst if inst.is_none() => inst = Some(pkg.to_string()),
            Sec::Browser if browser.is_none() => browser = Some(pkg.to_string()),
            _ => {}
        }
    }
    (inst, browser)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use appdock_adb::{
        AdbClient, AdbConnectionKind, AdbLimits,
        protocol::{SHELL_V2_ID_EXIT, SHELL_V2_ID_STDOUT},
    };
    use appdock_android::{
        DeviceCapabilities, DeviceFormFactor, PackageId, PackageOrigin, RomFamily,
    };
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    async fn read_cmd(sock: &mut TcpStream) -> Option<String> {
        let mut len_buf = [0u8; 4];
        sock.read_exact(&mut len_buf).await.ok()?;
        let len = usize::from_str_radix(std::str::from_utf8(&len_buf).ok()?, 16).ok()?;
        let mut buf = vec![0u8; len];
        sock.read_exact(&mut buf).await.ok()?;
        Some(String::from_utf8_lossy(&buf).into_owned())
    }

    async fn send_v2(sock: &mut TcpStream, stdout: &str) {
        let mut hdr = [0u8; 5];
        hdr[0] = SHELL_V2_ID_STDOUT;
        hdr[1..5].copy_from_slice(&(stdout.len() as u32).to_le_bytes());
        sock.write_all(&hdr).await.unwrap();
        sock.write_all(stdout.as_bytes()).await.unwrap();
        let exit_hdr = [SHELL_V2_ID_EXIT, 1, 0, 0, 0];
        sock.write_all(&exit_hdr).await.unwrap();
        sock.write_all(&[0u8]).await.unwrap();
    }

    #[tokio::test]
    async fn health_check_distinguishes_gms_enabled_from_fcm_runtime_unknown_and_unsupported() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                tokio::spawn(async move {
                    let Some(cmd) = read_cmd(&mut sock).await else {
                        return;
                    };
                    if cmd.starts_with("host:transport:") {
                        sock.write_all(b"OKAY").await.unwrap();
                        let Some(sub) = read_cmd(&mut sock).await else {
                            return;
                        };
                        if let Some(shell_cmd) = sub
                            .strip_prefix("shell,v2,raw:")
                            .or_else(|| sub.strip_prefix("shell,v2:"))
                        {
                            sock.write_all(b"OKAY").await.unwrap();
                            let out = if shell_cmd.contains("===HOME_ACTIVE===") {
                                "===HOME_ACTIVE===\ncom.android.launcher/.Launcher\n\
                                 ===HOME_ALL===\ncom.android.launcher/.Launcher\n\
                                 ===IME_ACTIVE===\ncom.google.ime\n\
                                 ===IME_ENABLED===\ncom.google.ime/.Ime\n\
                                 ===WEBVIEW===\nCurrent WebView package (name, version): (com.google.android.webview, 1)\n\
                                 ===DPM===\nno active\n\
                                 ===DIALER===\ncom.android.dialer\n\
                                 ===SMS===\ncom.android.mms\n\
                                 ===ACCESSIBILITY===\n"
                            } else {
                                "===PKG_INST===\ncom.android.packageinstaller/.PackageInstallerActivity\n\
                                 ===BROWSER===\ncom.android.chrome/com.google.android.apps.chrome.Main\n"
                            };
                            send_v2(&mut sock, out).await;
                        }
                    }
                });
            }
        });

        let client = AdbClient::new(addr, None, AdbLimits::default());
        let dev = DeviceFingerprint {
            physical_serial: "S1".into(),
            transport_serial: "S1".into(),
            connection: AdbConnectionKind::Usb,
            manufacturer: "OPPO".into(),
            brand: "OPPO".into(),
            model: "CPH".into(),
            market_name: None,
            android_release: "14".into(),
            sdk_int: 34,
            build_display_id: "CPH".into(),
            build_fingerprint: "fp".into(),
            locale: "en-US".into(),
            rom_family: RomFamily::ColorOs,
            form_factor: DeviceFormFactor::Phone,
            capabilities: DeviceCapabilities {
                has_telephony: true,
                ..DeviceCapabilities::default()
            },
            battery_percent: Some(85),
            display_name: "OPPO".into(),
        };
        let pkgs = vec![
            ScannedPackage {
                package_id: PackageId::parse("com.google.android.gms").unwrap(),
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk_path: "/system/priv-app/gms.apk".into(),
                has_launcher: false,
                has_leanback_launcher: false,
                apk_size_bytes: None,
            },
            ScannedPackage {
                package_id: PackageId::parse("com.android.providers.downloads").unwrap(),
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk_path: "/system/priv-app/dl.apk".into(),
                has_launcher: false,
                has_leanback_launcher: false,
                apk_size_bytes: None,
            },
        ];

        let rep = run_post_debloat_health_check(&client, &dev, 0, &pkgs, CancellationToken::new())
            .await
            .unwrap();
        let fcm = rep
            .items
            .iter()
            .find(|i| i.id == "fcm-notifications")
            .unwrap();
        // NEVER claim FCM works just because GMS is enabled!
        assert_eq!(fcm.status, HealthCheckStatus::Unknown);
        let tv = rep.items.iter().find(|i| i.id == "tv-core").unwrap();
        assert_eq!(tv.status, HealthCheckStatus::Unsupported);
    }
}
