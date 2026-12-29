//! Crash & disconnect Recovery Engine reconciling journal records against LIVE device state.
//!
//! Never trusts journal entries blindly: every unresolved item (`Executing` left by a hard
//! crash, or `Uncertain` / `Interrupted` left by a USB/Wi-Fi drop) is verified directly on
//! the reconnected device (`physical_serial` + `user_id`) before proposing resume or undo.

use crate::commands::{
    build_action_commands, verify_device_physical_serial, verify_single_package_state,
};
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
    ///
    /// Security & anti-misoperation guards built into both scripts:
    /// - Verifies `adb` binary availability before running
    /// - Queries live `ro.serialno` (fallback `ro.boot.serialno`) and ABORTS unless it matches
    ///   `device.physical_serial` (prevents operating on a swapped device or reassigned Wi-Fi IP)
    /// - Verifies target Android user profile (`UserInfo{<user_id>:`) exists before running
    /// - Requires explicit interactive confirmation (overridable via `--yes`)
    /// - Strictly scopes to validated `PackageId`s and NEVER claims to restore user app data
    pub fn generate_recovery_scripts(
        device: &DeviceFingerprint,
        user_id: u32,
        packages: &[ScannedPackage],
    ) -> EmergencyRecoveryScripts {
        let safe_transport: String = device
            .transport_serial
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '_'))
            .collect();
        let safe_physical: String = device
            .physical_serial
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '_'))
            .collect();
        let safe_model: String = device
            .display_name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
            .take(64)
            .collect();
        let mut cmds: Vec<String> = Vec::new();
        for pkg in packages {
            let pid = pkg.package_id.as_str();
            let Ok(parsed) = PackageId::parse(pid) else {
                continue;
            };
            let action = match pkg.state {
                PackageInstallState::Disabled => Some(PackageAction::Enable),
                PackageInstallState::UninstalledForUser if pkg.origin != PackageOrigin::User => {
                    Some(PackageAction::RestoreExisting)
                }
                _ => None,
            };
            if let Some(act) = action {
                cmds.extend(build_action_commands(act, &parsed, user_id, device.sdk_int));
            }
        }
        let count = cmds.len();

        // --- Windows Batch (.bat) with strict device, user, ADB discovery, and confirmation guards ---
        let mut bat = String::new();
        let _ = writeln!(bat, "@echo off");
        let _ = writeln!(bat, "setlocal enabledelayedexpansion");
        let _ = writeln!(bat, "REM AppDock Emergency Recovery Script (Windows)");
        let _ = writeln!(
            bat,
            "REM Target Device: {safe_model} | Physical Serial: {safe_physical} | User: {user_id}"
        );
        let _ = writeln!(
            bat,
            "REM Scope: Re-enables disabled apps and restores uninstalled SYSTEM packages ONLY ({count} command(s))."
        );
        let _ = writeln!(
            bat,
            "REM LIMITATION: Does NOT restore uninstalled User apps or /data/data application data."
        );
        let _ = writeln!(bat, "set \"EXPECTED_PHYSICAL={safe_physical}\"");
        let _ = writeln!(bat, "set \"TARGET_TRANSPORT={safe_transport}\"");
        let _ = writeln!(bat, "set \"TARGET_USER={user_id}\"");
        let _ = writeln!(bat, "where adb >nul 2>&1");
        let _ = writeln!(bat, "if errorlevel 1 (");
        let _ = writeln!(
            bat,
            "    for %%D in (\"%LOCALAPPDATA%\\AppDock\\tools\\platform-tools\" \"%ANDROID_HOME%\\platform-tools\" \"%ANDROID_SDK_ROOT%\\platform-tools\" \"%LOCALAPPDATA%\\Android\\Sdk\\platform-tools\") do ("
        );
        let _ = writeln!(
            bat,
            "        if exist \"%%~D\\adb.exe\" set \"PATH=%%~D;!PATH!\""
        );
        let _ = writeln!(bat, "    )");
        let _ = writeln!(bat, ")");
        let _ = writeln!(bat, "where adb >nul 2>&1");
        let _ = writeln!(
            bat,
            "if errorlevel 1 (echo ERROR: adb not found in PATH or standard Android SDK locations. Install Android Platform Tools first. & exit /b 1)"
        );
        let _ = writeln!(bat, "set \"LIVE_SERIAL=\"");
        let _ = writeln!(
            bat,
            "for /f \"usebackq delims=\" %%i in (`adb -s \"%TARGET_TRANSPORT%\" shell getprop ro.serialno 2^>nul`) do set \"LIVE_SERIAL=%%i\""
        );
        let _ = writeln!(bat, "set \"LIVE_SERIAL=!LIVE_SERIAL: =!\"");
        let _ = writeln!(
            bat,
            "if \"!LIVE_SERIAL!\"==\"\" for /f \"usebackq delims=\" %%i in (`adb -s \"%TARGET_TRANSPORT%\" shell getprop ro.boot.serialno 2^>nul`) do set \"LIVE_SERIAL=%%i\""
        );
        let _ = writeln!(
            bat,
            "if /i not \"!LIVE_SERIAL!\"==\"%EXPECTED_PHYSICAL%\" ("
        );
        let _ = writeln!(
            bat,
            "    echo ERROR: Device identity mismatch! Expected physical serial '%EXPECTED_PHYSICAL%', got '!LIVE_SERIAL!'."
        );
        let _ = writeln!(
            bat,
            "    echo Refusing to run recovery commands on the wrong device."
        );
        let _ = writeln!(bat, "    exit /b 1");
        let _ = writeln!(bat, ")");
        let _ = writeln!(
            bat,
            "adb -s \"%TARGET_TRANSPORT%\" shell pm list users 2>nul | findstr /c:\"UserInfo{{%TARGET_USER%:\" >nul"
        );
        let _ = writeln!(
            bat,
            "if errorlevel 1 (echo ERROR: Android user %TARGET_USER% not found on device. Aborting. & exit /b 1)"
        );
        let _ = writeln!(
            bat,
            "echo Verified device: {safe_model} (serial=%EXPECTED_PHYSICAL%, user=%TARGET_USER%)."
        );
        let _ = writeln!(
            bat,
            "echo Ready to run {count} package restore command(s). User app data (/data/data) is NOT restored."
        );
        let _ = writeln!(bat, "if /i not \"%~1\"==\"--yes\" (");
        let _ = writeln!(bat, "    set /p CONFIRM=\"Proceed with recovery? [y/N]: \"");
        let _ = writeln!(
            bat,
            "    if /i not \"!CONFIRM!\"==\"y\" (echo Aborted by user. & exit /b 0)"
        );
        let _ = writeln!(bat, ")");
        for shell_cmd in &cmds {
            let _ = writeln!(bat, "adb -s \"%TARGET_TRANSPORT%\" shell {shell_cmd}");
        }
        let _ = writeln!(bat, "echo Done ({count} package restore command(s)).");
        let _ = writeln!(bat, "if /i not \"%~1\"==\"--yes\" pause");

        // --- POSIX Shell (.sh) with strict device, user, and confirmation guards ---
        let mut sh = String::new();
        let _ = writeln!(sh, "#!/usr/bin/env sh");
        let _ = writeln!(sh, "# AppDock Emergency Recovery Script (Linux/macOS)");
        let _ = writeln!(
            sh,
            "# Target Device: {safe_model} | Physical Serial: {safe_physical} | User: {user_id}"
        );
        let _ = writeln!(
            sh,
            "# Scope: Re-enables disabled apps and restores uninstalled SYSTEM packages ONLY ({count} command(s))."
        );
        let _ = writeln!(
            sh,
            "# LIMITATION: Does NOT restore uninstalled User apps or /data/data application data."
        );
        let _ = writeln!(sh, "set -eu");
        let _ = writeln!(sh, "EXPECTED_PHYSICAL='{safe_physical}'");
        let _ = writeln!(sh, "TARGET_TRANSPORT='{safe_transport}'");
        let _ = writeln!(sh, "TARGET_USER='{user_id}'");
        let _ = writeln!(sh, "if ! command -v adb >/dev/null 2>&1; then");
        let _ = writeln!(
            sh,
            "  for d in \"$HOME/.local/share/appdock/tools/platform-tools\" \"${{ANDROID_HOME:-}}/platform-tools\" \"${{ANDROID_SDK_ROOT:-}}/platform-tools\" \"$HOME/Android/Sdk/platform-tools\" \"$HOME/Library/Android/sdk/platform-tools\" /opt/homebrew/bin /usr/local/bin; do"
        );
        let _ = writeln!(
            sh,
            "    if [ -x \"$d/adb\" ]; then PATH=\"$d:$PATH\"; export PATH; break; fi"
        );
        let _ = writeln!(sh, "  done");
        let _ = writeln!(sh, "fi");
        let _ = writeln!(
            sh,
            "command -v adb >/dev/null 2>&1 || {{ echo 'ERROR: adb not found in PATH or standard Android SDK locations.' >&2; exit 1; }}"
        );
        let _ = writeln!(
            sh,
            "LIVE_SERIAL=\"$(adb -s \"$TARGET_TRANSPORT\" shell getprop ro.serialno 2>/dev/null | tr -d '\\r\\n ')\""
        );
        let _ = writeln!(
            sh,
            "if [ -z \"$LIVE_SERIAL\" ]; then LIVE_SERIAL=\"$(adb -s \"$TARGET_TRANSPORT\" shell getprop ro.boot.serialno 2>/dev/null | tr -d '\\r\\n ')\"; fi"
        );
        let _ = writeln!(
            sh,
            "if [ \"$LIVE_SERIAL\" != \"$EXPECTED_PHYSICAL\" ]; then"
        );
        let _ = writeln!(
            sh,
            "  echo \"ERROR: Device identity mismatch! Expected '$EXPECTED_PHYSICAL', got '$LIVE_SERIAL'.\" >&2"
        );
        let _ = writeln!(sh, "  exit 1");
        let _ = writeln!(sh, "fi");
        let _ = writeln!(
            sh,
            "if ! adb -s \"$TARGET_TRANSPORT\" shell pm list users 2>/dev/null | grep -Fq \"UserInfo{{$TARGET_USER:\"; then"
        );
        let _ = writeln!(
            sh,
            "  echo \"ERROR: Android user $TARGET_USER not found on device.\" >&2"
        );
        let _ = writeln!(sh, "  exit 1");
        let _ = writeln!(sh, "fi");
        let _ = writeln!(
            sh,
            "echo \"Verified device: {safe_model} (serial=$EXPECTED_PHYSICAL, user=$TARGET_USER).\""
        );
        let _ = writeln!(
            sh,
            "echo \"Ready to run {count} package restore command(s). User app data (/data/data) is NOT restored.\""
        );
        let _ = writeln!(sh, "if [ \"${{1:-}}\" != '--yes' ]; then");
        let _ = writeln!(sh, "  printf 'Proceed with recovery? [y/N]: '");
        let _ = writeln!(sh, "  read -r CONFIRM");
        let _ = writeln!(
            sh,
            "  case \"$CONFIRM\" in y|Y) ;; *) echo 'Aborted by user.'; exit 0 ;; esac"
        );
        let _ = writeln!(sh, "fi");
        for shell_cmd in &cmds {
            let _ = writeln!(sh, "adb -s \"$TARGET_TRANSPORT\" shell {shell_cmd}");
        }
        let _ = writeln!(sh, "echo \"Done ({count} package restore command(s)).\"");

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
