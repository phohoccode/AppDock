//! Clean, strongly-typed IPC Data Transfer Objects (DTOs) exchanged between
//! the Rust Core and React frontend.
//!
//! Security & UX invariants:
//! - Never exposes `ValidatedExecutionPlan` or internal execution handles to JS.
//! - Never leaks raw Rust `Debug` strings, nanosecond ISO timestamps, or raw UUIDs into UI labels.
//! - Every user-controlled package ID is validated through `PackageId::parse` in Rust.

use appdock_adb::{AdbConnectionKind, AdbServerInfo, WirelessAdbService, WirelessServiceKind};
use appdock_android::{
    AndroidUser, AppOpEntry, DeviceFingerprint, DeviceRiskSignals, LogicalDevice, PackageDetails,
    PackageInstallState, PackageOrigin, PackageStateCounts, PackageStorageBytes,
    RuntimePermissionState, ScannedPackage, StandbyBucket, StorageOverview,
};
use appdock_classify::{
    ClassificationConfidence, ClassificationResult, ClassificationSource, ClassificationTier,
    CoverageSummary, InstalledCatalogInfo,
};
use appdock_core::{
    ApkExportFormat, ApkExportReport, ApkInstallOutcome, ApkInstallReport, AppRiskReport,
    BatchExecutionReport, BatchProgressUpdate, BatchStepPhase, CuratedProfileSummary, DryRunReport,
    ProfileEvaluation, ReconciliationReport, SnapshotDiff, StepExecutionOutcome, UndoPlanProposal,
    UpdateCheckResult, WrittenRecoveryScripts,
};
use appdock_safety::{
    DynamicProtectionSnapshot, PackageAction, Reversibility, SafetyMode, SafetyWarning,
    UserAcknowledgments,
};
use appdock_store::{
    JournalItemRecord, JournalItemStatus, JournalOperationRecord, JournalOperationStatus,
    PackageStateSnapshot,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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
pub struct DeviceDto {
    pub physical_serial: String,
    pub transport_serial: String,
    pub display_name: String,
    pub manufacturer: String,
    pub model: String,
    pub android_release: String,
    pub sdk_int: u32,
    pub connection: &'static str,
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
pub struct CountsDto {
    pub total: usize,
    pub user: usize,
    pub system: usize,
    pub updated_system: usize,
    pub enabled: usize,
    pub disabled: usize,
    pub uninstalled_for_user: usize,
}

impl From<&PackageStateCounts> for CountsDto {
    fn from(c: &PackageStateCounts) -> Self {
        Self {
            total: c.total,
            user: c.user,
            system: c.system,
            updated_system: c.updated_system,
            enabled: c.enabled,
            disabled: c.disabled,
            uninstalled_for_user: c.uninstalled_for_user,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictDto {
    pub resolution_en: String,
    pub resolution_vi: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageRowDto {
    pub package_id: String,
    pub friendly_name: String,
    pub origin: &'static str,
    pub state: &'static str,
    pub has_launcher: bool,
    pub base_apk_path: String,
    pub tier: &'static str,
    pub confidence: &'static str,
    pub source_kind: &'static str,
    pub safety_locked: bool,
    pub lock_reason: Option<String>,
    pub summary_en: String,
    pub summary_vi: String,
    pub summary_urls: Vec<String>,
    pub impact_en: String,
    pub impact_vi: String,
    pub needed_by: Vec<String>,
    pub source_label_en: String,
    pub source_label_vi: String,
    pub conflicts: Vec<ConflictDto>,
}

impl PackageRowDto {
    pub fn from_scanned(pkg: &ScannedPackage, cls: &ClassificationResult) -> Self {
        Self::from_scanned_with_label(pkg, cls, None)
    }

    pub fn from_scanned_with_label(
        pkg: &ScannedPackage,
        cls: &ClassificationResult,
        cached_label: Option<&str>,
    ) -> Self {
        let (clean_en, urls_en) = split_summary_urls(&cls.summary_en);
        let (clean_vi, _) = split_summary_urls(&cls.summary_vi);
        let friendly_name = cached_label
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map_or_else(
                || humanize_package_id(pkg.package_id.as_str()),
                ToString::to_string,
            );
        Self {
            package_id: pkg.package_id.as_str().to_string(),
            friendly_name,
            origin: origin_str(pkg.origin),
            state: state_str(pkg.state),
            has_launcher: pkg.has_launcher,
            base_apk_path: pkg.base_apk_path.clone(),
            tier: tier_str(cls.tier),
            confidence: confidence_str(cls.confidence),
            source_kind: source_kind_str(&cls.source),
            safety_locked: cls.safety_locked,
            lock_reason: cls.lock_reason.clone(),
            summary_en: clean_en,
            summary_vi: clean_vi,
            summary_urls: urls_en,
            impact_en: cls.impact_en.trim().to_string(),
            impact_vi: cls.impact_vi.trim().to_string(),
            needed_by: cls.needed_by.clone(),
            source_label_en: cls.source.label_en(),
            source_label_vi: cls.source.label_vi(),
            conflicts: cls
                .conflicts
                .iter()
                .map(|c| ConflictDto {
                    resolution_en: c.resolution_en.clone(),
                    resolution_vi: c.resolution_vi.clone(),
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageDetailsDto {
    pub package_id: String,
    pub version_name: Option<String>,
    pub version_code: Option<i64>,
    pub min_sdk: Option<u32>,
    pub target_sdk: Option<u32>,
    pub first_install_time: Option<String>,
    pub total_apk_size_bytes: Option<u64>,
    pub installer_package: Option<String>,
    pub last_update_time: Option<String>,
    pub granted_permissions: Vec<String>,
    pub declared_permissions: Vec<String>,
    pub install_permissions: Vec<String>,
    pub runtime_permissions: Vec<RuntimePermissionState>,
    pub denied_permissions: Vec<String>,
    pub app_ops: Vec<AppOpEntry>,
    pub standby_bucket: Option<StandbyBucket>,
    pub storage_bytes: Option<PackageStorageBytes>,
    pub clear_cache_supported: bool,
    pub risk: Option<AppRiskReport>,
}

impl PackageDetailsDto {
    pub fn from_details(d: &PackageDetails, sdk_int: u32, risk: Option<AppRiskReport>) -> Self {
        Self {
            package_id: d.package_id.as_str().to_string(),
            version_name: d.version_name.clone(),
            version_code: d.version_code,
            min_sdk: d.min_sdk,
            target_sdk: d.target_sdk,
            first_install_time: d.first_install_time.clone(),
            total_apk_size_bytes: d.total_apk_size_bytes,
            installer_package: d.installer_package.clone(),
            last_update_time: d.last_update_time.clone(),
            granted_permissions: d.granted_permissions.clone(),
            declared_permissions: d.declared_permissions.clone(),
            install_permissions: d.install_permissions.clone(),
            runtime_permissions: d.runtime_permissions.clone(),
            denied_permissions: d.denied_permissions.clone(),
            app_ops: d.app_ops.clone(),
            standby_bucket: d.standby_bucket,
            storage_bytes: d.storage_bytes,
            clear_cache_supported: sdk_int == 0 || sdk_int >= 33,
            risk,
        }
    }
}

impl From<&PackageDetails> for PackageDetailsDto {
    fn from(d: &PackageDetails) -> Self {
        Self::from_details(d, 0, None)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchRestrictReportDto {
    pub succeeded: Vec<String>,
    pub blocked: Vec<BatchRestrictErrorDto>,
    pub failed: Vec<BatchRestrictErrorDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchRestrictErrorDto {
    pub package_id: String,
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchRestrictInput {
    pub package_ids: Vec<String>,
    pub mode: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlPlanRequestInput {
    pub package_id: String,
    pub mode: String,
    pub action: appdock_safety::ControlAction,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteControlPlanInput {
    pub plan_id: String,
    pub data_loss_acknowledged: bool,
    pub expert_acknowledged: bool,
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
pub struct CoverageDto {
    pub total_packages: usize,
    pub classified_packages: usize,
    pub unknown_packages: usize,
    pub classified_percent: f64,
    pub recommended: usize,
    pub optional: usize,
    pub advanced: usize,
    pub expert: usize,
    pub unsafe_tier: usize,
    pub conflict_count: usize,
}

impl From<&CoverageSummary> for CoverageDto {
    fn from(c: &CoverageSummary) -> Self {
        Self {
            total_packages: c.total_packages,
            classified_packages: c.classified_packages,
            unknown_packages: c.unknown_packages,
            classified_percent: c.classified_percent(),
            recommended: c.recommended,
            optional: c.optional,
            advanced: c.advanced,
            expert: c.expert,
            unsafe_tier: c.unsafe_tier,
            conflict_count: c.conflict_count,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogInfoDto {
    pub kind: &'static str,
    pub display_name: String,
    pub version: String,
    pub license: String,
    pub entry_count: usize,
    pub enabled: bool,
    pub has_rollback: bool,
    pub sha256_short: String,
    pub signature_en: String,
    pub signature_vi: String,
}

impl From<&InstalledCatalogInfo> for CatalogInfoDto {
    fn from(c: &InstalledCatalogInfo) -> Self {
        let kind = match c.kind {
            appdock_classify::CatalogKind::AppDockCleanRoom => "cleanRoom",
            appdock_classify::CatalogKind::ExternalCommunityUadNg => "externalUadNg",
        };
        Self {
            kind,
            display_name: c.display_name.clone(),
            version: c.version.clone(),
            license: c.license.clone(),
            entry_count: c.entry_count,
            enabled: c.enabled,
            has_rollback: c.has_rollback,
            sha256_short: c.sha256.chars().take(16).collect(),
            signature_en: c.signature_status.label_en(),
            signature_vi: c.signature_status.label_vi(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DryRunStepDto {
    pub package_id: String,
    pub friendly_name: String,
    pub effective_action: &'static str,
    pub reversibility: &'static str,
    pub adb_commands: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockedItemDto {
    pub package_id: String,
    pub friendly_name: String,
    pub explanation: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WarningDto {
    pub en: String,
    pub vi: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DryRunReportDto {
    pub plan_id: String,
    pub device_model: String,
    pub user_id: u32,
    pub executable_steps: Vec<DryRunStepDto>,
    pub blocked_items: Vec<BlockedItemDto>,
    pub warnings: Vec<WarningDto>,
    pub requires_expert_ack: bool,
    pub requires_system_uninstall_ack: bool,
    pub requires_user_data_loss_ack: bool,
}

impl From<&DryRunReport> for DryRunReportDto {
    fn from(r: &DryRunReport) -> Self {
        Self::from_with_labels(r, &HashMap::new())
    }
}

impl DryRunReportDto {
    pub fn from_with_labels(r: &DryRunReport, cached_labels: &HashMap<String, String>) -> Self {
        let resolve = |pid: &str| {
            cached_labels
                .get(pid)
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map_or_else(|| humanize_package_id(pid), ToString::to_string)
        };
        Self {
            plan_id: r.plan_id.clone(),
            device_model: r.device_model.clone(),
            user_id: r.target.user_id,
            executable_steps: r
                .executable_steps
                .iter()
                .map(|p| {
                    let pid = p.step.package_id.as_str();
                    DryRunStepDto {
                        package_id: pid.to_string(),
                        friendly_name: resolve(pid),
                        effective_action: action_str(p.step.effective_action),
                        reversibility: reversibility_str(p.step.reversibility),
                        adb_commands: p.adb_commands.clone(),
                    }
                })
                .collect(),
            blocked_items: r
                .blocked_items
                .iter()
                .map(|b| {
                    let pid = b.package_id.as_str();
                    BlockedItemDto {
                        package_id: pid.to_string(),
                        friendly_name: resolve(pid),
                        explanation: b.explanation.clone(),
                    }
                })
                .collect(),
            warnings: r.warnings.iter().map(format_warning_bilingual).collect(),
            requires_expert_ack: r.requires_expert_ack,
            requires_system_uninstall_ack: r.requires_system_uninstall_ack,
            requires_user_data_loss_ack: r.requires_user_data_loss_ack,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchProgressDto {
    pub kind: &'static str,
    pub preparing_snapshot: bool,
    pub step_index: usize,
    pub total_steps: usize,
    pub completed_steps: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub package_id: Option<String>,
    pub friendly_name: Option<String>,
    pub action: Option<&'static str>,
}

impl BatchProgressDto {
    pub fn preparing(total_steps: usize, capturing_snapshot: bool) -> Self {
        Self {
            kind: "preparing",
            preparing_snapshot: capturing_snapshot,
            step_index: 0,
            total_steps,
            completed_steps: 0,
            succeeded: 0,
            failed: 0,
            package_id: None,
            friendly_name: None,
            action: None,
        }
    }

    pub fn from_update(u: &BatchProgressUpdate) -> Self {
        Self::from_update_with_labels(u, &HashMap::new())
    }

    pub fn from_update_with_labels(
        u: &BatchProgressUpdate,
        cached_labels: &HashMap<String, String>,
    ) -> Self {
        let completed = if matches!(u.phase, BatchStepPhase::Finished(_)) {
            u.step_index
        } else {
            u.step_index.saturating_sub(1)
        };
        let pid = u.package_id.as_str();
        let friendly = cached_labels
            .get(pid)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map_or_else(|| humanize_package_id(pid), ToString::to_string);
        Self {
            kind: "step",
            preparing_snapshot: false,
            step_index: u.step_index,
            total_steps: u.total_steps,
            completed_steps: completed,
            succeeded: u.succeeded_so_far,
            failed: u.failed_so_far,
            package_id: Some(pid.to_string()),
            friendly_name: Some(friendly),
            action: Some(action_str(u.action)),
        }
    }
}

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
pub struct BatchStepCompletedDto {
    pub package_id: String,
    pub friendly_name: String,
    pub action: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchStepFailureDto {
    pub package_id: String,
    pub friendly_name: String,
    pub outcome: &'static str,
    pub reason_en: String,
    pub reason_vi: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchFinishedDto {
    pub op_id: String,
    pub status: &'static str,
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub unresolved_journal_count: usize,
    pub completed_items: Vec<BatchStepCompletedDto>,
    pub failures: Vec<BatchStepFailureDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageStoppedDto {
    pub view_gen: u64,
    pub package_id: String,
}

impl BatchFinishedDto {
    pub fn from_report(r: &BatchExecutionReport, unresolved_journal_count: usize) -> Self {
        Self::from_report_with_actions(
            r,
            unresolved_journal_count,
            &HashMap::new(),
            &HashMap::new(),
        )
    }

    pub fn from_report_with_labels(
        r: &BatchExecutionReport,
        unresolved_journal_count: usize,
        cached_labels: &HashMap<String, String>,
    ) -> Self {
        Self::from_report_with_actions(r, unresolved_journal_count, cached_labels, &HashMap::new())
    }

    pub fn from_report_with_actions(
        r: &BatchExecutionReport,
        unresolved_journal_count: usize,
        cached_labels: &HashMap<String, String>,
        actions_by_pkg: &HashMap<String, &'static str>,
    ) -> Self {
        let resolve = |pid: &str| {
            cached_labels
                .get(pid)
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map_or_else(|| humanize_package_id(pid), ToString::to_string)
        };
        let mut completed_items = Vec::new();
        let mut failures = Vec::new();
        for rec in &r.records {
            let pid = rec.package_id.as_str();
            if rec.outcome == StepExecutionOutcome::Committed {
                completed_items.push(BatchStepCompletedDto {
                    package_id: pid.to_string(),
                    friendly_name: resolve(pid),
                    action: actions_by_pkg.get(pid).copied().unwrap_or("disable"),
                });
                continue;
            }
            let outcome_str = match rec.outcome {
                StepExecutionOutcome::Failed => "failed",
                StepExecutionOutcome::Uncertain => "uncertain",
                StepExecutionOutcome::Interrupted => "interrupted",
                StepExecutionOutcome::Committed | StepExecutionOutcome::Skipped => continue,
            };
            let (reason_en, reason_vi) =
                explain_step_failure_bilingual(rec.detail.as_deref(), rec.outcome);
            failures.push(BatchStepFailureDto {
                package_id: pid.to_string(),
                friendly_name: resolve(pid),
                outcome: outcome_str,
                reason_en,
                reason_vi,
            });
        }
        let succeeded = completed_items.len();
        let failed = failures.len();
        let status = match r.status {
            JournalOperationStatus::Completed => "completed",
            JournalOperationStatus::Cancelled => "cancelled",
            JournalOperationStatus::PartialFailure => "partialFailure",
            JournalOperationStatus::Interrupted => "interrupted",
            JournalOperationStatus::Running | JournalOperationStatus::Planned => "running",
        };
        Self {
            op_id: r.op_id.clone(),
            status,
            total: r.records.len(),
            succeeded,
            failed,
            unresolved_journal_count,
            completed_items,
            failures,
        }
    }
}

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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotDto {
    pub snapshot_id: String,
    pub label_en: String,
    pub label_vi: String,
    pub created_at: String,
    pub user_id: u32,
    pub package_count: usize,
}

impl From<&PackageStateSnapshot> for SnapshotDto {
    fn from(s: &PackageStateSnapshot) -> Self {
        Self {
            snapshot_id: s.snapshot_id.clone(),
            label_en: friendly_snapshot_label(&s.label, false),
            label_vi: friendly_snapshot_label(&s.label, true),
            created_at: s.created_at.clone(),
            user_id: s.user_id,
            package_count: s.packages.len(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotChangeDto {
    pub package_id: String,
    pub friendly_name: String,
    pub live_state: String,
    pub snapshot_state: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnrestorableUserAppDto {
    pub package_id: String,
    pub friendly_name: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotDiffDto {
    pub snapshot_id: String,
    pub state_changes: Vec<SnapshotChangeDto>,
    pub unrestorable_user_apps: Vec<UnrestorableUserAppDto>,
    pub restore_items: Vec<ActionItemInput>,
}

impl From<&SnapshotDiff> for SnapshotDiffDto {
    fn from(d: &SnapshotDiff) -> Self {
        let reqs = appdock_core::SnapshotEngine::build_restore_requests(d);
        Self {
            snapshot_id: d.snapshot_id.clone(),
            state_changes: d
                .state_changes
                .iter()
                .map(|c| SnapshotChangeDto {
                    package_id: c.package_id.clone(),
                    friendly_name: humanize_package_id(&c.package_id),
                    live_state: c.live_state.clone(),
                    snapshot_state: c.snapshot_state.clone(),
                })
                .collect(),
            unrestorable_user_apps: d
                .unrestorable_user_apps
                .iter()
                .map(|u| UnrestorableUserAppDto {
                    package_id: u.package_id.clone(),
                    friendly_name: humanize_package_id(&u.package_id),
                    reason: u.reason.clone(),
                })
                .collect(),
            restore_items: reqs
                .into_iter()
                .map(|r| ActionItemInput {
                    package_id: r.package_id.as_str().to_string(),
                    action: action_str(r.action).to_string(),
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItemDto {
    pub package_id: String,
    pub friendly_name: String,
    pub action: String,
    pub before_state: String,
    pub failed: bool,
    pub error_en: Option<String>,
    pub error_vi: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryOperationDto {
    pub op_id: String,
    pub created_at: String,
    pub user_id: u32,
    pub completed: bool,
    pub has_reversible: bool,
    pub items: Vec<HistoryItemDto>,
}

impl HistoryOperationDto {
    pub fn from_records(op: &JournalOperationRecord, items: &[JournalItemRecord]) -> Self {
        let completed = op.status == JournalOperationStatus::Completed;
        let has_reversible = items.iter().any(|it| {
            it.action == "Disable"
                || it.action == "Enable"
                || it.action == "RestoreExisting"
                || it.before_state.contains("System")
        });
        Self {
            op_id: op.op_id.clone(),
            created_at: op.created_at.clone(),
            user_id: op.user_id,
            completed,
            has_reversible,
            items: items
                .iter()
                .map(|it| {
                    let is_failed = matches!(
                        it.status,
                        JournalItemStatus::Failed
                            | JournalItemStatus::Uncertain
                            | JournalItemStatus::Interrupted
                    );
                    let (error_en, error_vi) = if is_failed {
                        let outcome = match it.status {
                            JournalItemStatus::Uncertain => StepExecutionOutcome::Uncertain,
                            JournalItemStatus::Interrupted => StepExecutionOutcome::Interrupted,
                            _ => StepExecutionOutcome::Failed,
                        };
                        let (en, vi) =
                            explain_step_failure_bilingual(it.error_message.as_deref(), outcome);
                        (Some(en), Some(vi))
                    } else {
                        (None, None)
                    };
                    HistoryItemDto {
                        package_id: it.package_id.clone(),
                        friendly_name: humanize_package_id(&it.package_id),
                        action: it.action.clone(),
                        before_state: it.before_state.clone(),
                        failed: is_failed,
                        error_en,
                        error_vi,
                    }
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoProposalDto {
    pub op_id: String,
    pub reversible_items: Vec<ActionItemInput>,
    pub non_reversible_notes: Vec<String>,
}

impl From<&UndoPlanProposal> for UndoProposalDto {
    fn from(p: &UndoPlanProposal) -> Self {
        Self {
            op_id: p.op_id.clone(),
            reversible_items: p
                .reversible_requests
                .iter()
                .map(|r| ActionItemInput {
                    package_id: r.package_id.as_str().to_string(),
                    action: action_str(r.action).to_string(),
                })
                .collect(),
            non_reversible_notes: p.non_reversible_notes.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileEvalDto {
    pub profile_name: String,
    pub ready_count: usize,
    pub already_satisfied_count: usize,
    pub not_installed_count: usize,
    pub portability_warnings: Vec<WarningDto>,
    pub plan_items: Vec<ActionItemInput>,
}

impl From<&ProfileEvaluation> for ProfileEvalDto {
    fn from(e: &ProfileEvaluation) -> Self {
        Self {
            profile_name: e.profile_name.clone(),
            ready_count: e.plan_requests.len(),
            already_satisfied_count: e.already_satisfied.len(),
            not_installed_count: e.not_installed_on_target.len(),
            portability_warnings: e
                .portability_warnings
                .iter()
                .map(|w| WarningDto {
                    en: w.message_en.clone(),
                    vi: w.message_vi.clone(),
                })
                .collect(),
            plan_items: e
                .plan_requests
                .iter()
                .map(|r| ActionItemInput {
                    package_id: r.package_id.as_str().to_string(),
                    action: action_str(r.action).to_string(),
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoticeDto {
    pub level: &'static str,
    pub en: String,
    pub vi: String,
}

impl NoticeDto {
    pub fn info(en: impl Into<String>, vi: impl Into<String>) -> Self {
        Self {
            level: "info",
            en: en.into(),
            vi: vi.into(),
        }
    }

    pub fn success(en: impl Into<String>, vi: impl Into<String>) -> Self {
        Self {
            level: "success",
            en: en.into(),
            vi: vi.into(),
        }
    }

    pub fn error(en: impl Into<String>, vi: impl Into<String>) -> Self {
        Self {
            level: "error",
            en: en.into(),
            vi: vi.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveTaskDto {
    pub kind: &'static str,
    pub subject: Option<String>,
    pub busy: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IconEventDto {
    pub view_gen: u64,
    pub package_id: String,
    pub status: &'static str,
    pub cache_key: Option<String>,
    pub size_bytes: Option<u64>,
    pub app_label: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackagesLoadedDto {
    pub view_gen: u64,
    pub user_id: u32,
    pub rows: Vec<PackageRowDto>,
    pub counts: CountsDto,
    pub dynamic: DynamicProtectionDto,
    pub coverage: CoverageDto,
    pub elapsed_ms: u64,
    pub round_trips: u32,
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
pub struct PackageDeltaDto {
    pub view_gen: u64,
    pub package_id: String,
    pub present: bool,
    pub origin: Option<&'static str>,
    pub state: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryLoadedDto {
    pub operations: Vec<HistoryOperationDto>,
    pub snapshots: Vec<SnapshotDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogStatusDto {
    pub installed_catalogs: Vec<CatalogInfoDto>,
    pub updating: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApkInstallStatusDto {
    pub running: bool,
    pub label: Option<String>,
    pub split_count: usize,
    pub outcome: Option<&'static str>,
    pub detail: Option<String>,
}

impl ApkInstallStatusDto {
    pub fn started(label: String, split_count: usize) -> Self {
        Self {
            running: true,
            label: Some(label),
            split_count,
            outcome: None,
            detail: None,
        }
    }

    pub fn finished(rep: &ApkInstallReport) -> Self {
        let outcome = match rep.outcome {
            ApkInstallOutcome::Succeeded => "succeeded",
            ApkInstallOutcome::Failed => "failed",
            ApkInstallOutcome::Uncertain => "uncertain",
            ApkInstallOutcome::Cancelled => "cancelled",
        };
        Self {
            running: false,
            label: Some(rep.source_label.clone()),
            split_count: rep.split_count,
            outcome: Some(outcome),
            detail: Some(rep.detail.clone()),
        }
    }
}

// ---------------------------------------------------------------------------
// Frontend -> Rust Command Inputs (Untrusted until validated in Rust!)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionItemInput {
    pub package_id: String,
    pub action: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DryRunRequestInput {
    pub mode: String,
    pub downgrade_system_uninstall: bool,
    pub items: Vec<ActionItemInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)]
pub struct ExecutePlanInput {
    pub plan_id: String,
    pub expert_mode_acknowledged: bool,
    pub system_uninstall_acknowledged: bool,
    pub user_data_loss_acknowledged: bool,
    pub capture_snapshot_first: bool,
}

impl ExecutePlanInput {
    pub const fn to_acks(&self) -> UserAcknowledgments {
        UserAcknowledgments {
            expert_mode_acknowledged: self.expert_mode_acknowledged,
            system_uninstall_acknowledged: self.system_uninstall_acknowledged,
            user_data_loss_acknowledged: self.user_data_loss_acknowledged,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallApksInput {
    pub paths: Vec<String>,
    #[serde(default)]
    pub allow_downgrade: bool,
    #[serde(default)]
    pub grant_runtime_permissions: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnableTcpipInput {
    #[serde(default = "default_tcpip_port")]
    pub port: u16,
    pub confirmed: bool,
}

const fn default_tcpip_port() -> u16 {
    appdock_adb::DEFAULT_ADB_TCPIP_PORT
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportApkInput {
    pub package_id: String,
    pub dest_dir: String,
    pub split_folder: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportProfileInput {
    pub name: String,
    pub description: String,
    pub dest_path: String,
    pub selected_only: Option<Vec<String>>,
}

pub fn parse_safety_mode(raw: &str) -> Result<SafetyMode, String> {
    match raw {
        "safe" | "Safe" => Ok(SafetyMode::Safe),
        "expert" | "Expert" => Ok(SafetyMode::Expert),
        other => Err(format!("Unsupported safety mode '{other}'")),
    }
}

pub fn parse_package_action(raw: &str) -> Result<PackageAction, String> {
    match raw {
        "disable" | "Disable" => Ok(PackageAction::Disable),
        "enable" | "Enable" => Ok(PackageAction::Enable),
        "remove" | "uninstall" | "UninstallForUser" => {
            Ok(PackageAction::UninstallForUser { keep_data: false })
        }
        "removeKeepData" | "uninstallKeepData" | "UninstallForUser(keep_data)" => {
            Ok(PackageAction::UninstallForUser { keep_data: true })
        }
        "restore" | "RestoreExisting" => Ok(PackageAction::RestoreExisting),
        "resetUpdates" | "UninstallSystemUpdate" => Ok(PackageAction::UninstallSystemUpdate),
        other => Err(format!("Unsupported package action '{other}'")),
    }
}

pub const fn parse_export_format(split_folder: bool) -> ApkExportFormat {
    if split_folder {
        ApkExportFormat::SplitDirectory
    } else {
        ApkExportFormat::AutoSingleOrApks
    }
}

pub fn notice_from_export(rep: &ApkExportReport, display_name: &str) -> NoticeDto {
    let n = rep.files.len();
    let file_name = rep.output_path.file_name().map_or_else(
        || rep.output_path.display().to_string(),
        |f| f.to_string_lossy().into_owned(),
    );
    NoticeDto::success(
        format!("Exported {display_name} ({n} file(s)) as {file_name}."),
        format!("Đã xuất {display_name} ({n} tệp) thành {file_name}."),
    )
}

pub fn notice_from_recovery_scripts(w: &WrittenRecoveryScripts) -> NoticeDto {
    let folder = w.bat_path.parent().map_or_else(
        || w.bat_path.display().to_string(),
        |p| p.display().to_string(),
    );
    let n = w.restorable_package_count;
    NoticeDto::success(
        format!("Saved recovery scripts ({n} apps) to {folder}."),
        format!("Đã lưu tệp khôi phục ({n} ứng dụng) vào {folder}."),
    )
}

pub fn notice_from_reconcile(rep: &ReconciliationReport) -> NoticeDto {
    let n = rep.reconciled_items.len();
    NoticeDto::success(
        format!("Checked device and updated {n} interrupted item(s)."),
        format!("Đã kiểm tra lại máy và cập nhật {n} mục bị ngắt giữa chừng."),
    )
}

// ---------------------------------------------------------------------------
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

const fn reversibility_str(r: Reversibility) -> &'static str {
    match r {
        Reversibility::ReversibleViaEnable => "reversibleViaEnable",
        Reversibility::ReversibleViaInstallExisting => "reversibleViaInstallExisting",
        Reversibility::ReversibleViaReupdate => "reversibleViaReupdate",
        Reversibility::IrreversibleUserDataLoss => "irreversibleUserDataLoss",
    }
}

fn friendly_snapshot_label(raw: &str, vi: bool) -> String {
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

fn format_warning_bilingual(w: &SafetyWarning) -> WarningDto {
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LagAuditItemDto {
    pub package_id: String,
    pub friendly_name: String,
    pub tier: &'static str,
    pub pss_kb: u64,
    pub has_background_service: bool,
    pub recommended_action: &'static str,
    pub reason_en: String,
    pub reason_vi: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLagAuditDto {
    pub mem_total_kb: Option<u64>,
    pub mem_available_kb: Option<u64>,
    pub active_services_count: usize,
    pub total_reclaimable_kb: u64,
    pub bloat_ram_hogs: Vec<LagAuditItemDto>,
    pub adware_suspects: Vec<LagAuditItemDto>,
    pub background_drainers: Vec<LagAuditItemDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdTrapHitDto {
    pub timestamp: String,
    pub package_id: String,
    pub friendly_name: String,
    pub kind: &'static str,
    pub detail: String,
    pub safety_locked: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdTrapEventDto {
    pub running: bool,
    pub remaining_secs: u32,
    pub hit: Option<AdTrapHitDto>,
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
