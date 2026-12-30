//! Safety Engine evaluating requests against immutable blocklists, dynamic live probes,
//! batch-level invariants (no 0-launcher / 0-IME / 0-WebView states), and disable-first policy.

use crate::blocklist::hard_block_reason_for_device;
use crate::error::{SafetyError, SafetyResult};
use crate::plan::{
    BlockReason, BlockedItem, DEFAULT_MAX_PLAN_AGE_SECS, OperationTarget, PackageAction,
    Reversibility, SafetyMode, SafetyWarning, ValidatedExecutionPlan, ValidatedStep,
};
use crate::probes::DynamicProtectionSnapshot;
use appdock_android::{
    DeviceFingerprint, PackageId, PackageInstallState, PackageOrigin, ScannedPackage,
};
use jiff::Timestamp;
use std::collections::{BTreeSet, HashMap, HashSet};
use uuid::Uuid;

/// A single user-requested package operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanItemRequest {
    pub package_id: PackageId,
    pub action: PackageAction,
    /// Optional known `needed_by` packages (informational warning only; NEVER auto-removed!).
    pub known_needed_by: Vec<String>,
}

/// Complete input to [`SafetyEngine::validate_plan`].
#[derive(Debug, Clone)]
pub struct PlanRequest {
    pub target: OperationTarget,
    pub mode: SafetyMode,
    /// When `true` in `SafetyMode::Safe`, requesting `UninstallForUser` on an enabled system app
    /// automatically downgrades to `Disable` (prefer disable before uninstall).
    /// When `false` in `SafetyMode::Safe`, direct system uninstall is blocked outright.
    pub downgrade_system_uninstall_to_disable: bool,
    pub max_plan_age_secs: Option<i64>,
    pub items: Vec<PlanItemRequest>,
}

/// Stateless Safety Engine validator producing sealed [`ValidatedExecutionPlan`] values.
#[derive(Debug, Default, Clone, Copy)]
pub struct SafetyEngine;

impl SafetyEngine {
    pub fn validate_plan(
        request: &PlanRequest,
        device: &DeviceFingerprint,
        live_packages: &[ScannedPackage],
        dynamic: &DynamicProtectionSnapshot,
        now: Timestamp,
    ) -> SafetyResult<ValidatedExecutionPlan> {
        if request.target.physical_serial.trim().is_empty()
            || request.target.transport_serial.trim().is_empty()
        {
            return Err(SafetyError::InvalidTarget(
                "physical_serial and transport_serial must be non-empty".to_string(),
            ));
        }
        if request.target.physical_serial != device.physical_serial {
            return Err(SafetyError::InvalidTarget(format!(
                "target physical_serial '{}' does not match device '{}'",
                request.target.physical_serial, device.physical_serial
            )));
        }
        if request.target.user_id != dynamic.user_id {
            return Err(SafetyError::InvalidTarget(format!(
                "target user_id {} does not match dynamic probe user_id {}",
                request.target.user_id, dynamic.user_id
            )));
        }

        let pkg_map: HashMap<&PackageId, &ScannedPackage> =
            live_packages.iter().map(|p| (&p.package_id, p)).collect();

        let mut remaining_launchers: BTreeSet<PackageId> = dynamic.all_launchers.clone();
        let mut remaining_imes: BTreeSet<PackageId> = dynamic.enabled_imes.clone();
        let mut remaining_webviews: BTreeSet<PackageId> = dynamic.valid_webviews.clone();

        let mut seen_packages: HashSet<&PackageId> = HashSet::new();
        let mut steps = Vec::new();
        let mut blocked = Vec::new();
        let mut warnings = Vec::new();
        let mut requires_expert_ack = false;
        let mut requires_user_data_loss_ack = false;
        let mut requires_system_uninstall_ack = false;

        let supports_disable = device.sdk_int == 0 || device.sdk_int >= 23;

        for item in &request.items {
            if !seen_packages.insert(&item.package_id) {
                blocked.push(BlockedItem {
                    package_id: item.package_id.clone(),
                    requested_action: item.action,
                    reason: BlockReason::DuplicatePackageInRequest,
                    explanation: "Duplicate package entry in the same execution request."
                        .to_string(),
                });
                continue;
            }

            let Some(&live_pkg) = pkg_map.get(&item.package_id) else {
                blocked.push(BlockedItem {
                    package_id: item.package_id.clone(),
                    requested_action: item.action,
                    reason: BlockReason::PackageNotFoundOnDevice,
                    explanation: format!(
                        "Package '{}' was not found for user {} on this device.",
                        item.package_id, request.target.user_id
                    ),
                });
                continue;
            };

            // Destructive / restrictive operations MUST pass all immutable & dynamic guards
            // regardless of SafetyMode (Expert Mode CANNOT bypass these!).
            if item.action.is_destructive() {
                let tv_env = device.is_tv_environment();

                // 1. Fail-closed if any mandatory dynamic protection probe could not be verified
                // (or if a TV environment was evaluated without TV protection probes).
                if !dynamic.health.all_mandatory_verified()
                    || (tv_env && !dynamic.health.tv_probes_requested)
                {
                    let mut domains: Vec<String> = dynamic
                        .health
                        .unverified_domains()
                        .into_iter()
                        .map(ToString::to_string)
                        .collect();
                    if tv_env && !dynamic.health.tv_probes_requested {
                        domains.push("TV Core Services (Settings/TIF/Remote)".to_string());
                    }
                    blocked.push(BlockedItem {
                        package_id: item.package_id.clone(),
                        requested_action: item.action,
                        reason: BlockReason::ProbeFailedClosed {
                            unverified_domains: domains.clone(),
                        },
                        explanation: format!(
                            "Fail-closed: could not verify mandatory device protection(s): {}. Destructive operations are blocked.",
                            domains.join(", ")
                        ),
                    });
                    continue;
                }

                // 2. Immutable Hard Blocklist (never bypassable; includes TV core protections on TV environments).
                if let Some(reason) = hard_block_reason_for_device(&item.package_id, device) {
                    blocked.push(BlockedItem {
                        package_id: item.package_id.clone(),
                        requested_action: item.action,
                        reason: BlockReason::HardBlocklist {
                            reason: reason.to_string(),
                        },
                        explanation: format!("Hard-blocked critical package: {reason}"),
                    });
                    continue;
                }

                // 3. Dynamic Protection: Device Owner / Profile Owner (MDM).
                if dynamic.is_mdm_owner(&item.package_id) {
                    blocked.push(BlockedItem {
                        package_id: item.package_id.clone(),
                        requested_action: item.action,
                        reason: BlockReason::DynamicMdmOwner,
                        explanation: "Package is an active Device Owner or Profile Owner (MDM) on this device.".to_string(),
                    });
                    continue;
                }

                // 4. Dynamic Protection: Active or last remaining Home Launcher.
                if dynamic.active_launcher.as_ref() == Some(&item.package_id) {
                    blocked.push(BlockedItem {
                        package_id: item.package_id.clone(),
                        requested_action: item.action,
                        reason: BlockReason::DynamicActiveLauncher,
                        explanation: "Package is the active default Home Launcher. Switch to another launcher before modifying it.".to_string(),
                    });
                    continue;
                }
                if remaining_launchers.contains(&item.package_id) && remaining_launchers.len() <= 1
                {
                    blocked.push(BlockedItem {
                        package_id: item.package_id.clone(),
                        requested_action: item.action,
                        reason: BlockReason::DynamicLastRemainingLauncher,
                        explanation: "Cannot remove or disable the last remaining Home Launcher on this user profile.".to_string(),
                    });
                    continue;
                }

                // 5. Dynamic Protection: Active or last remaining IME (Keyboard).
                if dynamic.active_ime.as_ref() == Some(&item.package_id) {
                    blocked.push(BlockedItem {
                        package_id: item.package_id.clone(),
                        requested_action: item.action,
                        reason: BlockReason::DynamicActiveIme,
                        explanation: "Package is the active default keyboard (IME). Switch default keyboard first.".to_string(),
                    });
                    continue;
                }
                if remaining_imes.contains(&item.package_id) && remaining_imes.len() <= 1 {
                    blocked.push(BlockedItem {
                        package_id: item.package_id.clone(),
                        requested_action: item.action,
                        reason: BlockReason::DynamicLastRemainingIme,
                        explanation:
                            "Cannot remove or disable the last remaining enabled keyboard (IME)."
                                .to_string(),
                    });
                    continue;
                }

                // 6. Dynamic Protection: Active or last valid WebView provider.
                if dynamic.active_webview.as_ref() == Some(&item.package_id) {
                    blocked.push(BlockedItem {
                        package_id: item.package_id.clone(),
                        requested_action: item.action,
                        reason: BlockReason::DynamicActiveWebView,
                        explanation: "Package is the active system WebView provider. Switch WebView implementation in Developer Options first.".to_string(),
                    });
                    continue;
                }
                if remaining_webviews.contains(&item.package_id) && remaining_webviews.len() <= 1 {
                    blocked.push(BlockedItem {
                        package_id: item.package_id.clone(),
                        requested_action: item.action,
                        reason: BlockReason::DynamicLastRemainingWebView,
                        explanation:
                            "Cannot remove or disable the last remaining valid WebView provider."
                                .to_string(),
                    });
                    continue;
                }

                // 7. Dynamic Protection: Active System Settings app.
                if dynamic.active_settings.as_ref() == Some(&item.package_id) {
                    blocked.push(BlockedItem {
                        package_id: item.package_id.clone(),
                        requested_action: item.action,
                        reason: BlockReason::DynamicActiveSettings,
                        explanation: "Package is the active System Settings app required for device configuration and recovery.".to_string(),
                    });
                    continue;
                }

                // 8. TV Dynamic Protections (triggered by EITHER TV form factor OR TV capabilities).
                if tv_env {
                    if dynamic.bluetooth_remote_services.contains(&item.package_id) {
                        blocked.push(BlockedItem {
                            package_id: item.package_id.clone(),
                            requested_action: item.action,
                            reason: BlockReason::DynamicTvCoreService {
                                domain: "Bluetooth / Remote Control".to_string(),
                            },
                            explanation: "Protected TV Bluetooth / remote control service; disabling may render the TV remote unusable.".to_string(),
                        });
                        continue;
                    }
                    if dynamic.tv_input_services.contains(&item.package_id) {
                        blocked.push(BlockedItem {
                            package_id: item.package_id.clone(),
                            requested_action: item.action,
                            reason: BlockReason::DynamicTvCoreService {
                                domain: "TV Input Framework / HDMI".to_string(),
                            },
                            explanation: "Protected TV Input Framework / HDMI input service detected dynamically on this TV.".to_string(),
                        });
                        continue;
                    }
                    if dynamic.setup_wizard_packages.contains(&item.package_id) {
                        blocked.push(BlockedItem {
                            package_id: item.package_id.clone(),
                            requested_action: item.action,
                            reason: BlockReason::DynamicTvCoreService {
                                domain: "TV Setup Wizard".to_string(),
                            },
                            explanation: "Protected Android TV / Google TV Setup Wizard service."
                                .to_string(),
                        });
                        continue;
                    }
                }
            }

            // Determine effective action, applying Disable-before-Uninstall policy for system apps.
            let mut effective_action = item.action;
            let is_system_origin = matches!(
                live_pkg.origin,
                PackageOrigin::System | PackageOrigin::UpdatedSystem
            );

            if is_system_origin
                && matches!(item.action, PackageAction::UninstallForUser { .. })
                && supports_disable
            {
                match request.mode {
                    SafetyMode::Safe => {
                        if request.downgrade_system_uninstall_to_disable
                            && live_pkg.state == PackageInstallState::Enabled
                        {
                            effective_action = PackageAction::Disable;
                            warnings.push(SafetyWarning::DowngradedToDisable {
                                package_id: item.package_id.clone(),
                                reason: "Safe Mode prioritizes Disable before Uninstall for system packages (instant revert, preserves app state).".to_string(),
                            });
                        } else {
                            blocked.push(BlockedItem {
                                package_id: item.package_id.clone(),
                                requested_action: item.action,
                                reason: BlockReason::SafeModeSystemUninstallBlocked,
                                explanation: "Direct uninstall of system packages is restricted in Safe Mode. Use Disable or enable Expert Mode with explicit confirmation.".to_string(),
                            });
                            continue;
                        }
                    }
                    SafetyMode::Expert => {
                        requires_expert_ack = true;
                        requires_system_uninstall_ack = true;
                    }
                }
            }

            // Validate state transition legality against live package state.
            if let Some(transition_block) =
                validate_state_transition(live_pkg, effective_action, supports_disable)
            {
                blocked.push(BlockedItem {
                    package_id: item.package_id.clone(),
                    requested_action: item.action,
                    reason: transition_block.0,
                    explanation: transition_block.1,
                });
                continue;
            }

            // Determine reversibility & required warnings/acknowledgments.
            let reversibility = match (live_pkg.origin, effective_action) {
                (_, PackageAction::Disable | PackageAction::Enable) => {
                    Reversibility::ReversibleViaEnable
                }
                (
                    PackageOrigin::System | PackageOrigin::UpdatedSystem,
                    PackageAction::UninstallForUser { .. } | PackageAction::RestoreExisting,
                ) => Reversibility::ReversibleViaInstallExisting,
                (
                    PackageOrigin::System | PackageOrigin::UpdatedSystem,
                    PackageAction::UninstallSystemUpdate,
                ) => Reversibility::ReversibleViaReupdate,
                (PackageOrigin::User, PackageAction::UninstallForUser { keep_data }) => {
                    requires_user_data_loss_ack = true;
                    warnings.push(SafetyWarning::IrreversibleUserDataLoss {
                        package_id: item.package_id.clone(),
                        keep_data,
                    });
                    Reversibility::IrreversibleUserDataLoss
                }
                (PackageOrigin::User, _) => Reversibility::ReversibleViaEnable,
            };

            if live_pkg.origin == PackageOrigin::UpdatedSystem
                && matches!(effective_action, PackageAction::UninstallForUser { .. })
            {
                warnings.push(SafetyWarning::UpdatedSystemRequiresTwoSteps {
                    package_id: item.package_id.clone(),
                });
            }

            if effective_action.is_destructive() {
                if dynamic.default_dialers.contains(&item.package_id) {
                    warnings.push(SafetyWarning::DefaultRoleAffected {
                        package_id: item.package_id.clone(),
                        role: "DIALER".to_string(),
                    });
                }
                if dynamic.default_sms_apps.contains(&item.package_id) {
                    warnings.push(SafetyWarning::DefaultRoleAffected {
                        package_id: item.package_id.clone(),
                        role: "SMS".to_string(),
                    });
                }
                if dynamic.accessibility_packages.contains(&item.package_id) {
                    warnings.push(SafetyWarning::AccessibilityServiceAffected {
                        package_id: item.package_id.clone(),
                    });
                }
                if !item.known_needed_by.is_empty() {
                    // Never auto-remove dependent packages; warn only!
                    warnings.push(SafetyWarning::DependencyNotice {
                        package_id: item.package_id.clone(),
                        needed_by: item.known_needed_by.clone(),
                    });
                }

                // Update remaining pools for subsequent items in the same batch!
                remaining_launchers.remove(&item.package_id);
                remaining_imes.remove(&item.package_id);
                remaining_webviews.remove(&item.package_id);
            }

            steps.push(ValidatedStep {
                package_id: item.package_id.clone(),
                origin: live_pkg.origin,
                expected_before_state: live_pkg.state,
                requested_action: item.action,
                effective_action,
                expected_after_state: effective_action.expected_target_state(),
                reversibility,
            });
        }

        Ok(ValidatedExecutionPlan {
            plan_id: Uuid::new_v4().to_string(),
            target: request.target.clone(),
            device_model: device.display_name.clone(),
            device_sdk: device.sdk_int,
            rom_family: device.rom_family,
            is_tv_environment: device.is_tv_environment(),
            mode: request.mode,
            created_at: now,
            max_age_secs: request
                .max_plan_age_secs
                .unwrap_or(DEFAULT_MAX_PLAN_AGE_SECS)
                .max(1),
            steps,
            blocked,
            warnings,
            requires_expert_ack,
            requires_user_data_loss_ack,
            requires_system_uninstall_ack,
            dynamic_snapshot: dynamic.clone(),
        })
    }
}

fn validate_state_transition(
    pkg: &ScannedPackage,
    action: PackageAction,
    supports_disable: bool,
) -> Option<(BlockReason, String)> {
    match action {
        PackageAction::Disable => {
            if !supports_disable {
                return Some((
                    BlockReason::InvalidStateTransition {
                        detail: "Android SDK < 23 does not support pm disable-user without root."
                            .to_string(),
                    },
                    "Device Android SDK does not support rootless disable-user.".to_string(),
                ));
            }
            if pkg.state == PackageInstallState::Disabled {
                return Some((
                    BlockReason::NoOpAlreadyInTargetState,
                    "Package is already disabled.".to_string(),
                ));
            }
            if pkg.state == PackageInstallState::UninstalledForUser {
                return Some((
                    BlockReason::InvalidStateTransition {
                        detail: "Cannot disable a package that is uninstalled for this user."
                            .to_string(),
                    },
                    "Package is already uninstalled for this user.".to_string(),
                ));
            }
            None
        }
        PackageAction::Enable => {
            if pkg.state == PackageInstallState::Enabled {
                return Some((
                    BlockReason::NoOpAlreadyInTargetState,
                    "Package is already enabled.".to_string(),
                ));
            }
            if pkg.state == PackageInstallState::UninstalledForUser {
                return Some((
                    BlockReason::InvalidStateTransition {
                        detail: "Package is uninstalled for this user; use RestoreExisting instead of Enable.".to_string(),
                    },
                    "Use RestoreExisting to restore an uninstalled system package.".to_string(),
                ));
            }
            None
        }
        PackageAction::UninstallForUser { .. } => {
            if pkg.state == PackageInstallState::UninstalledForUser {
                return Some((
                    BlockReason::NoOpAlreadyInTargetState,
                    "Package is already uninstalled for this user.".to_string(),
                ));
            }
            None
        }
        PackageAction::RestoreExisting => {
            if pkg.origin == PackageOrigin::User {
                return Some((
                    BlockReason::InvalidStateTransition {
                        detail: "User-installed apps cannot be restored via install-existing once uninstalled.".to_string(),
                    },
                    "install-existing only applies to packages present in the system image."
                        .to_string(),
                ));
            }
            if pkg.state == PackageInstallState::Enabled {
                return Some((
                    BlockReason::NoOpAlreadyInTargetState,
                    "Package is already installed and enabled.".to_string(),
                ));
            }
            None
        }
        PackageAction::UninstallSystemUpdate => {
            if pkg.origin != PackageOrigin::UpdatedSystem {
                return Some((
                    BlockReason::InvalidStateTransition {
                        detail: "Package is not an UpdatedSystem app.".to_string(),
                    },
                    "Only UpdatedSystem packages have a removable system update.".to_string(),
                ));
            }
            None
        }
    }
}
