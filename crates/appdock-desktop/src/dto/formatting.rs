//! Pure bilingual formatting, URL splitting, enum label mapping, and package ID humanization helpers.

use super::execution::WarningDto;
use appdock_android::{PackageInstallState, PackageOrigin};
use appdock_classify::{ClassificationConfidence, ClassificationSource, ClassificationTier};
use appdock_core::StepExecutionOutcome;
use appdock_safety::{PackageAction, Reversibility, SafetyWarning};

pub fn explain_step_failure_bilingual(
    raw_detail: Option<&str>,
    outcome: StepExecutionOutcome,
) -> (String, String) {
    let raw = raw_detail.unwrap_or("").trim();
    let lower = raw.to_ascii_lowercase();

    if raw.contains("Failure [-1000]") || raw.contains("DELETE_FAILED_INTERNAL_ERROR") {
        return (
            "Your phone's manufacturer blocks removing this system app (common on OPPO/ColorOS). Try disabling it instead.".into(),
            "Hãng điện thoại không cho phép gỡ hẳn ứng dụng hệ thống này (thường gặp trên máy OPPO/ColorOS). Hãy chọn \"Tắt\" thay vì \"Gỡ bỏ\".".into(),
        );
    }
    if raw.contains("DELETE_FAILED_USER_RESTRICTED") {
        return (
            "Blocked by your phone's security policy (e.g., Knox or device restriction). Try disabling it instead.".into(),
            "Bị chặn bởi chính sách bảo mật của máy (Knox hoặc giới hạn hãng). Hãy chọn \"Tắt\" thay vì \"Gỡ bỏ\".".into(),
        );
    }
    if raw.contains("DELETE_FAILED_DEVICE_POLICY_MANAGER") {
        return (
            "This app is locked by a work or school device administrator.".into(),
            "Ứng dụng này đang được khóa bởi quản trị thiết bị (công ty hoặc trường học).".into(),
        );
    }
    if raw.contains("NOT_INSTALLED_FOR_USER") || lower.contains("not installed for") {
        return (
            "This app is already removed or not installed on this phone.".into(),
            "Ứng dụng này đã được gỡ trước đó hoặc không có trên máy.".into(),
        );
    }
    if raw.contains("MANAGE_APP_OPS_MODES") {
        return (
            "Your phone blocked background restriction. Enable \"Disable permission monitoring\" in Developer Options and try again.".into(),
            "Điện thoại đang chặn quyền hạn chế chạy nền. Hãy mở Tùy chọn nhà phát triển → bật \"Tắt giám sát quyền\" rồi thử lại.".into(),
        );
    }
    if raw.contains("STANDBY_EXEMPTED") {
        return (
            "Android protects this app from background limits (system priority).".into(),
            "Android đang ưu tiên ứng dụng này nên không cho hạn chế chạy nền.".into(),
        );
    }
    if raw.contains("SecurityException")
        || lower.contains("permission denied")
        || lower.contains("insufficient shell permissions")
        || raw.contains("Cannot disable")
        || lower.contains("not allowed to change")
    {
        return (
            "Android does not allow modifying this locked system app from a computer.".into(),
            "Android không cho phép thay đổi ứng dụng hệ thống bị hãng khóa chặt này từ máy tính."
                .into(),
        );
    }
    if outcome == StepExecutionOutcome::Uncertain
        || outcome == StepExecutionOutcome::Interrupted
        || lower.contains("timed out")
        || lower.contains("timeout")
        || lower.contains("disconnect")
        || lower.contains("transport")
    {
        return (
            "Connection dropped before confirmation. Open Recovery to check the phone's current state.".into(),
            "Bị mất kết nối trước khi xác nhận xong. Hãy mở mục Khôi phục để kiểm tra lại trạng thái trên máy.".into(),
        );
    }
    if !raw.is_empty() {
        let concise = raw
            .split("Raw:")
            .next()
            .unwrap_or(raw)
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty() && !l.starts_with("at "))
            .unwrap_or(raw)
            .trim();
        let clipped = if concise.chars().count() > 180 {
            let s: String = concise.chars().take(180).collect();
            format!("{s}...")
        } else {
            concise.to_string()
        };
        return (clipped.clone(), clipped);
    }
    (
        "Device rejected the command without returning an error code.".into(),
        "Thiết bị từ chối thực hiện lệnh nhưng không trả về mã lỗi cụ thể.".into(),
    )
}

// Formatting Helpers (Pure functions, zero UI framework dependency)
// ---------------------------------------------------------------------------

pub const fn origin_str(o: PackageOrigin) -> &'static str {
    match o {
        PackageOrigin::User => "user",
        PackageOrigin::System => "system",
        PackageOrigin::UpdatedSystem => "updatedSystem",
    }
}

pub const fn state_str(s: PackageInstallState) -> &'static str {
    match s {
        PackageInstallState::Enabled => "enabled",
        PackageInstallState::Disabled => "disabled",
        PackageInstallState::UninstalledForUser => "uninstalledForUser",
    }
}

pub const fn tier_str(t: ClassificationTier) -> &'static str {
    match t {
        ClassificationTier::Recommended => "recommended",
        ClassificationTier::Optional => "optional",
        ClassificationTier::Advanced => "advanced",
        ClassificationTier::Expert => "expert",
        ClassificationTier::Unsafe => "unsafe",
        ClassificationTier::Unknown => "unknown",
    }
}

pub const fn confidence_str(c: ClassificationConfidence) -> &'static str {
    match c {
        ClassificationConfidence::EnforcedSafety => "enforcedSafety",
        ClassificationConfidence::Verified => "verified",
        ClassificationConfidence::High => "high",
        ClassificationConfidence::Medium => "medium",
        ClassificationConfidence::Community => "community",
        ClassificationConfidence::Unverified => "unverified",
    }
}

pub const fn source_kind_str(s: &ClassificationSource) -> &'static str {
    match s {
        ClassificationSource::DynamicProtection => "dynamicProtection",
        ClassificationSource::HardBlocklist => "hardBlocklist",
        ClassificationSource::AppDockCatalog { .. } => "appDockCatalog",
        ClassificationSource::ExternalUadNgFeed { .. } => "externalUadNg",
        ClassificationSource::Uncataloged => "uncataloged",
    }
}

pub const fn action_str(a: PackageAction) -> &'static str {
    match a {
        PackageAction::Disable => "disable",
        PackageAction::Enable => "enable",
        PackageAction::UninstallForUser { keep_data: false } => "remove",
        PackageAction::UninstallForUser { keep_data: true } => "removeKeepData",
        PackageAction::RestoreExisting => "restore",
        PackageAction::UninstallSystemUpdate => "resetUpdates",
    }
}

pub(super) const fn reversibility_str(r: Reversibility) -> &'static str {
    match r {
        Reversibility::ReversibleViaEnable => "reversibleViaEnable",
        Reversibility::ReversibleViaInstallExisting => "reversibleViaInstallExisting",
        Reversibility::ReversibleViaReupdate => "reversibleViaReupdate",
        Reversibility::IrreversibleUserDataLoss => "irreversibleUserDataLoss",
    }
}

pub(super) fn friendly_snapshot_label(raw: &str, vi: bool) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with("Auto pre-operation") {
        if vi {
            "Tự động lưu trước thao tác".into()
        } else {
            "Auto-saved before changes".into()
        }
    } else if trimmed.starts_with("CLI pre-op") {
        if vi {
            "Tự động lưu (CLI)".into()
        } else {
            "Auto-saved (CLI)".into()
        }
    } else if trimmed.eq_ignore_ascii_case("Saved state") || trimmed.is_empty() {
        if vi {
            "Lưu thủ công".into()
        } else {
            "Manual save".into()
        }
    } else {
        trimmed.to_string()
    }
}

pub(super) fn format_warning_bilingual(w: &SafetyWarning) -> WarningDto {
    match w {
        SafetyWarning::DowngradedToDisable { package_id, .. } => {
            let name = humanize_package_id(package_id.as_str());
            WarningDto {
                en: format!(
                    "{name} is a system app - switched to Disable in Safe Mode so it can be re-enabled anytime."
                ),
                vi: format!(
                    "{name} là ứng dụng hệ thống - tự động chuyển sang Tắt ở Chế độ An toàn để dễ bật lại."
                ),
            }
        }
        SafetyWarning::IrreversibleUserDataLoss { package_id, .. } => {
            let name = humanize_package_id(package_id.as_str());
            WarningDto {
                en: format!(
                    "Removing {name} permanently deletes all its data (logins, messages, saved files) and cannot be undone."
                ),
                vi: format!(
                    "Gỡ {name} sẽ xóa toàn bộ dữ liệu bên trong (đăng nhập, tin nhắn, tệp đã lưu) và không thể khôi phục."
                ),
            }
        }
        SafetyWarning::DefaultRoleAffected { package_id, role } => {
            let name = humanize_package_id(package_id.as_str());
            WarningDto {
                en: format!("{name} is currently assigned as a default system app ({role})."),
                vi: format!("{name} đang được đặt làm ứng dụng mặc định ({role})."),
            }
        }
        SafetyWarning::AccessibilityServiceAffected { package_id } => {
            let name = humanize_package_id(package_id.as_str());
            WarningDto {
                en: format!("{name} provides an active accessibility service."),
                vi: format!("{name} đang cung cấp dịch vụ trợ năng trên thiết bị."),
            }
        }
        SafetyWarning::UpdatedSystemRequiresTwoSteps { package_id } => {
            let name = humanize_package_id(package_id.as_str());
            WarningDto {
                en: format!(
                    "{name} has updates installed; factory files remain on the system partition."
                ),
                vi: format!(
                    "{name} đã có bản cập nhật; bản gốc vẫn được giữ trên phân vùng hệ thống."
                ),
            }
        }
        SafetyWarning::DependencyNotice {
            package_id,
            needed_by,
        } => {
            let name = humanize_package_id(package_id.as_str());
            let deps = needed_by.join(", ");
            WarningDto {
                en: format!("{name} may be used by: {deps}."),
                vi: format!("{name} có thể được sử dụng bởi: {deps}."),
            }
        }
    }
}

pub fn split_summary_urls(raw: &str) -> (String, Vec<String>) {
    let mut clean_lines = Vec::new();
    let mut urls = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            urls.push(trimmed.to_string());
            continue;
        }
        let mut kept = Vec::new();
        for tok in trimmed.split_whitespace() {
            let stripped =
                tok.trim_matches(|c| matches!(c, '(' | ')' | '[' | ']' | '<' | '>' | ',' | '.'));
            if stripped.starts_with("http://") || stripped.starts_with("https://") {
                urls.push(stripped.to_string());
            } else {
                kept.push(tok);
            }
        }
        let cleaned = kept.join(" ");
        let cleaned = cleaned.trim_end_matches(':').trim();
        if !cleaned.is_empty() {
            clean_lines.push(cleaned.to_string());
        }
    }
    (clean_lines.join("\n"), urls)
}

pub fn humanize_package_id(pkg: &str) -> String {
    match pkg {
        "android" => return "Android System".into(),
        "com.android.systemui" => return "System UI".into(),
        "com.android.settings" => return "Settings".into(),
        "com.android.phone" => return "Phone Services".into(),
        "com.android.launcher" | "com.android.launcher3" => return "Home Screen".into(),
        "com.android.chrome" => return "Google Chrome".into(),
        "com.android.vending" => return "Google Play Store".into(),
        "com.google.android.gms" => return "Google Play Services".into(),
        "com.google.android.gsf" => return "Google Services Framework".into(),
        "com.google.android.webview" => return "Android System WebView".into(),
        "com.google.android.youtube" => return "YouTube".into(),
        "com.google.android.gm" => return "Gmail".into(),
        "com.google.android.apps.maps" => return "Google Maps".into(),
        "com.google.android.apps.photos" => return "Google Photos".into(),
        "com.google.android.apps.docs" => return "Google Drive".into(),
        "com.google.android.calendar" => return "Google Calendar".into(),
        "com.google.android.inputmethod.latin" => return "Gboard".into(),
        "com.facebook.katana" => return "Facebook".into(),
        "com.facebook.orca" => return "Messenger".into(),
        "com.facebook.system" => return "Meta App Installer".into(),
        "com.facebook.appmanager" => return "Meta App Manager".into(),
        "com.facebook.services" => return "Meta Services".into(),
        "com.instagram.android" => return "Instagram".into(),
        "com.whatsapp" => return "WhatsApp".into(),
        "com.zhiliaoapp.musically" | "com.ss.android.ugc.trill" => return "TikTok".into(),
        "com.zing.zalo" => return "Zalo".into(),
        "com.vng.inputmethod.labankey" => return "Laban Key".into(),
        "com.adobe.lrmobile" => return "Adobe Lightroom".into(),
        "com.agoda.mobile.consumer" => return "Agoda".into(),
        "cn.wps.moffice_eng" => return "WPS Office".into(),
        "com.heytap.market" => return "App Market".into(),
        "com.heytap.browser" => return "Trình Duyệt".into(),
        "com.heytap.cloud" => return "HeyTap Cloud".into(),
        "com.heytap.mall" => return "OPPO Store".into(),
        "com.heytap.music" => return "Nhạc".into(),
        "com.nearme.gamecenter" => return "Game Center".into(),
        "com.coloros.gallery3d" => return "Ảnh".into(),
        "com.coloros.alarmclock" => return "Đồng hồ".into(),
        "com.coloros.calculator" => return "Máy tính".into(),
        "com.coloros.note" => return "Ghi chú".into(),
        "com.coloros.filemanager" => return "Quản lý tệp".into(),
        "com.coloros.soundrecorder" => return "Ghi âm".into(),
        "com.coloros.weather2" => return "Thời tiết".into(),
        "com.coloros.compass2" => return "La bàn".into(),
        "com.coloros.video" => return "Video".into(),
        "com.coloros.phonemanager" => return "Trình quản lý điện thoại".into(),
        "com.coloros.backuprestore" => return "Sao lưu & Khôi phục".into(),
        "com.oplus.camera" => return "Máy ảnh".into(),
        "com.oplus.videoeditor" => return "Soloop Cut".into(),
        "com.coloros.relax" => return "O Relax".into(),
        "com.coloros.oshare" => return "O+ Share".into(),
        "com.heytap.pictorial" => return "Lock Screen Magazine".into(),
        "com.oplus.screenrecorder" => return "Screen Recorder".into(),
        "com.oplus.melody" => return "Wireless Earphones".into(),
        "com.oplus.themestore" => return "Cửa hàng chủ đề".into(),
        "com.oplus.games" => return "Trò chơi".into(),
        "com.android.mms" => return "Tin nhắn".into(),
        "com.android.contacts" => return "Danh bạ".into(),
        "com.mic.bluezone" => return "PC-Covid".into(),
        "com.gsm.customer" => return "Xanh SM".into(),
        "com.snowcorp.soda.android" => return "SODA".into(),
        "com.mm.android.smartlifeiot" => return "Smart Life".into(),
        "com.niksoftware.snapseed" => return "Snapseed".into(),
        "com.netflix.mediaclient" => return "Netflix".into(),
        "com.google.android.apps.nbu.files" => return "Files by Google".into(),
        "com.google.android.keep" => return "Google Keep".into(),
        "com.google.android.googlequicksearchbox" => return "Google".into(),
        "com.google.ar.lens" => return "Google Lens".into(),
        "com.google.android.apps.googleassistant" => return "Google Assistant".into(),
        "com.mi.android.globalFileexplorer" => return "File Manager".into(),
        "com.vivo.easyshare" => return "EasyShare".into(),
        "com.shopee.vn" => return "Shopee".into(),
        "com.lazada.android" => return "Lazada".into(),
        "com.grabtaxi.passenger" => return "Grab".into(),
        "com.mbmobile" => return "MB Bank".into(),
        "com.vnid" => return "VNeID".into(),
        "com.coccoc.trinhduyet" => return "Cốc Cốc".into(),
        _ => {}
    }

    let parts: Vec<&str> = pkg.split('.').collect();
    if parts.len() <= 1 {
        return title_case_token(pkg);
    }
    let generic = [
        "com", "org", "net", "io", "cn", "vn", "app", "android", "mobile",
    ];
    let meaningful: Vec<&str> = parts
        .iter()
        .copied()
        .skip_while(|p| generic.contains(&p.to_ascii_lowercase().as_str()))
        .collect();
    let chosen: Vec<&str> = if meaningful.is_empty() {
        parts
            .iter()
            .copied()
            .rev()
            .take(2)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect()
    } else if meaningful.len() <= 2 {
        meaningful
    } else {
        meaningful[meaningful.len() - 2..].to_vec()
    };
    let words: Vec<String> = chosen
        .into_iter()
        .flat_map(|seg| seg.split(['_', '-']))
        .filter(|tok| !tok.is_empty())
        .map(title_case_token)
        .collect();
    if words.is_empty() {
        pkg.to_string()
    } else {
        words.join(" ")
    }
}

fn title_case_token(token: &str) -> String {
    match token.to_ascii_lowercase().as_str() {
        "ui" => return "UI".into(),
        "ime" => return "IME".into(),
        "sim" => return "SIM".into(),
        "sms" => return "SMS".into(),
        "mms" => return "MMS".into(),
        "nfc" => return "NFC".into(),
        "vpn" => return "VPN".into(),
        "gps" => return "GPS".into(),
        "adb" => return "ADB".into(),
        "sdk" => return "SDK".into(),
        "apk" => return "APK".into(),
        "ai" => return "AI".into(),
        "ar" => return "AR".into(),
        "ota" => return "OTA".into(),
        "oppo" => return "OPPO".into(),
        "oplus" => return "OPlus".into(),
        "miui" => return "MIUI".into(),
        "webview" => return "WebView".into(),
        "bluetooth" => return "Bluetooth".into(),
        "wifi" => return "Wi-Fi".into(),
        _ => {}
    }
    let mut chars = token.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => {
            let mut out = String::with_capacity(token.len());
            for c in first.to_uppercase() {
                out.push(c);
            }
            out.push_str(chars.as_str());
            out
        }
    }
}
