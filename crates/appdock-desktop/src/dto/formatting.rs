//! Pure bilingual formatting, URL splitting, enum label mapping, and package ID humanization helpers.

use super::execution::WarningDto;
use appdock_android::{PackageInstallState, PackageOrigin};
use appdock_classify::{ClassificationConfidence, ClassificationSource, ClassificationTier};
use appdock_core::StepExecutionOutcome;
use appdock_safety::{BlockReason, BlockedItem, PackageAction, Reversibility, SafetyWarning};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepFailureExplanation {
    /// One of `"oemBlocked"`, `"deepSleeping"`, `"stateChanged"`, `"connectionLost"`, or `"failed"`.
    pub category: &'static str,
    pub en: String,
    pub vi: String,
}

pub fn classify_and_explain_step_failure(
    raw_detail: Option<&str>,
    outcome: StepExecutionOutcome,
    action: Option<&str>,
) -> StepFailureExplanation {
    let raw = raw_detail.unwrap_or("").trim();
    let lower = raw.to_ascii_lowercase();

    if lower.contains("post-condition mismatch") {
        let expects_disabled =
            lower.contains("expected state disabled") || action == Some("disable");
        let expects_removed = lower.contains("expected state uninstalledforuser")
            || lower.contains("expected state absent")
            || matches!(action, Some("remove" | "removeKeepData"));
        let expects_enabled = lower.contains("expected state enabled")
            || matches!(action, Some("enable" | "restore" | "resetUpdates"));

        if expects_disabled {
            return StepFailureExplanation {
                category: "oemBlocked",
                en: "Your phone's manufacturer blocks disabling this system app from a computer — it remains active."
                    .into(),
                vi: "Hãng điện thoại khóa không cho tắt ứng dụng hệ thống này từ máy tính — ứng dụng vẫn đang bật như cũ."
                    .into(),
            };
        }
        if expects_removed {
            return StepFailureExplanation {
                category: "oemBlocked",
                en: "Your phone's manufacturer blocks removing this system app from a computer. Try \"Disable\" instead."
                    .into(),
                vi: "Hãng điện thoại khóa không cho gỡ bỏ ứng dụng hệ thống này từ máy tính. Hãy thử chọn \"Tắt\" thay thế."
                    .into(),
            };
        }
        if expects_enabled {
            return StepFailureExplanation {
                category: "oemBlocked",
                en: "Your phone did not allow re-enabling this app from a computer. Open Settings → Apps on your phone to enable it directly."
                    .into(),
                vi: "Điện thoại không cho phép bật lại ứng dụng này từ máy tính. Hãy mở Cài đặt → Ứng dụng trên điện thoại để bật trực tiếp."
                    .into(),
            };
        }
        return StepFailureExplanation {
            category: "oemBlocked",
            en: "Your phone ignored this change and kept the app in its previous state.".into(),
            vi: "Điện thoại không chấp nhận thay đổi này và giữ nguyên trạng thái cũ của ứng dụng."
                .into(),
        };
    }

    if lower.contains("toctou drift") || lower.contains("expected before_state") {
        return StepFailureExplanation {
            category: "stateChanged",
            en: "This app's state changed on your phone before applying. Refresh the list and try again."
                .into(),
            vi: "Trạng thái ứng dụng vừa thay đổi trên điện thoại trước khi thực hiện. Hãy làm mới danh sách rồi thử lại."
                .into(),
        };
    }

    if raw.contains("Failure [-1000]") || raw.contains("DELETE_FAILED_INTERNAL_ERROR") {
        return StepFailureExplanation {
            category: "oemBlocked",
            en: "Your phone's manufacturer blocks removing this system app (common on OPPO/ColorOS). Try \"Disable\" instead."
                .into(),
            vi: "Hãng điện thoại khóa không cho gỡ bỏ ứng dụng hệ thống này (thường gặp trên OPPO/ColorOS). Hãy thử chọn \"Tắt\" thay thế."
                .into(),
        };
    }
    if raw.contains("DELETE_FAILED_USER_RESTRICTED") {
        return StepFailureExplanation {
            category: "oemBlocked",
            en: "Blocked by your phone's security policy (e.g., Knox or manufacturer restriction). Try \"Disable\" instead."
                .into(),
            vi: "Bị chặn bởi chính sách bảo mật của hãng (Knox hoặc giới hạn hệ thống). Hãy thử chọn \"Tắt\" thay thế."
                .into(),
        };
    }
    if raw.contains("DELETE_FAILED_DEVICE_POLICY_MANAGER") {
        return StepFailureExplanation {
            category: "oemBlocked",
            en: "This app is locked by a work or school device administrator.".into(),
            vi: "Ứng dụng này đang bị khóa bởi quản trị thiết bị (công ty hoặc trường học).".into(),
        };
    }
    if raw.contains("NOT_INSTALLED_FOR_USER")
        || lower.contains("not installed for")
        || lower.contains("unknown package")
        || lower.contains("doesn't exist")
    {
        return StepFailureExplanation {
            category: "stateChanged",
            en: "This app is already removed or not installed on this profile.".into(),
            vi: "Ứng dụng này đã được gỡ trước đó hoặc không có trên hồ sơ hiện tại.".into(),
        };
    }
    if raw.contains("MANAGE_APP_OPS_MODES") {
        return StepFailureExplanation {
            category: "oemBlocked",
            en: "Your phone blocked background restriction. Enable \"Disable permission monitoring\" in Developer Options and try again."
                .into(),
            vi: "Điện thoại đang chặn quyền hạn chế chạy nền. Hãy mở Tùy chọn nhà phát triển → bật \"Tắt giám sát quyền\" rồi thử lại."
                .into(),
        };
    }
    if raw.contains("STANDBY_EXEMPTED") {
        return StepFailureExplanation {
            category: "oemBlocked",
            en: "Android protects this app from background limits (system priority).".into(),
            vi: "Android đang ưu tiên ứng dụng này nên không cho hạn chế chạy nền.".into(),
        };
    }
    if raw.contains("DEEP_SLEEPING_APP") {
        return StepFailureExplanation {
            category: "deepSleeping",
            en: "This app is in Deep Sleep mode (auto-disabled by your phone to save battery). Open it directly on your phone to wake it up, or remove it from Deep Sleeping Apps in Battery settings."
                .into(),
            vi: "Ứng dụng đang ở chế độ Nghỉ sâu (điện thoại tự cho ngủ để tiết kiệm pin). Hãy mở trực tiếp ứng dụng trên điện thoại để đánh thức, hoặc gỡ khỏi mục Ứng dụng nghỉ sâu trong Cài đặt Pin."
                .into(),
        };
    }
    if raw.contains("SecurityException")
        || lower.contains("permission denied")
        || lower.contains("insufficient shell permissions")
        || lower.contains("cannot disable")
        || lower.contains("not allowed to change")
    {
        if action == Some("enable") {
            return StepFailureExplanation {
                category: "oemBlocked",
                en: "Android blocked re-enabling this app from a computer. Open App Settings on your phone to enable it directly."
                    .into(),
                vi: "Android chặn bật lại ứng dụng này từ máy tính. Hãy mở Cài đặt ứng dụng trên điện thoại để bật trực tiếp."
                    .into(),
            };
        }
        return StepFailureExplanation {
            category: "oemBlocked",
            en: "Your phone's manufacturer blocks modifying this protected system app from a computer."
                .into(),
            vi: "Hãng điện thoại khóa không cho thay đổi ứng dụng hệ thống được bảo vệ này từ máy tính."
                .into(),
        };
    }
    if outcome == StepExecutionOutcome::Uncertain
        || outcome == StepExecutionOutcome::Interrupted
        || lower.contains("timed out")
        || lower.contains("timeout")
        || lower.contains("disconnect")
        || lower.contains("transport")
    {
        return StepFailureExplanation {
            category: "connectionLost",
            en: "Connection dropped before confirmation. Open Recovery to check the phone's current state."
                .into(),
            vi: "Mất kết nối trước khi xác nhận xong. Hãy mở mục Khôi phục để đối chiếu trạng thái trên máy."
                .into(),
        };
    }
    StepFailureExplanation {
        category: "failed",
        en: "Your phone rejected this change and kept the app in its previous state.".into(),
        vi: "Điện thoại từ chối thay đổi này và giữ nguyên trạng thái cũ của ứng dụng.".into(),
    }
}

pub fn explain_step_failure_bilingual(
    raw_detail: Option<&str>,
    outcome: StepExecutionOutcome,
) -> (String, String) {
    let exp = classify_and_explain_step_failure(raw_detail, outcome, None);
    (exp.en, exp.vi)
}

pub fn explain_blocked_item_bilingual(item: &BlockedItem) -> (String, String) {
    match &item.reason {
        BlockReason::HardBlocklist { .. } => (
            "Core Android system component — locked to prevent device failure or bootloop.".into(),
            "Thành phần hệ thống cốt lõi của Android — được khóa để tránh lỗi máy hoặc treo logo."
                .into(),
        ),
        BlockReason::DynamicActiveLauncher => (
            "Currently your active Home Screen launcher. Switch to another launcher first.".into(),
            "Đang là màn hình chính mặc định. Hãy chuyển sang trình khởi chạy khác trước khi thay đổi."
                .into(),
        ),
        BlockReason::DynamicLastRemainingLauncher => (
            "Last remaining Home Screen launcher on this profile — cannot be disabled or removed."
                .into(),
            "Là màn hình chính duy nhất còn lại trên hồ sơ này — không thể tắt hoặc gỡ.".into(),
        ),
        BlockReason::DynamicActiveIme => (
            "Currently your active keyboard. Switch default keyboard first.".into(),
            "Đang là bàn phím mặc định. Hãy chuyển sang bàn phím khác trước khi thay đổi.".into(),
        ),
        BlockReason::DynamicLastRemainingIme => (
            "Last remaining keyboard on this profile — cannot be disabled or removed.".into(),
            "Là bàn phím duy nhất còn lại trên máy — không thể tắt hoặc gỡ.".into(),
        ),
        BlockReason::DynamicActiveWebView => (
            "Currently your active system WebView (used by apps to show web content).".into(),
            "Đang là thành phần WebView hệ thống (nhiều ứng dụng cần để hiển thị nội dung).".into(),
        ),
        BlockReason::DynamicLastRemainingWebView => (
            "Last remaining system WebView — cannot be disabled or removed.".into(),
            "Là thành phần WebView duy nhất còn lại — không thể tắt hoặc gỡ.".into(),
        ),
        BlockReason::DynamicMdmOwner => (
            "Managed by a work or school device administrator (MDM).".into(),
            "Đang được quản lý bởi quản trị thiết bị (công ty hoặc trường học).".into(),
        ),
        BlockReason::DynamicActiveSettings => (
            "System Settings app — required to configure and recover your device.".into(),
            "Ứng dụng Cài đặt hệ thống — cần thiết để thiết lập và khôi phục máy.".into(),
        ),
        BlockReason::DynamicTvCoreService { .. } => (
            "Essential Android TV system/remote service — locked to keep your TV usable.".into(),
            "Dịch vụ cốt lõi của Android TV / điều khiển từ xa — được khóa để tránh mất điều khiển."
                .into(),
        ),
        BlockReason::ProbeFailedClosed { .. } => (
            "Safety check could not verify all essential system roles; destructive change was blocked for safety."
                .into(),
            "Chưa xác minh được đầy đủ các thành phần cốt lõi của máy nên AppDock tạm chặn để đảm bảo an toàn."
                .into(),
        ),
        BlockReason::SafeModeSystemUninstallBlocked => (
            "Removing system apps is locked in Safe Mode. Use Disable or switch to Expert Mode."
                .into(),
            "Gỡ ứng dụng hệ thống bị khóa ở Chế độ An toàn. Hãy dùng Tắt hoặc chuyển Chế độ Chuyên gia."
                .into(),
        ),
        BlockReason::NoOpAlreadyInTargetState => (
            "This app is already in the requested state.".into(),
            "Ứng dụng này hiện đã ở đúng trạng thái bạn chọn.".into(),
        ),
        BlockReason::InvalidStateTransition { .. } => (
            "This action is not available for the app's current state.".into(),
            "Không thể áp dụng thao tác này với trạng thái hiện tại của ứng dụng.".into(),
        ),
        BlockReason::PackageNotFoundOnDevice => (
            "This app was not found on the selected profile.".into(),
            "Không tìm thấy ứng dụng này trên hồ sơ đang chọn.".into(),
        ),
        BlockReason::DuplicatePackageInRequest => (
            "Duplicate entry in the same request.".into(),
            "Ứng dụng bị trùng trong cùng một yêu cầu.".into(),
        ),
    }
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

pub(super) fn format_warning_bilingual_with_labels(
    w: &SafetyWarning,
    cached_labels: &HashMap<String, String>,
) -> WarningDto {
    let resolve = |pid: &str| {
        cached_labels
            .get(pid)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map_or_else(|| humanize_package_id(pid), ToString::to_string)
    };
    match w {
        SafetyWarning::DowngradedToDisable { package_id, .. } => {
            let name = resolve(package_id.as_str());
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
            let name = resolve(package_id.as_str());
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
            let name = resolve(package_id.as_str());
            WarningDto {
                en: format!("{name} is currently assigned as a default system app ({role})."),
                vi: format!("{name} đang được đặt làm ứng dụng mặc định ({role})."),
            }
        }
        SafetyWarning::AccessibilityServiceAffected { package_id } => {
            let name = resolve(package_id.as_str());
            WarningDto {
                en: format!("{name} provides an active accessibility service."),
                vi: format!("{name} đang cung cấp dịch vụ trợ năng trên thiết bị."),
            }
        }
        SafetyWarning::UpdatedSystemRequiresTwoSteps { package_id } => {
            let name = resolve(package_id.as_str());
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
            let name = resolve(package_id.as_str());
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use appdock_android::PackageId;

    #[test]
    fn post_condition_mismatch_produces_clear_bilingual_oem_blocked_messages() {
        let disable_err = classify_and_explain_step_failure(
            Some(
                "Post-condition mismatch: command returned 0, expected state Disabled but device still reports Enabled",
            ),
            StepExecutionOutcome::Failed,
            Some("disable"),
        );
        assert_eq!(disable_err.category, "oemBlocked");
        assert!(!disable_err.vi.contains("Post-condition"));
        assert!(disable_err.vi.contains("Hãng điện thoại khóa"));
        assert!(disable_err.en.contains("blocks disabling"));

        let remove_err = classify_and_explain_step_failure(
            Some(
                "Post-condition mismatch: command returned 0, expected state UninstalledForUser but device still reports Enabled",
            ),
            StepExecutionOutcome::Failed,
            Some("remove"),
        );
        assert_eq!(remove_err.category, "oemBlocked");
        assert!(!remove_err.vi.contains("Post-condition"));
        assert!(remove_err.vi.contains("Tắt"));

        let enable_err = classify_and_explain_step_failure(
            Some(
                "Post-condition mismatch: command returned 0, expected state Enabled but device still reports Disabled",
            ),
            StepExecutionOutcome::Failed,
            Some("enable"),
        );
        assert_eq!(enable_err.category, "oemBlocked");
        assert!(enable_err.vi.contains("Cài đặt"));
    }

    #[test]
    fn unknown_adb_errors_never_leak_raw_english_jargon_into_vietnamese() {
        let raw_adb = classify_and_explain_step_failure(
            Some("ADB command failed (exit_code=255): Error: java.lang.IllegalStateException"),
            StepExecutionOutcome::Failed,
            Some("disable"),
        );
        assert_eq!(raw_adb.category, "failed");
        assert!(!raw_adb.vi.contains("ADB command failed"));
        assert!(raw_adb.vi.contains("giữ nguyên trạng thái cũ"));

        let drift = classify_and_explain_step_failure(
            Some("TOCTOU drift: expected before_state=Enabled, observed Disabled"),
            StepExecutionOutcome::Skipped,
            Some("disable"),
        );
        assert_eq!(drift.category, "stateChanged");
        assert!(!drift.vi.contains("TOCTOU"));
    }

    #[test]
    fn deep_sleeping_and_enable_security_exception_explain_accurately() {
        let deep = classify_and_explain_step_failure(
            Some("DEEP_SLEEPING_APP (enabled=4 / auto_disabler): Insufficient shell permissions"),
            StepExecutionOutcome::Failed,
            Some("enable"),
        );
        assert_eq!(deep.category, "deepSleeping");
        assert!(deep.vi.contains("Nghỉ sâu"));
        assert!(!deep.vi.contains("ứng dụng hệ thống"));
        assert!(deep.en.contains("Deep Sleep"));

        let enable_sec = classify_and_explain_step_failure(
            Some(
                "Insufficient shell permissions / OEM policy denied action: java.lang.SecurityException: Shell cannot change component state",
            ),
            StepExecutionOutcome::Failed,
            Some("enable"),
        );
        assert_eq!(enable_sec.category, "oemBlocked");
        assert!(!enable_sec.vi.contains("ứng dụng hệ thống"));
        assert!(enable_sec.vi.contains("Cài đặt ứng dụng"));
    }

    #[test]
    fn blocked_items_translate_to_clear_bilingual_reasons() {
        let blocked = BlockedItem {
            package_id: PackageId::parse("com.android.systemui").unwrap(),
            requested_action: PackageAction::Disable,
            reason: BlockReason::HardBlocklist {
                reason: "SystemUI".into(),
            },
            explanation: "Hard-blocked critical package: SystemUI".into(),
        };
        let (en, vi) = explain_blocked_item_bilingual(&blocked);
        assert!(en.contains("Core Android"));
        assert!(vi.contains("cốt lõi"));
    }
}
