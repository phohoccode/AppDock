//! Crash & disconnect Recovery Engine reconciling journal records against LIVE device state.
//!
//! Never trusts journal entries blindly: every unresolved item (`Executing` left by a hard
//! crash, or `Uncertain` / `Interrupted` left by a USB/Wi-Fi drop) is verified directly on
//! the reconnected device (`physical_serial` + `user_id`) before proposing resume or undo.

use crate::commands::{verify_device_physical_serial, verify_single_package_state};
use crate::error::{CoreError, CoreResult};
use appdock_adb::AdbTransport;
use appdock_android::{DeviceFingerprint, PackageId};
use appdock_safety::{PackageAction, PlanItemRequest};
use appdock_store::{AppDockStore, JournalItemStatus, JournalOperationStatus};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReconciledItemOutcome {
    /// Live device state matches `wanted_state` — the mutation DID take effect before crash/drop.
    AppliedOnDevice,
    /// Live device state still matches `before_state` — the mutation did NOT take effect.
    NotAppliedOnDevice,
    /// Live device state matches neither `before_state` nor `wanted_state` (external/manual drift).
    UnexpectedLiveState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconciledItemReport {
    pub item_id: i64,
    pub op_id: String,
    pub package_id: String,
    pub user_id: u32,
    pub prior_journal_status: JournalItemStatus,
    pub before_state: String,
    pub wanted_state: String,
    pub observed_live_state: String,
    pub outcome: ReconciledItemOutcome,
    pub note: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconciliationReport {
    pub physical_serial: String,
    pub reconciled_items: Vec<ReconciledItemReport>,
    pub updated_operations: Vec<String>,
}

/// Safe undo proposal derived from a journaled operation (must still pass through
/// [`crate::DryRunPlanner`] and [`appdock_safety::SafetyEngine`] before execution).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UndoPlanProposal {
    pub op_id: String,
    pub reversible_requests: Vec<PlanItemRequest>,
    pub non_reversible_notes: Vec<String>,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct RecoveryEngine;

impl RecoveryEngine {
    /// Reconciles every unresolved journal item (`Executing`, `Uncertain`, `Interrupted`)
    /// for `device.physical_serial` against live package states on the device.
    pub async fn reconcile_device_journal<T: AdbTransport + ?Sized>(
        transport: &T,
        store: &mut AppDockStore,
        device: &DeviceFingerprint,
        cancel: CancellationToken,
    ) -> CoreResult<ReconciliationReport> {
        let live_serial = verify_device_physical_serial(
            transport,
            &device.transport_serial,
            Duration::from_secs(8),
            cancel.clone(),
        )
        .await?;
        if live_serial != device.physical_serial {
            return Err(CoreError::DeviceIdentityMismatch {
                transport: device.transport_serial.clone(),
                expected: device.physical_serial.clone(),
                actual: live_serial,
            });
        }

        let unresolved = store.find_items_requiring_reconciliation(&device.physical_serial)?;
        let mut report = ReconciliationReport {
            physical_serial: device.physical_serial.clone(),
            ..ReconciliationReport::default()
        };
        let mut touched_ops: BTreeSet<String> = BTreeSet::new();

        for item in unresolved {
            let Some(op) = store.get_operation(&item.op_id)? else {
                continue;
            };
            let Ok(pkg_id) = PackageId::parse(&item.package_id) else {
                continue;
            };

            let live = verify_single_package_state(
                transport,
                &device.transport_serial,
                &pkg_id,
                op.user_id,
                device.sdk_int,
                Duration::from_secs(10),
                cancel.clone(),
            )
            .await?;

            let observed_label = live.state_label().to_string();
            let (outcome, note) = if observed_label == item.wanted_state
                || (item.action.starts_with("UninstallForUser") && observed_label == "Absent")
            {
                (
                    ReconciledItemOutcome::AppliedOnDevice,
                    format!(
                        "Live device verification confirmed '{pkg_id}' is in target state '{observed_label}' (action applied before disconnect/crash)."
                    ),
                )
            } else if observed_label == item.before_state {
                (
                    ReconciledItemOutcome::NotAppliedOnDevice,
                    format!(
                        "Live device verification confirmed '{pkg_id}' remained in original state '{observed_label}' (action did not take effect)."
                    ),
                )
            } else {
                (
                    ReconciledItemOutcome::UnexpectedLiveState,
                    format!(
                        "Live device reports '{observed_label}', matching neither before='{}' nor wanted='{}'. Manual review recommended.",
                        item.before_state, item.wanted_state
                    ),
                )
            };

            store.reconcile_item_with_live_state(item.item_id, &observed_label, &note)?;
            touched_ops.insert(item.op_id.clone());

            report.reconciled_items.push(ReconciledItemReport {
                item_id: item.item_id,
                op_id: item.op_id,
                package_id: item.package_id,
                user_id: op.user_id,
                prior_journal_status: item.status,
                before_state: item.before_state,
                wanted_state: item.wanted_state,
                observed_live_state: observed_label,
                outcome,
                note,
            });
        }

        // Update parent operation status once no unresolved items remain.
        for op_id in touched_ops {
            let items = store.list_operation_items(&op_id)?;
            let still_unresolved = items.iter().any(|i| {
                matches!(
                    i.status,
                    JournalItemStatus::Executing
                        | JournalItemStatus::Uncertain
                        | JournalItemStatus::Interrupted
                )
            });
            if !still_unresolved {
                let all_applied = items.iter().all(|i| {
                    i.status == JournalItemStatus::Committed
                        || (i.status == JournalItemStatus::Reconciled
                            && item_reconciled_as_applied(i))
                });
                let new_status = if all_applied {
                    JournalOperationStatus::Completed
                } else {
                    JournalOperationStatus::PartialFailure
                };
                store.update_operation_status(&op_id, new_status, true)?;
                report.updated_operations.push(op_id);
            }
        }

        Ok(report)
    }

    /// Proposes safe inverse actions to undo an existing operation, considering ONLY items
    /// confirmed as applied on the device (`Committed`, or `Reconciled` with target state).
    pub fn build_undo_proposal(store: &AppDockStore, op_id: &str) -> CoreResult<UndoPlanProposal> {
        let items = store.list_operation_items(op_id)?;
        let mut proposal = UndoPlanProposal {
            op_id: op_id.to_string(),
            ..UndoPlanProposal::default()
        };

        // Reverse order of original execution.
        for item in items.into_iter().rev() {
            let applied = item.status == JournalItemStatus::Committed
                || (item.status == JournalItemStatus::Reconciled
                    && item_reconciled_as_applied(&item));
            if !applied {
                continue;
            }

            if item.after_state.as_deref() == Some("Absent") {
                proposal.non_reversible_notes.push(format!(
                    "'{}' was a User app and is no longer present on device; cannot restore via ADB without an APK backup.",
                    item.package_id
                ));
                continue;
            }

            let Ok(pkg_id) = PackageId::parse(&item.package_id) else {
                continue;
            };

            let inverse = match (item.before_state.as_str(), item.wanted_state.as_str()) {
                ("Enabled", "Disabled") => Some(PackageAction::Enable),
                ("Enabled", "UninstalledForUser") => Some(PackageAction::RestoreExisting),
                ("Disabled", "Enabled") => Some(PackageAction::Disable),
                _ => None,
            };

            if let Some(action) = inverse {
                proposal.reversible_requests.push(PlanItemRequest {
                    package_id: pkg_id,
                    action,
                    known_needed_by: Vec::new(),
                });
            }
        }

        Ok(proposal)
    }
}

fn item_reconciled_as_applied(item: &appdock_store::JournalItemRecord) -> bool {
    item.after_state.as_deref() == Some(item.wanted_state.as_str())
        || (item.action.starts_with("UninstallForUser")
            && item.after_state.as_deref() == Some("Absent"))
}
