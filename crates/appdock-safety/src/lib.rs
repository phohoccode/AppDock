//! Mandatory Safety Engine for AppDock.
//!
//! Enforces compile-time and runtime safety invariants:
//! - Immutable Hard Blocklist (cannot be bypassed by Expert Mode, GUI, or CLI)
//! - Dynamic live-device protection probes (Launcher, IME, WebView provider, Device/Profile Owner)
//! - Fail-closed behavior when mandatory protection probes cannot be verified
//! - Strict target binding `(physical_serial, transport_serial, session_generation, user_id)`
//! - Disable-before-uninstall policy for system packages
//! - Explicit acknowledgment gates for Expert actions and irreversible User-app uninstall
//! - Sealed [`ValidatedExecutionPlan`] that can ONLY be created by [`SafetyEngine::validate_plan`]

pub mod blocklist;
pub mod controls;
pub mod engine;
pub mod error;
pub mod plan;
pub mod probes;
pub mod tweaks;

pub use blocklist::{hard_block_reason, hard_block_reason_for_device};
pub use controls::{
    AppOpMode, ControlAcknowledgments, ControlAction, ControlPlanPreview, ManagedAppOp,
    TameCapabilities, TameLevel, TamePlanProposal, ValidatedControlPlan,
    build_tame_action_sequence, inspect_tame_capabilities, tame_protection_reason,
    validate_control_plan, validate_permission_name,
};
pub use engine::{PlanItemRequest, PlanRequest, SafetyEngine};
pub use error::{SafetyError, SafetyResult};
pub use plan::{
    BlockReason, BlockedItem, OperationTarget, PackageAction, Reversibility, SafetyMode,
    SafetyWarning, UserAcknowledgments, ValidatedExecutionPlan, ValidatedStep,
};
pub use probes::{
    DynamicProtectionSnapshot, ProbeHealth, parse_dynamic_protection_probe,
    parse_dynamic_protection_probe_with_options, probe_dynamic_protections,
    probe_dynamic_protections_for_device,
};
pub use tweaks::{
    MAX_SAFE_DPI, MIN_SAFE_DPI, PrivateDnsMode, RebootTarget, SystemTweakAction, TweakPlanPreview,
    ValidatedTweakPlan, build_tweak_commands, validate_dns_hostname, validate_tweak_plan,
};
