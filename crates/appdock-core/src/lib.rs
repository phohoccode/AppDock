//! Core execution orchestration for AppDock:
//! - [`DryRunPlanner`]: Zero-mutation dry-run planning backed by [`appdock_safety::SafetyEngine`]
//! - [`BatchExecutor`]: Sealed-plan execution with TOCTOU protection, write-ahead SQLite WAL
//!   journaling, no-retry on unknown outcomes, post-condition verification, and cancellation
//! - [`SnapshotEngine`]: Package state snapshot capture & live diffing (distinct from app data backup)
//! - [`RecoveryEngine`]: Live-device reconciliation for crash/disconnect-interrupted operations

pub mod commands;
pub mod error;
pub mod executor;
pub mod planner;
pub mod recovery;
pub mod snapshot;

pub use commands::{
    SinglePackageLiveState, build_action_commands, classify_oem_command_error,
    verify_device_physical_serial, verify_single_package_state,
};
pub use error::{CoreError, CoreResult};
pub use executor::{
    BatchExecutionReport, BatchExecutor, DeviceLockRegistry, ExecutionOptions,
    StepExecutionOutcome, StepExecutionRecord,
};
pub use planner::{DryRunOutput, DryRunPlanner, DryRunReport, DryRunStepPreview};
pub use recovery::{
    ReconciledItemOutcome, ReconciledItemReport, ReconciliationReport, RecoveryEngine,
    UndoPlanProposal,
};
pub use snapshot::{SnapshotDiff, SnapshotEngine, SnapshotStateChange, UnrestorableUserApp};
