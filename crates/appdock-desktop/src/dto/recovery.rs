//! Snapshots, execution history, undo proposals, profile evaluations, and bilingual notices.

use super::execution::{ActionItemInput, DryRunReportDto, WarningDto};
use super::formatting::{
    action_str, explain_step_failure_bilingual, friendly_snapshot_label, humanize_package_id,
};
use appdock_core::{
    ApkExportReport, BisectSessionState, ProfileEvaluation, ReconciliationReport, SnapshotDiff,
    StepExecutionOutcome, UndoPlanProposal, WrittenRecoveryScripts,
};
use appdock_store::{
    JournalItemRecord, JournalItemStatus, JournalOperationRecord, JournalOperationStatus,
    PackageStateSnapshot,
};
use serde::Serialize;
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

    /// Creates a user-friendly bilingual error notice for a failed action while logging
    /// the raw internal error to `tracing::warn!` instead of exposing technical details.
    pub fn error_for_action(
        en_action: impl AsRef<str>,
        vi_action: impl AsRef<str>,
        raw_error: impl std::fmt::Display,
    ) -> Self {
        let raw = raw_error.to_string();
        let en_prefix = en_action.as_ref().trim_end_matches('.');
        let vi_prefix = vi_action.as_ref().trim_end_matches('.');
        tracing::warn!(action = en_prefix, raw_error = %raw, "Action error surfaced as friendly notice");

        if let Some((cause_en, cause_vi)) = super::humanize_error_cause_bilingual(&raw) {
            Self::error(
                format!("{en_prefix}. {cause_en}"),
                format!("{vi_prefix}. {cause_vi}"),
            )
        } else {
            Self::error(
                format!("{en_prefix}. Please try again."),
                format!("{vi_prefix}. Vui lòng thử lại."),
            )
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
pub struct HistoryLoadedDto {
    pub operations: Vec<HistoryOperationDto>,
    pub snapshots: Vec<SnapshotDto>,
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BisectViewDto {
    pub session: BisectSessionState,
    pub probe_restore_items: Vec<ActionItemInput>,
    pub reapply_innocent_items: Vec<ActionItemInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreOtaBackupDryRunDto {
    pub snapshot_id: String,
    pub dry_run: DryRunReportDto,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PostOtaReapplyDryRunDto {
    pub snapshot_id: String,
    pub previous_build_fingerprint: String,
    pub current_build_fingerprint: String,
    pub ota_fingerprint_changed: bool,
    pub skipped_already_applied_or_missing: usize,
    pub dry_run: DryRunReportDto,
}

// ---------------------------------------------------------------------------
