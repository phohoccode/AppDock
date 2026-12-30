//! Sealed execution plan types enforcing compile-time safety gating.
//!
//! [`ValidatedExecutionPlan`] has NO public constructor and does NOT implement
//! `Deserialize` or `Default`, ensuring that GUI, CLI, or other crates cannot
//! forge or bypass [`crate::SafetyEngine::validate_plan`].

use crate::error::{SafetyError, SafetyResult};
use crate::probes::DynamicProtectionSnapshot;
use appdock_android::{PackageId, PackageInstallState, PackageOrigin, RomFamily};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

/// Default freshness window for a Dry-Run execution plan (5 minutes).
pub const DEFAULT_MAX_PLAN_AGE_SECS: i64 = 300;

/// Strict target binding attached to every plan and journal operation.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct OperationTarget {
    /// Immutable hardware serial (`ro.serialno` / `ro.boot.serialno`).
    pub physical_serial: String,
    /// Active ADB transport serial (`R58M...`, `192.168.x.y:5555`, or TLS serial).
    pub transport_serial: String,
    /// Monotonic session generation incremented on every disconnect/reconnect so stale
    /// plans from a previous connection cannot execute after a reconnect.
    pub session_generation: u64,
    /// Explicit Android user/profile ID (never hardcoded to 0).
    pub user_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SafetyMode {
    /// Default conservative mode: prioritizes Disable before Uninstall for system apps
    /// and restricts risky operations.
    Safe,
    /// Technician mode: allows direct UninstallForUser on non-protected system apps with
    /// explicit acknowledgment, but CANNOT bypass Hard Blocklist or Dynamic Protections.
    Expert,
}

/// Supported package state mutation actions (Phase 2 scope).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PackageAction {
    Disable,
    Enable,
    UninstallForUser { keep_data: bool },
    RestoreExisting,
    UninstallSystemUpdate,
}

impl PackageAction {
    pub const fn as_label(self) -> &'static str {
        match self {
            Self::Disable => "Disable",
            Self::Enable => "Enable",
            Self::UninstallForUser { keep_data: true } => "UninstallForUser(keep_data)",
            Self::UninstallForUser { keep_data: false } => "UninstallForUser",
            Self::RestoreExisting => "RestoreExisting",
            Self::UninstallSystemUpdate => "UninstallSystemUpdate",
        }
    }

    pub const fn is_destructive(self) -> bool {
        matches!(
            self,
            Self::Disable | Self::UninstallForUser { .. } | Self::UninstallSystemUpdate
        )
    }

    pub const fn expected_target_state(self) -> PackageInstallState {
        match self {
            Self::Disable => PackageInstallState::Disabled,
            Self::Enable | Self::RestoreExisting | Self::UninstallSystemUpdate => {
                PackageInstallState::Enabled
            }
            Self::UninstallForUser { .. } => PackageInstallState::UninstalledForUser,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reversibility {
    /// Reversible via `pm enable --user <U>`.
    ReversibleViaEnable,
    /// Reversible via `cmd package install-existing --user <U>` (APK remains in system image).
    ReversibleViaInstallExisting,
    /// Factory version remains on device; Play Store / APK update can be reinstalled.
    ReversibleViaReupdate,
    /// User-installed app: uninstall removes APK and user data permanently (Snapshot CANNOT restore).
    IrreversibleUserDataLoss,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlockReason {
    HardBlocklist { reason: String },
    DynamicActiveLauncher,
    DynamicLastRemainingLauncher,
    DynamicActiveIme,
    DynamicLastRemainingIme,
    DynamicActiveWebView,
    DynamicLastRemainingWebView,
    DynamicMdmOwner,
    DynamicActiveSettings,
    DynamicTvCoreService { domain: String },
    ProbeFailedClosed { unverified_domains: Vec<String> },
    SafeModeSystemUninstallBlocked,
    NoOpAlreadyInTargetState,
    InvalidStateTransition { detail: String },
    PackageNotFoundOnDevice,
    DuplicatePackageInRequest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockedItem {
    pub package_id: PackageId,
    pub requested_action: PackageAction,
    pub reason: BlockReason,
    pub explanation: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SafetyWarning {
    DowngradedToDisable {
        package_id: PackageId,
        reason: String,
    },
    IrreversibleUserDataLoss {
        package_id: PackageId,
        keep_data: bool,
    },
    DefaultRoleAffected {
        package_id: PackageId,
        role: String,
    },
    AccessibilityServiceAffected {
        package_id: PackageId,
    },
    UpdatedSystemRequiresTwoSteps {
        package_id: PackageId,
    },
    DependencyNotice {
        package_id: PackageId,
        needed_by: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidatedStep {
    pub package_id: PackageId,
    pub origin: PackageOrigin,
    pub expected_before_state: PackageInstallState,
    pub requested_action: PackageAction,
    pub effective_action: PackageAction,
    pub expected_after_state: PackageInstallState,
    pub reversibility: Reversibility,
}

/// Explicit confirmations required from the user before `BatchExecutor` executes risky plans.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserAcknowledgments {
    pub expert_mode_acknowledged: bool,
    pub user_data_loss_acknowledged: bool,
    pub system_uninstall_acknowledged: bool,
}

/// Sealed execution plan that can ONLY be constructed by [`crate::SafetyEngine::validate_plan`].
///
/// Deliberately omits `Deserialize`, `Default`, and public field visibility so no caller
/// can construct or alter a plan outside the Safety Engine.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub struct ValidatedExecutionPlan {
    pub(crate) plan_id: String,
    pub(crate) target: OperationTarget,
    pub(crate) device_model: String,
    pub(crate) device_sdk: u32,
    pub(crate) rom_family: RomFamily,
    pub(crate) is_tv_environment: bool,
    pub(crate) mode: SafetyMode,
    pub(crate) created_at: Timestamp,
    pub(crate) max_age_secs: i64,
    pub(crate) steps: Vec<ValidatedStep>,
    pub(crate) blocked: Vec<BlockedItem>,
    pub(crate) warnings: Vec<SafetyWarning>,
    pub(crate) requires_expert_ack: bool,
    pub(crate) requires_user_data_loss_ack: bool,
    pub(crate) requires_system_uninstall_ack: bool,
    pub(crate) dynamic_snapshot: DynamicProtectionSnapshot,
}

impl ValidatedExecutionPlan {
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

    pub fn is_tv_environment(&self) -> bool {
        self.is_tv_environment
    }

    pub fn mode(&self) -> SafetyMode {
        self.mode
    }

    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }

    pub fn max_age_secs(&self) -> i64 {
        self.max_age_secs
    }

    pub fn steps(&self) -> &[ValidatedStep] {
        &self.steps
    }

    pub fn blocked(&self) -> &[BlockedItem] {
        &self.blocked
    }

    pub fn warnings(&self) -> &[SafetyWarning] {
        &self.warnings
    }

    pub fn requires_expert_ack(&self) -> bool {
        self.requires_expert_ack
    }

    pub fn requires_user_data_loss_ack(&self) -> bool {
        self.requires_user_data_loss_ack
    }

    pub fn requires_system_uninstall_ack(&self) -> bool {
        self.requires_system_uninstall_ack
    }

    pub fn dynamic_snapshot(&self) -> &DynamicProtectionSnapshot {
        &self.dynamic_snapshot
    }

    /// Checks whether this plan has expired relative to `now` (prevents stale plan execution).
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

    /// Verifies that all required user confirmations have been explicitly granted.
    pub fn check_acknowledgments(&self, ack: &UserAcknowledgments) -> SafetyResult<()> {
        if self.requires_expert_ack && !ack.expert_mode_acknowledged {
            return Err(SafetyError::MissingAcknowledgment {
                requirement: "Expert Mode confirmation".to_string(),
            });
        }
        if self.requires_user_data_loss_ack && !ack.user_data_loss_acknowledged {
            return Err(SafetyError::MissingAcknowledgment {
                requirement:
                    "Irreversible User App data loss warning (Package State Snapshot cannot restore user app data)"
                        .to_string(),
            });
        }
        if self.requires_system_uninstall_ack && !ack.system_uninstall_acknowledged {
            return Err(SafetyError::MissingAcknowledgment {
                requirement: "Direct system package uninstall confirmation".to_string(),
            });
        }
        Ok(())
    }
}
