//! Core execution orchestration for AppDock:
//! - [`DryRunPlanner`]: Zero-mutation dry-run planning backed by [`appdock_safety::SafetyEngine`]
//! - [`BatchExecutor`]: Sealed-plan execution with TOCTOU protection, write-ahead SQLite WAL
//!   journaling, no-retry on unknown outcomes, post-condition verification, and cancellation
//! - [`SnapshotEngine`]: Package state snapshot capture & live diffing (distinct from app data backup)
//! - [`RecoveryEngine`]: Live-device reconciliation for crash/disconnect-interrupted operations

pub mod apk_export;
pub mod apk_install;
pub mod commands;
pub mod error;
pub mod executor;
pub mod planner;
pub mod profile;
pub mod recovery;
pub mod snapshot;

pub use apk_export::{ApkExportFormat, ApkExportReport, ApkExporter, ExportedApkFile};
pub use apk_install::{
    ApkInstallOptions, ApkInstallOutcome, ApkInstallReport, ApkInstaller, StagedInstallBundle,
    ValidatedApkSplit,
};
pub use commands::{
    SinglePackageLiveState, build_action_commands, classify_oem_command_error, force_stop_package,
    launch_package, verify_device_physical_serial, verify_single_package_state,
};
pub use error::{CoreError, CoreResult};
pub use executor::{
    BatchExecutionReport, BatchExecutor, BatchProgressUpdate, BatchStepPhase, DeviceLockRegistry,
    ExecutionOptions, StepExecutionOutcome, StepExecutionRecord,
};
pub use planner::{DryRunOutput, DryRunPlanner, DryRunReport, DryRunStepPreview};
pub use profile::{
    DebloatProfile, ProfileEngine, ProfileEntry, ProfileEvaluation, ProfilePortabilityWarning,
};
pub use recovery::{
    EmergencyRecoveryScripts, ReconciledItemOutcome, ReconciledItemReport, ReconciliationReport,
    RecoveryEngine, UndoPlanProposal, WrittenRecoveryScripts,
};
pub use snapshot::{SnapshotDiff, SnapshotEngine, SnapshotStateChange, UnrestorableUserApp};
