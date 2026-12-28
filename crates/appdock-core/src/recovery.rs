//! Crash & disconnect Recovery Engine reconciling journal records against LIVE device state.
//!
//! Never trusts journal entries blindly: every unresolved item (`Executing` left by a hard
//! crash, or `Uncertain` / `Interrupted` left by a USB/Wi-Fi drop) is verified directly on
//! the reconnected device (`physical_serial` + `user_id`) before proposing resume or undo.

use crate::commands::{verify_device_physical_serial, verify_single_package_state};
use crate::error::{CoreError, CoreResult};
use appdock_adb::AdbTransport;
use appdock_android::{
    DeviceFingerprint, PackageId, PackageInstallState, PackageOrigin, ScannedPackage,
};
use appdock_safety::{PackageAction, PlanItemRequest};
use appdock_store::{AppDockStore, JournalItemStatus, JournalOperationStatus, atomic_write_file};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmergencyRecoveryScripts {
    pub windows_bat: String,
    pub unix_sh: String,
    pub restorable_package_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WrittenRecoveryScripts {
    pub bat_path: PathBuf,
    pub sh_path: PathBuf,
    pub restorable_package_count: usize,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct RecoveryEngine;

impl RecoveryEngine {
    /// Generates offline Emergency Recovery Scripts (`.bat` for Windows, `.sh` for Linux/macOS)
    /// for all Disabled and Uninstalled-for-User system packages on `(device, user_id)`.
    pub fn generate_recovery_scripts(
        device: &DeviceFingerprint,
        user_id: u32,
        packages: &[ScannedPackage],
    ) -> EmergencyRecoveryScripts {
        let safe_serial: String = device
            .transport_serial
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '_'))
            .collect();
        let user_flag = if device.sdk_int == 0 || device.sdk_int >= 21 {
            format!(" --user {user_id}")
        } else {
            String::new()
        };

        let mut bat = String::new();
        let mut sh = String::new();

        let _ = writeln!(bat, "@echo off");
        let _ = writeln!(bat, "REM AppDock Emergency Recovery Script (Windows)");
        let _ = writeln!(
            bat,
            "REM Device: {} | Physical Serial: {} | User: {user_id}",
            device.display_name, device.physical_serial
        );
        let _ = writeln!(
            bat,
            "REM NOTE: Re-enables disabled apps and restores uninstalled SYSTEM packages only."
        );
        let _ = writeln!(
            bat,
            "REM User-installed apps and /data/data application data cannot be restored via ADB."
        );
        let _ = writeln!(bat, "echo Restoring packages for user {user_id}...");

        let _ = writeln!(sh, "#!/usr/bin/env sh");
        let _ = writeln!(sh, "# AppDock Emergency Recovery Script (Linux/macOS)");
        let _ = writeln!(
            sh,
            "# Device: {} | Physical Serial: {} | User: {user_id}",
            device.display_name, device.physical_serial
        );
        let _ = writeln!(
            sh,
            "# NOTE: Re-enables disabled apps and restores uninstalled SYSTEM packages only."
        );
        let _ = writeln!(
            sh,
            "# User-installed apps and /data/data application data cannot be restored via ADB."
        );
        let _ = writeln!(sh, "set -u");
        let _ = writeln!(sh, "echo \"Restoring packages for user {user_id}...\"");

        let mut count = 0usize;
        for pkg in packages {
            let pid = pkg.package_id.as_str();
            if PackageId::parse(pid).is_err() {
                continue;
            }
            let cmd = match pkg.state {
                PackageInstallState::Disabled => {
                    if device.sdk_int > 0 && device.sdk_int < 23 {
                        Some(format!("pm unhide{user_flag} {pid}"))
                    } else {
                        Some(format!("pm enable{user_flag} {pid}"))
                    }
                }
                PackageInstallState::UninstalledForUser if pkg.origin != PackageOrigin::User => {
                    if device.sdk_int > 0 && device.sdk_int < 28 {
                        Some(format!("pm install-existing{user_flag} {pid}"))
                    } else {
                        Some(format!("cmd package install-existing{user_flag} {pid}"))
                    }
                }
                _ => None,
            };

            if let Some(shell_cmd) = cmd {
                let _ = writeln!(bat, "adb -s {safe_serial} shell {shell_cmd}");
                let _ = writeln!(sh, "adb -s '{safe_serial}' shell {shell_cmd}");
                count += 1;
            }
        }

        let _ = writeln!(bat, "echo Done ({count} package restore commands).");
        let _ = writeln!(bat, "pause");
        let _ = writeln!(sh, "echo \"Done ({count} package restore commands).\"");

        EmergencyRecoveryScripts {
            windows_bat: bat,
            unix_sh: sh,
            restorable_package_count: count,
        }
    }

    /// Writes both `.bat` and `.sh` emergency recovery scripts atomically to `dest_dir`.
    pub fn write_recovery_scripts(
        dest_dir: &Path,
        device: &DeviceFingerprint,
        user_id: u32,
        packages: &[ScannedPackage],
    ) -> CoreResult<WrittenRecoveryScripts> {
        let scripts = Self::generate_recovery_scripts(device, user_id, packages);
        std::fs::create_dir_all(dest_dir)?;
        let safe_serial: String = device
            .physical_serial
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
            .take(32)
            .collect();
        let stem = format!("appdock_recovery_{safe_serial}_u{user_id}");
        let bat_path = dest_dir.join(format!("{stem}.bat"));
        let sh_path = dest_dir.join(format!("{stem}.sh"));
        atomic_write_file(&bat_path, scripts.windows_bat.as_bytes())?;
        atomic_write_file(&sh_path, scripts.unix_sh.as_bytes())?;
        Ok(WrittenRecoveryScripts {
            bat_path,
            sh_path,
            restorable_package_count: scripts.restorable_package_count,
        })
    }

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
