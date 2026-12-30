//! Dry-run preview, batch execution progress/results, APK install, and untrusted command input DTOs.

use super::formatting::{
    action_str, classify_and_explain_step_failure, explain_blocked_item_bilingual,
    format_warning_bilingual_with_labels, humanize_package_id, reversibility_str,
};
use appdock_core::{
    ApkExportFormat, ApkInstallOutcome, ApkInstallReport, BatchExecutionReport,
    BatchProgressUpdate, BatchStepPhase, DryRunReport, StepExecutionOutcome,
};
use appdock_safety::{PackageAction, SafetyMode, UserAcknowledgments};
use appdock_store::JournalOperationStatus;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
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

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TamePackagesInput {
    pub package_ids: Vec<String>,
    pub level: String,
    pub mode: String,
    #[serde(default)]
    pub aggressive_acknowledged: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TamePreviewDto {
    pub level: String,
    pub eligible_packages: Vec<String>,
    pub blocked: Vec<BatchRestrictErrorDto>,
    pub requires_aggressive_ack: bool,
    pub capabilities_notes: Vec<String>,
    pub warnings_en: Vec<String>,
    pub warnings_vi: Vec<String>,
    pub planned_actions: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TameBatchReportDto {
    pub level: String,
    pub succeeded: Vec<appdock_core::TameExecutionReport>,
    pub blocked: Vec<BatchRestrictErrorDto>,
    pub failed: Vec<BatchRestrictErrorDto>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UntamePackagesInput {
    pub package_ids: Vec<String>,
    pub mode: String,
    #[serde(default)]
    pub overwrite_external_drift: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UntameBatchReportDto {
    pub reports: Vec<appdock_core::UntameReport>,
    pub failed: Vec<BatchRestrictErrorDto>,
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
    pub explanation_en: String,
    pub explanation_vi: String,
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
                    let (explanation_en, explanation_vi) = explain_blocked_item_bilingual(b);
                    BlockedItemDto {
                        package_id: pid.to_string(),
                        friendly_name: resolve(pid),
                        explanation: b.explanation.clone(),
                        explanation_en,
                        explanation_vi,
                    }
                })
                .collect(),
            warnings: r
                .warnings
                .iter()
                .map(|w| format_warning_bilingual_with_labels(w, cached_labels))
                .collect(),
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
    pub action: &'static str,
    pub outcome: &'static str,
    pub category: &'static str,
    pub reason_en: String,
    pub reason_vi: String,
    pub technical_detail: Option<String>,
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
            let action = actions_by_pkg.get(pid).copied().unwrap_or("disable");
            let explained =
                classify_and_explain_step_failure(rec.detail.as_deref(), rec.outcome, Some(action));
            let technical_detail = rec
                .detail
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| {
                    if s.chars().count() > 260 {
                        let clipped: String = s.chars().take(260).collect();
                        format!("{clipped}...")
                    } else {
                        s.to_string()
                    }
                });
            failures.push(BatchStepFailureDto {
                package_id: pid.to_string(),
                friendly_name: resolve(pid),
                action,
                outcome: outcome_str,
                category: explained.category,
                reason_en: explained.en,
                reason_vi: explained.vi,
                technical_detail,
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApkPreInstallCheckDto {
    pub paths: Vec<String>,
    pub source_label: String,
    pub split_count: usize,
    pub total_bytes: u64,
    pub package_id: Option<String>,
    pub app_label: Option<String>,
    pub apk_version_code: Option<u64>,
    pub apk_version_name: Option<String>,
    pub already_installed: bool,
    pub installed_label: Option<String>,
    pub installed_state: Option<&'static str>,
    pub installed_version_code: Option<u64>,
    pub installed_version_name: Option<String>,
    pub comparison: &'static str,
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
