//! Strictly typed, safety-gated control actions for runtime permissions, allowlisted AppOps,
//! App Standby Buckets, Clear Cache (SDK 33+ ONLY — never falls back to `pm clear`), and Clear Data.
//!
//! [`ValidatedControlPlan`] is sealed: no public constructor, no `Deserialize`, no `Default`.
//! Every control mutation must pass [`validate_control_plan`] before execution.

use crate::blocklist::hard_block_reason_for_device;
use crate::error::{SafetyError, SafetyResult};
use crate::plan::{DEFAULT_MAX_PLAN_AGE_SECS, OperationTarget, SafetyMode};
use crate::probes::DynamicProtectionSnapshot;
use appdock_android::{
    DeviceFingerprint, PackageDetails, PackageId, PackageOrigin, RomFamily, ScannedPackage,
    StandbyBucket,
};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Strictly allowlisted AppOps operations (NO arbitrary raw AppOps command console).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ManagedAppOp {
    SystemAlertWindow,
    RequestInstallPackages,
    RunInBackground,
    RunAnyInBackground,
    PostNotification,
    WriteSettings,
    GetUsageStats,
    StartForeground,
}

impl ManagedAppOp {
    pub const fn as_cli_name(self) -> &'static str {
        match self {
            Self::SystemAlertWindow => "SYSTEM_ALERT_WINDOW",
            Self::RequestInstallPackages => "REQUEST_INSTALL_PACKAGES",
            Self::RunInBackground => "RUN_IN_BACKGROUND",
            Self::RunAnyInBackground => "RUN_ANY_IN_BACKGROUND",
            Self::PostNotification => "POST_NOTIFICATION",
            Self::WriteSettings => "WRITE_SETTINGS",
            Self::GetUsageStats => "GET_USAGE_STATS",
            Self::StartForeground => "START_FOREGROUND",
        }
    }

    pub fn from_name(raw: &str) -> Option<Self> {
        match raw.trim() {
            "SYSTEM_ALERT_WINDOW" | "systemAlertWindow" => Some(Self::SystemAlertWindow),
            "REQUEST_INSTALL_PACKAGES" | "requestInstallPackages" => {
                Some(Self::RequestInstallPackages)
            }
            "RUN_IN_BACKGROUND" | "runInBackground" => Some(Self::RunInBackground),
            "RUN_ANY_IN_BACKGROUND" | "runAnyInBackground" => Some(Self::RunAnyInBackground),
            "POST_NOTIFICATION" | "postNotification" => Some(Self::PostNotification),
            "WRITE_SETTINGS" | "writeSettings" => Some(Self::WriteSettings),
            "GET_USAGE_STATS" | "getUsageStats" => Some(Self::GetUsageStats),
            "START_FOREGROUND" | "startForeground" => Some(Self::StartForeground),
            _ => None,
        }
    }
}

/// Non-boolean Android AppOps modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AppOpMode {
    Allow,
    Ignore,
    Deny,
    Default,
    Foreground,
}

impl AppOpMode {
    pub const fn as_cli_name(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Ignore => "ignore",
            Self::Deny => "deny",
            Self::Default => "default",
            Self::Foreground => "foreground",
        }
    }

    pub fn from_name(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "allow" => Some(Self::Allow),
            "ignore" => Some(Self::Ignore),
            "deny" => Some(Self::Deny),
            "default" => Some(Self::Default),
            "foreground" => Some(Self::Foreground),
            _ => None,
        }
    }

    pub const fn is_restrictive(self) -> bool {
        matches!(self, Self::Ignore | Self::Deny)
    }
}

/// Strictly typed advanced app management operation (distinct from package enable/disable/uninstall).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ControlAction {
    GrantRuntimePermission {
        permission: String,
    },
    RevokeRuntimePermission {
        permission: String,
    },
    SetAppOp {
        op: ManagedAppOp,
        mode: AppOpMode,
    },
    SetStandbyBucket {
        bucket: StandbyBucket,
    },
    ClearCache,
    ClearData,
    /// Standalone Android 13+ (SDK 33+) opt-in unlock for sideloaded Restricted Settings.
    /// NEVER bundled into Tamed Mode or auto-executed.
    AllowRestrictedSettings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TameLevel {
    Gentle,
    Balanced,
    Aggressive,
}

impl TameLevel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Gentle => "Gentle",
            Self::Balanced => "Balanced",
            Self::Aggressive => "Aggressive",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "gentle" => Some(Self::Gentle),
            "balanced" => Some(Self::Balanced),
            "aggressive" => Some(Self::Aggressive),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)]
pub struct TameCapabilities {
    pub sdk_int: u32,
    pub rom_family: RomFamily,
    pub supports_standby_bucket: bool,
    pub supports_restricted_bucket: bool,
    pub supports_run_any_in_background: bool,
    pub supports_run_in_background: bool,
    pub supports_start_foreground: bool,
    pub supports_post_notification_op: bool,
    pub standby_exempted_on_device: bool,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TamePlanProposal {
    pub level: TameLevel,
    pub actions: Vec<ControlAction>,
    pub capabilities: TameCapabilities,
    pub requires_aggressive_ack: bool,
    pub warnings_en: Vec<String>,
    pub warnings_vi: Vec<String>,
}

impl ControlAction {
    pub fn as_journal_label(&self) -> String {
        match self {
            Self::GrantRuntimePermission { permission } => format!("GrantPerm:{permission}"),
            Self::RevokeRuntimePermission { permission } => format!("RevokePerm:{permission}"),
            Self::SetAppOp { op, mode } => {
                format!("SetAppOp:{}={}", op.as_cli_name(), mode.as_cli_name())
            }
            Self::SetStandbyBucket { bucket } => {
                format!("SetStandbyBucket:{}", bucket.as_cli_name())
            }
            Self::ClearCache => "ClearCache".to_string(),
            Self::ClearData => "ClearData".to_string(),
            Self::AllowRestrictedSettings => "AllowRestrictedSettings".to_string(),
        }
    }

    pub const fn is_irreversible(&self) -> bool {
        matches!(self, Self::ClearData | Self::ClearCache)
    }

    pub const fn is_destructive(&self) -> bool {
        match self {
            Self::ClearData | Self::RevokeRuntimePermission { .. } => true,
            Self::SetAppOp { mode, .. } => mode.is_restrictive(),
            Self::SetStandbyBucket { bucket } => matches!(bucket, StandbyBucket::Restricted),
            Self::ClearCache
            | Self::GrantRuntimePermission { .. }
            | Self::AllowRestrictedSettings => false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlAcknowledgments {
    pub data_loss_acknowledged: bool,
    pub expert_acknowledged: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlPlanPreview {
    pub plan_id: String,
    pub package_id: String,
    pub user_id: u32,
    pub device_model: String,
    pub action_label: String,
    pub previous_state: Option<String>,
    pub irreversible: bool,
    pub requires_data_loss_ack: bool,
    pub requires_expert_ack: bool,
    pub warning_en: Option<String>,
    pub warning_vi: Option<String>,
    pub adb_commands: Vec<String>,
}

/// Sealed control execution plan — constructible ONLY by [`validate_control_plan`].
#[derive(Debug, Clone)]
pub struct ValidatedControlPlan {
    pub(crate) plan_id: String,
    pub(crate) target: OperationTarget,
    pub(crate) device_model: String,
    pub(crate) device_sdk: u32,
    pub(crate) rom_family: RomFamily,
    pub(crate) package_id: PackageId,
    pub(crate) origin: PackageOrigin,
    pub(crate) action: ControlAction,
    pub(crate) previous_state: Option<String>,
    pub(crate) created_at: Timestamp,
    pub(crate) max_age_secs: i64,
    pub(crate) requires_data_loss_ack: bool,
    pub(crate) requires_expert_ack: bool,
    pub(crate) warning_en: Option<String>,
    pub(crate) warning_vi: Option<String>,
}

impl ValidatedControlPlan {
    pub fn plan_id(&self) -> &str {
        &self.plan_id
    }
    pub fn target(&self) -> &OperationTarget {
        &self.target
    }
    pub fn device_model(&self) -> &str {
        &self.device_model
    }
    pub fn device_sdk(&self) -> u32 {
        self.device_sdk
    }
    pub fn rom_family(&self) -> RomFamily {
        self.rom_family
    }
    pub fn package_id(&self) -> &PackageId {
        &self.package_id
    }
    pub fn origin(&self) -> PackageOrigin {
        self.origin
    }
    pub fn action(&self) -> &ControlAction {
        &self.action
    }
    pub fn previous_state(&self) -> Option<&str> {
        self.previous_state.as_deref()
    }
    pub fn requires_data_loss_ack(&self) -> bool {
        self.requires_data_loss_ack
    }
    pub fn requires_expert_ack(&self) -> bool {
        self.requires_expert_ack
    }
    pub fn warning_en(&self) -> Option<&str> {
        self.warning_en.as_deref()
    }
    pub fn warning_vi(&self) -> Option<&str> {
        self.warning_vi.as_deref()
    }

    pub fn check_freshness(&self, now: Timestamp) -> SafetyResult<()> {
        let age_ms = now
            .as_millisecond()
            .saturating_sub(self.created_at.as_millisecond());
        let max_age_ms = self.max_age_secs.saturating_mul(1000);
        if age_ms > max_age_ms || age_ms < -60_000 {
            return Err(SafetyError::StalePlan {
                age_secs: age_ms / 1000,
                max_age_secs: self.max_age_secs,
            });
        }
        Ok(())
    }

    pub fn check_acknowledgments(&self, ack: &ControlAcknowledgments) -> SafetyResult<()> {
        if self.requires_data_loss_ack && !ack.data_loss_acknowledged {
            return Err(SafetyError::MissingAcknowledgment {
                requirement:
                    "Permanent app data deletion confirmation (Snapshot does NOT back up app data)"
                        .into(),
            });
        }
        if self.requires_expert_ack && !ack.expert_acknowledged {
            return Err(SafetyError::MissingAcknowledgment {
                requirement: "Expert confirmation for system app control change".into(),
            });
        }
        Ok(())
    }
}

/// Validates a permission identifier strictly (prevents shell injection & malformed tokens).
pub fn validate_permission_name(raw: &str) -> SafetyResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 200 || !trimmed.contains('.') {
        return Err(SafetyError::InvalidTarget(format!(
            "Invalid Android permission name: '{trimmed}'"
        )));
    }
    let valid_chars = trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    if !valid_chars || trimmed.starts_with('.') || trimmed.ends_with('.') || trimmed.contains("..")
    {
        return Err(SafetyError::InvalidTarget(format!(
            "Unsafe characters in permission name: '{trimmed}'"
        )));
    }
    Ok(trimmed.to_string())
}

/// Validates and seals a [`ValidatedControlPlan`] through all immutable & dynamic safety guards.
#[allow(clippy::too_many_arguments)]
pub fn validate_control_plan(
    target: &OperationTarget,
    mode: SafetyMode,
    device: &DeviceFingerprint,
    live_pkg: &ScannedPackage,
    details: Option<&PackageDetails>,
    dynamic: &DynamicProtectionSnapshot,
    action: ControlAction,
    now: Timestamp,
) -> SafetyResult<ValidatedControlPlan> {
    if target.physical_serial != device.physical_serial {
        return Err(SafetyError::InvalidTarget(format!(
            "target physical_serial '{}' does not match device '{}'",
            target.physical_serial, device.physical_serial
        )));
    }
    if target.user_id != dynamic.user_id {
        return Err(SafetyError::InvalidTarget(format!(
            "target user_id {} does not match dynamic probe user_id {}",
            target.user_id, dynamic.user_id
        )));
    }

    let pkg_id = &live_pkg.package_id;
    let is_system = matches!(
        live_pkg.origin,
        PackageOrigin::System | PackageOrigin::UpdatedSystem
    );

    let tv_env = device.is_tv_environment();

    // Fail-closed on destructive actions if mandatory protection probes failed.
    if action.is_destructive()
        && (!dynamic.health.all_mandatory_verified()
            || (tv_env && !dynamic.health.tv_probes_requested))
    {
        return Err(SafetyError::InvalidTarget(format!(
            "Fail-closed: mandatory device protections unverified ({})",
            dynamic.health.unverified_domains().join(", ")
        )));
    }

    // Hard blocklist & MDM protection always win for destructive/restrictive control changes.
    if action.is_destructive() {
        if let Some(reason) = hard_block_reason_for_device(pkg_id, device) {
            return Err(SafetyError::InvalidTarget(format!(
                "Protected critical app '{pkg_id}': {reason}"
            )));
        }
        if dynamic.is_mdm_owner(pkg_id) {
            return Err(SafetyError::InvalidTarget(format!(
                "Package '{pkg_id}' is an active Device/Profile Owner (MDM)."
            )));
        }
        if dynamic.active_launcher.as_ref() == Some(pkg_id)
            || dynamic.active_ime.as_ref() == Some(pkg_id)
            || dynamic.active_webview.as_ref() == Some(pkg_id)
            || dynamic.active_settings.as_ref() == Some(pkg_id)
            || dynamic.default_dialers.contains(pkg_id)
            || dynamic.default_sms_apps.contains(pkg_id)
            || (tv_env
                && (dynamic.bluetooth_remote_services.contains(pkg_id)
                    || dynamic.tv_input_services.contains(pkg_id)
                    || dynamic.setup_wizard_packages.contains(pkg_id)))
        {
            return Err(SafetyError::InvalidTarget(format!(
                "Package '{pkg_id}' is an active protected component (Launcher/IME/WebView/Dialer/SMS/Settings/TV Core)."
            )));
        }
    }

    let mut previous_state: Option<String> = None;
    let mut requires_data_loss_ack = false;
    let mut requires_expert_ack = false;
    let mut warning_en: Option<String> = None;
    let mut warning_vi: Option<String> = None;

    match &action {
        ControlAction::ClearCache => {
            // STRICT INVARIANT: NEVER fall back to plain `pm clear`!
            if device.sdk_int > 0 && device.sdk_int < 33 {
                return Err(SafetyError::InvalidTarget(format!(
                    "Clear Cache requires Android 13+ (SDK 33+, `pm clear --cache-only`). Device is SDK {}. Refusing to fall back to Clear Data.",
                    device.sdk_int
                )));
            }
            if is_system && hard_block_reason_for_device(pkg_id, device).is_some() {
                return Err(SafetyError::InvalidTarget(format!(
                    "Refusing to clear cache for hard-blocked system package '{pkg_id}'."
                )));
            }
            if let Some(d) = details
                && let Some(c) = d.storage_bytes.and_then(|s| s.cache_bytes)
            {
                previous_state = Some(format!("cache_bytes={c}"));
            }
            warning_en = Some(
                "Removes temporary cache files only. User login and app data remain intact.".into(),
            );
            warning_vi = Some(
                "Chỉ xóa tệp nhớ tạm. Tài khoản và dữ liệu bên trong ứng dụng được giữ nguyên."
                    .into(),
            );
        }
        ControlAction::ClearData => {
            if is_system && mode == SafetyMode::Safe {
                requires_expert_ack = true;
            }
            requires_data_loss_ack = true;
            if let Some(d) = details
                && let Some(db) = d.storage_bytes.and_then(|s| s.data_bytes)
            {
                previous_state = Some(format!("data_bytes={db}"));
            }
            warning_en = Some(
                "PERMANENTLY deletes all app data, logins, and local files. AppDock Snapshot CANNOT undo Clear Data."
                    .into(),
            );
            warning_vi = Some(
                "XÓA VĨNH VIỄN toàn bộ dữ liệu, đăng nhập và tệp của ứng dụng. Lưu trạng thái (Snapshot) KHÔNG thể khôi phục dữ liệu đã xóa."
                    .into(),
            );
        }
        ControlAction::GrantRuntimePermission { permission }
        | ControlAction::RevokeRuntimePermission { permission } => {
            let clean_perm = validate_permission_name(permission)?;
            if let Some(det) = details {
                if let Some(rt) = det
                    .runtime_permissions
                    .iter()
                    .find(|r| r.name == clean_perm)
                {
                    if rt.is_fixed {
                        return Err(SafetyError::InvalidTarget(format!(
                            "Permission '{clean_perm}' is SYSTEM_FIXED or POLICY_FIXED and cannot be toggled via ADB."
                        )));
                    }
                    previous_state = Some(if rt.granted { "granted" } else { "denied" }.into());
                } else if det.install_permissions.iter().any(|p| p == &clean_perm) {
                    return Err(SafetyError::InvalidTarget(format!(
                        "Permission '{clean_perm}' is an install-time permission (not toggleable via pm grant/revoke)."
                    )));
                }
            }
            if is_system {
                requires_expert_ack = true;
            }
        }
        ControlAction::SetAppOp { op, mode: new_mode } => {
            if let Some(det) = details
                && let Some(existing) = det.app_ops.iter().find(|o| o.op == op.as_cli_name())
            {
                previous_state = Some(existing.effective_mode.clone());
            }
            if is_system && new_mode.is_restrictive() {
                requires_expert_ack = true;
            }
            if *op == ManagedAppOp::SystemAlertWindow && new_mode.is_restrictive() {
                warning_en = Some(
                    "Prevents this app from drawing floating windows or pop-up overlays over other apps."
                        .into(),
                );
                warning_vi = Some(
                    "Ngăn ứng dụng này hiển thị cửa sổ nổi hoặc quảng cáo đè lên ứng dụng khác."
                        .into(),
                );
            }
        }
        ControlAction::SetStandbyBucket { bucket } => {
            if matches!(bucket, StandbyBucket::Exempted | StandbyBucket::Never) {
                return Err(SafetyError::InvalidTarget(format!(
                    "Standby bucket '{}' is read-only and cannot be set via ADB.",
                    bucket.as_cli_name()
                )));
            }
            if let Some(det) = details
                && let Some(cur) = det.standby_bucket
            {
                previous_state = Some(cur.as_cli_name().into());
            }
            if is_system && *bucket == StandbyBucket::Restricted {
                requires_expert_ack = true;
            }
        }
        ControlAction::AllowRestrictedSettings => {
            if device.sdk_int > 0 && device.sdk_int < 33 {
                return Err(SafetyError::InvalidTarget(format!(
                    "Restricted Settings unlock applies only to Android 13+ (SDK 33+). Device is SDK {}.",
                    device.sdk_int
                )));
            }
            if let Some(reason) = hard_block_reason_for_device(pkg_id, device) {
                return Err(SafetyError::InvalidTarget(format!(
                    "Protected critical app '{pkg_id}': {reason}"
                )));
            }
            if let Some(det) = details
                && let Some(existing) = det
                    .app_ops
                    .iter()
                    .find(|o| o.op == "ACCESS_RESTRICTED_SETTINGS")
            {
                previous_state = Some(existing.effective_mode.clone());
            }
            // Mandatory security warning & explicit user acknowledgment.
            requires_expert_ack = true;
            warning_en = Some(
                "Security Notice: Android restricts Accessibility, Notification Access, and Device Admin for sideloaded apps to block malware abuse. Confirming this only unlocks the toggle in Android Settings for this app — it does NOT grant those permissions automatically or disable system protections."
                    .into(),
            );
            warning_vi = Some(
                "Cảnh báo bảo mật: Android khóa quyền Trợ năng, Đọc thông báo và Quản trị thiết bị đối với ứng dụng cài ngoài để chống lạm dụng. Xác nhận thao tác này chỉ mở khóa nút gạt trong Cài đặt Android cho đúng ứng dụng này — KHÔNG tự cấp quyền và KHÔNG tắt bảo vệ hệ thống."
                    .into(),
            );
        }
    }

    Ok(ValidatedControlPlan {
        plan_id: Uuid::new_v4().to_string(),
        target: target.clone(),
        device_model: device.display_name.clone(),
        device_sdk: device.sdk_int,
        rom_family: device.rom_family,
        package_id: pkg_id.clone(),
        origin: live_pkg.origin,
        action,
        previous_state,
        created_at: now,
        max_age_secs: DEFAULT_MAX_PLAN_AGE_SECS,
        requires_data_loss_ack,
        requires_expert_ack,
        warning_en,
        warning_vi,
    })
}

/// Evaluates Tamed Mode capabilities strictly from observed device SDK, ROM family, and details.
pub fn inspect_tame_capabilities(
    device: &DeviceFingerprint,
    details: Option<&PackageDetails>,
) -> TameCapabilities {
    let sdk = device.sdk_int;
    let supports_standby_bucket = sdk == 0 || sdk >= 28;
    let supports_restricted_bucket = sdk == 0 || sdk >= 30;
    let supports_run_any_in_background = sdk == 0 || sdk >= 28;
    let supports_run_in_background = sdk == 0 || sdk >= 24;
    let supports_start_foreground = sdk == 0 || sdk >= 28;
    let supports_post_notification_op = sdk == 0 || sdk >= 23;
    let standby_exempted_on_device =
        details.and_then(|d| d.standby_bucket) == Some(StandbyBucket::Exempted);

    let mut notes = Vec::new();
    if sdk > 0 && sdk < 28 {
        notes.push(format!(
            "SDK {sdk} does not support App Standby Buckets or RUN_ANY_IN_BACKGROUND; falling back to legacy AppOps."
        ));
    } else if sdk > 0 && sdk < 30 {
        notes.push(format!(
            "SDK {sdk} uses 'rare' standby bucket instead of Android 11+ 'restricted' bucket."
        ));
    }
    if standby_exempted_on_device {
        notes.push(
            "Device marks this app as Standby Exempted; standby bucket changes will be skipped."
                .into(),
        );
    }
    match device.rom_family {
        RomFamily::ColorOs | RomFamily::RealmeUi | RomFamily::OxygenOs => {
            notes.push(
                "ColorOS/OxygenOS enforces vendor battery optimization alongside AppOps.".into(),
            );
        }
        RomFamily::HyperOs | RomFamily::Miui => {
            notes.push(
                "MIUI/HyperOS may require USB Debugging (Security settings) for AppOps changes."
                    .into(),
            );
        }
        RomFamily::OneUi => {
            notes.push(
                "One UI may protect Knox/carrier stubs from standby or uninstall changes.".into(),
            );
        }
        _ => {}
    }

    TameCapabilities {
        sdk_int: sdk,
        rom_family: device.rom_family,
        supports_standby_bucket,
        supports_restricted_bucket,
        supports_run_any_in_background,
        supports_run_in_background,
        supports_start_foreground,
        supports_post_notification_op,
        standby_exempted_on_device,
        notes,
    }
}

/// Checks whether a package must NEVER be tamed at ANY level (`Gentle`, `Balanced`, or `Aggressive`).
pub fn tame_protection_reason(
    pkg_id: &PackageId,
    device: &DeviceFingerprint,
    dynamic: &DynamicProtectionSnapshot,
    details: Option<&PackageDetails>,
) -> Option<String> {
    let tv_env = device.is_tv_environment();
    if !dynamic.health.all_mandatory_verified() || (tv_env && !dynamic.health.tv_probes_requested) {
        return Some(format!(
            "Fail-closed: mandatory protections unverified ({})",
            dynamic.health.unverified_domains().join(", ")
        ));
    }
    if let Some(reason) = hard_block_reason_for_device(pkg_id, device) {
        return Some(format!("Hard-blocked essential package: {reason}"));
    }
    if dynamic.is_mdm_owner(pkg_id) {
        return Some("Active Device/Profile Owner (MDM) cannot be tamed.".into());
    }
    if dynamic.active_launcher.as_ref() == Some(pkg_id)
        || (dynamic.all_launchers.len() <= 1 && dynamic.all_launchers.contains(pkg_id))
    {
        return Some("Active or last remaining Home Launcher cannot be tamed.".into());
    }
    if dynamic.active_ime.as_ref() == Some(pkg_id)
        || (dynamic.enabled_imes.len() <= 1 && dynamic.enabled_imes.contains(pkg_id))
    {
        return Some("Active or last remaining keyboard (IME) cannot be tamed.".into());
    }
    if dynamic.active_webview.as_ref() == Some(pkg_id)
        || (dynamic.valid_webviews.len() <= 1 && dynamic.valid_webviews.contains(pkg_id))
    {
        return Some("Active or last remaining WebView provider cannot be tamed.".into());
    }
    if dynamic.active_settings.as_ref() == Some(pkg_id) {
        return Some("Active System Settings app cannot be tamed.".into());
    }
    if dynamic.default_dialers.contains(pkg_id) {
        return Some("Default Phone/Dialer app cannot be tamed.".into());
    }
    if dynamic.default_sms_apps.contains(pkg_id) {
        return Some("Default SMS/Messaging app cannot be tamed.".into());
    }
    if tv_env
        && (dynamic.tv_input_services.contains(pkg_id)
            || dynamic.bluetooth_remote_services.contains(pkg_id)
            || dynamic.setup_wizard_packages.contains(pkg_id))
    {
        return Some(
            "Essential TV Input, Bluetooth remote, or Setup service cannot be tamed.".into(),
        );
    }
    if details.is_some_and(|d| d.has_vpn_service || d.has_accessibility_service)
        || dynamic.accessibility_packages.contains(pkg_id)
    {
        return Some(
            "Active Accessibility or VPN service cannot be tamed automatically to prevent breaking assistive or network controls."
                .into(),
        );
    }
    None
}

/// Expands a [`TameLevel`] into capability-checked, safety-guarded [`ControlAction`] steps.
pub fn build_tame_action_sequence(
    level: TameLevel,
    device: &DeviceFingerprint,
    live_pkg: &ScannedPackage,
    details: Option<&PackageDetails>,
    dynamic: &DynamicProtectionSnapshot,
) -> SafetyResult<TamePlanProposal> {
    if let Some(reason) = tame_protection_reason(&live_pkg.package_id, device, dynamic, details) {
        return Err(SafetyError::InvalidTarget(reason));
    }

    let caps = inspect_tame_capabilities(device, details);
    let mut actions = Vec::new();
    let mut warnings_en = Vec::new();
    let mut warnings_vi = Vec::new();

    // Gentle base: background execution limit + Rare standby bucket.
    if caps.supports_run_any_in_background {
        actions.push(ControlAction::SetAppOp {
            op: ManagedAppOp::RunAnyInBackground,
            mode: AppOpMode::Ignore,
        });
    } else if caps.supports_run_in_background {
        actions.push(ControlAction::SetAppOp {
            op: ManagedAppOp::RunInBackground,
            mode: AppOpMode::Ignore,
        });
    }

    match level {
        TameLevel::Gentle => {
            if caps.supports_standby_bucket && !caps.standby_exempted_on_device {
                actions.push(ControlAction::SetStandbyBucket {
                    bucket: StandbyBucket::Rare,
                });
            }
        }
        TameLevel::Balanced | TameLevel::Aggressive => {
            if caps.supports_run_in_background
                && !actions.iter().any(|a| {
                    matches!(
                        a,
                        ControlAction::SetAppOp {
                            op: ManagedAppOp::RunInBackground,
                            ..
                        }
                    )
                })
            {
                actions.push(ControlAction::SetAppOp {
                    op: ManagedAppOp::RunInBackground,
                    mode: AppOpMode::Ignore,
                });
            }
            if caps.supports_standby_bucket && !caps.standby_exempted_on_device {
                let bucket = if caps.supports_restricted_bucket {
                    StandbyBucket::Restricted
                } else {
                    StandbyBucket::Rare
                };
                actions.push(ControlAction::SetStandbyBucket { bucket });
            }
            actions.push(ControlAction::SetAppOp {
                op: ManagedAppOp::SystemAlertWindow,
                mode: AppOpMode::Ignore,
            });
        }
    }

    let mut requires_aggressive_ack = false;
    if level == TameLevel::Aggressive {
        requires_aggressive_ack = true;
        if caps.supports_post_notification_op {
            actions.push(ControlAction::SetAppOp {
                op: ManagedAppOp::PostNotification,
                mode: AppOpMode::Ignore,
            });
        }
        if caps.supports_start_foreground {
            actions.push(ControlAction::SetAppOp {
                op: ManagedAppOp::StartForeground,
                mode: AppOpMode::Ignore,
            });
        }
        actions.push(ControlAction::SetAppOp {
            op: ManagedAppOp::WriteSettings,
            mode: AppOpMode::Ignore,
        });
        actions.push(ControlAction::SetAppOp {
            op: ManagedAppOp::GetUsageStats,
            mode: AppOpMode::Ignore,
        });
        warnings_en.push(
            "Max Activity Limit suppresses notifications, foreground services, system settings writes, and usage tracking. Real-time alerts, alarms, or background sync for this app may stop until restored to normal."
                .into(),
        );
        warnings_vi.push(
            "Giới hạn mức Tối đa sẽ chặn thông báo, dịch vụ chạy nổi (foreground), ghi cài đặt và truy cập thống kê sử dụng. Thông báo tức thời hoặc đồng bộ nền của ứng dụng có thể ngừng cho đến khi bạn bấm Khôi phục bình thường."
                .into(),
        );
    }

    if caps.standby_exempted_on_device {
        warnings_en.push(
            "Android marks this app as Standby Exempted; background AppOps will still be applied while Standby Bucket stays unchanged."
                .into(),
        );
        warnings_vi.push(
            "Android đang gắn nhãn miễn trừ Standby (Exempted) cho ứng dụng này; AppDock vẫn áp dụng chặn AppOps nhưng sẽ bỏ qua bước đổi Standby Bucket."
                .into(),
        );
    }

    if matches!(
        live_pkg.origin,
        PackageOrigin::System | PackageOrigin::UpdatedSystem
    ) {
        warnings_en.push(
            "System app: if OEM software relies on this component, use Untame to restore its exact pre-tame baseline."
                .into(),
        );
        warnings_vi.push(
            "Ứng dụng hệ thống: nếu tính năng hãng bị ảnh hưởng, bạn có thể bấm Untame để khôi phục đúng trạng thái ban đầu."
                .into(),
        );
    }

    if actions.is_empty() {
        return Err(SafetyError::InvalidTarget(
            "No compatible Tamed Mode actions are supported for this device SDK/package state."
                .into(),
        ));
    }

    Ok(TamePlanProposal {
        level,
        actions,
        capabilities: caps,
        requires_aggressive_ack,
        warnings_en,
        warnings_vi,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use appdock_android::{PackageInstallState, RuntimePermissionState};
    use std::collections::BTreeSet;

    fn test_device(sdk: u32) -> DeviceFingerprint {
        DeviceFingerprint {
            physical_serial: "SER123".into(),
            transport_serial: "SER123".into(),
            connection: appdock_adb::AdbConnectionKind::Usb,
            manufacturer: "OPPO".into(),
            brand: "OPPO".into(),
            model: "CPH2251".into(),
            market_name: Some("OPPO Reno6 5G".into()),
            android_release: "13".into(),
            sdk_int: sdk,
            build_display_id: "CPH2251".into(),
            build_fingerprint: "fp".into(),
            locale: "vi-VN".into(),
            rom_family: RomFamily::ColorOs,
            form_factor: appdock_android::DeviceFormFactor::Phone,
            capabilities: appdock_android::DeviceCapabilities::default(),
            battery_percent: Some(90),
            display_name: "OPPO Reno6 5G".into(),
        }
    }

    fn healthy_dyn(user_id: u32) -> DynamicProtectionSnapshot {
        let mut s = DynamicProtectionSnapshot {
            user_id,
            active_launcher: Some(PackageId::parse("com.android.launcher").unwrap()),
            active_ime: Some(PackageId::parse("com.google.ime").unwrap()),
            active_webview: Some(PackageId::parse("com.google.android.webview").unwrap()),
            all_launchers: BTreeSet::new(),
            enabled_imes: BTreeSet::new(),
            valid_webviews: BTreeSet::new(),
            ..DynamicProtectionSnapshot::default()
        };
        s.health.launcher_verified = true;
        s.health.ime_verified = true;
        s.health.webview_verified = true;
        s.health.device_policy_verified = true;
        s
    }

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
    fn clear_cache_refuses_sdk_below_33_without_falling_back() {
        let dev = test_device(30);
        let pkg = user_pkg("com.example.demo");
        let target = OperationTarget {
            physical_serial: "SER123".into(),
            transport_serial: "SER123".into(),
            session_generation: 1,
            user_id: 0,
        };
        let err = validate_control_plan(
            &target,
            SafetyMode::Safe,
            &dev,
            &pkg,
            None,
            &healthy_dyn(0),
            ControlAction::ClearCache,
            Timestamp::now(),
        )
        .unwrap_err();
        assert!(err.to_string().contains("Refusing to fall back"));
    }

    #[test]
    fn clear_data_always_requires_data_loss_ack() {
        let dev = test_device(33);
        let pkg = user_pkg("com.example.demo");
        let target = OperationTarget {
            physical_serial: "SER123".into(),
            transport_serial: "SER123".into(),
            session_generation: 1,
            user_id: 0,
        };
        let plan = validate_control_plan(
            &target,
            SafetyMode::Safe,
            &dev,
            &pkg,
            None,
            &healthy_dyn(0),
            ControlAction::ClearData,
            Timestamp::now(),
        )
        .unwrap();
        assert!(plan.requires_data_loss_ack());
        assert!(
            plan.check_acknowledgments(&ControlAcknowledgments::default())
                .is_err()
        );
        assert!(
            plan.check_acknowledgments(&ControlAcknowledgments {
                data_loss_acknowledged: true,
                expert_acknowledged: false,
            })
            .is_ok()
        );
    }

    #[test]
    fn blocks_injection_and_fixed_permissions_and_protected_packages() {
        assert!(validate_permission_name("android.permission.CAMERA; rm -rf /").is_err());
        assert!(validate_permission_name("android.permission.CAMERA").is_ok());

        let dev = test_device(33);
        let target = OperationTarget {
            physical_serial: "SER123".into(),
            transport_serial: "SER123".into(),
            session_generation: 1,
            user_id: 0,
        };
        let core_pkg = ScannedPackage {
            package_id: PackageId::parse("android").unwrap(),
            origin: PackageOrigin::System,
            state: PackageInstallState::Enabled,
            base_apk_path: "/system/framework/framework-res.apk".into(),
            apk_size_bytes: None,
            has_launcher: false,
            has_leanback_launcher: false,
        };
        assert!(
            validate_control_plan(
                &target,
                SafetyMode::Expert,
                &dev,
                &core_pkg,
                None,
                &healthy_dyn(0),
                ControlAction::ClearData,
                Timestamp::now()
            )
            .is_err()
        );

        let pkg = user_pkg("com.example.demo");
        let mut det = appdock_android::parse_dumpsys_package(&pkg.package_id, 0, "", vec![]);
        det.runtime_permissions.push(RuntimePermissionState {
            name: "android.permission.CAMERA".into(),
            granted: true,
            flags: vec!["SYSTEM_FIXED".into()],
            is_fixed: true,
        });
        assert!(
            validate_control_plan(
                &target,
                SafetyMode::Expert,
                &dev,
                &pkg,
                Some(&det),
                &healthy_dyn(0),
                ControlAction::RevokeRuntimePermission {
                    permission: "android.permission.CAMERA".into()
                },
                Timestamp::now()
            )
            .is_err()
        );
    }

    #[test]
    fn tamed_mode_checks_sdk_capabilities_and_protects_essential_apps() {
        let dev29 = test_device(29);
        let pkg = user_pkg("com.example.demo");
        let dyn_snap = healthy_dyn(0);

        let proposal =
            build_tame_action_sequence(TameLevel::Balanced, &dev29, &pkg, None, &dyn_snap).unwrap();
        assert!(!proposal.requires_aggressive_ack);
        // SDK 29 falls back to StandbyBucket::Rare instead of Restricted.
        assert!(proposal.actions.contains(&ControlAction::SetStandbyBucket {
            bucket: StandbyBucket::Rare
        }));

        let dev34 = test_device(34);
        let agg = build_tame_action_sequence(TameLevel::Aggressive, &dev34, &pkg, None, &dyn_snap)
            .unwrap();
        assert!(agg.requires_aggressive_ack);
        assert!(agg.actions.contains(&ControlAction::SetStandbyBucket {
            bucket: StandbyBucket::Restricted
        }));
        assert!(agg.actions.contains(&ControlAction::SetAppOp {
            op: ManagedAppOp::PostNotification,
            mode: AppOpMode::Ignore,
        }));

        // Dialer / SMS / TV services must be protected even at Gentle level.
        let mut dyn_with_dialer = healthy_dyn(0);
        dyn_with_dialer
            .default_dialers
            .insert(PackageId::parse("com.example.demo").unwrap());
        assert!(
            build_tame_action_sequence(TameLevel::Gentle, &dev34, &pkg, None, &dyn_with_dialer)
                .is_err()
        );
    }

    #[test]
    fn restricted_settings_is_standalone_sdk33_plus_and_requires_ack() {
        let dev32 = test_device(32);
        let dev33 = test_device(33);
        let pkg = user_pkg("com.example.sideloaded");
        let target = OperationTarget {
            physical_serial: "SER123".into(),
            transport_serial: "SER123".into(),
            session_generation: 1,
            user_id: 0,
        };
        assert!(
            validate_control_plan(
                &target,
                SafetyMode::Expert,
                &dev32,
                &pkg,
                None,
                &healthy_dyn(0),
                ControlAction::AllowRestrictedSettings,
                Timestamp::now(),
            )
            .is_err()
        );
        let plan = validate_control_plan(
            &target,
            SafetyMode::Safe,
            &dev33,
            &pkg,
            None,
            &healthy_dyn(0),
            ControlAction::AllowRestrictedSettings,
            Timestamp::now(),
        )
        .unwrap();
        assert!(plan.requires_expert_ack());
        assert!(plan.warning_en().is_some());
        assert!(plan.warning_vi().is_some());
    }
}
