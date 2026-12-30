//! Core execution orchestration for AppDock:
//! - [`DryRunPlanner`]: Zero-mutation dry-run planning backed by [`appdock_safety::SafetyEngine`]
//! - [`BatchExecutor`]: Sealed-plan execution with TOCTOU protection, write-ahead SQLite WAL
//!   journaling, no-retry on unknown outcomes, post-condition verification, and cancellation
//! - [`SnapshotEngine`]: Package state snapshot capture & live diffing (distinct from app data backup)
//! - [`RecoveryEngine`]: Live-device reconciliation for crash/disconnect-interrupted operations

pub mod apk_export;
pub mod apk_install;
pub mod apk_label;
pub mod app_update;
pub mod commands;
pub mod controls;
pub mod culprit_bisect;
pub mod curated_profiles;
pub mod dependency;
pub mod dex_helper;
pub mod error;
pub mod executor;
pub mod health_check;
pub mod icons;
pub mod multi_profile;
pub mod oem_assistant;
pub mod ota_guard;
pub mod planner;
pub mod profile;
pub mod recovery;
pub mod risk;
pub mod snapshot;
pub mod tame;
pub mod tv_wizard;

pub use apk_export::{ApkExportFormat, ApkExportReport, ApkExporter, ExportedApkFile};
pub use apk_install::{
    ApkInspectInfo, ApkInstallOptions, ApkInstallOutcome, ApkInstallReport, ApkInstaller,
    StagedInstallBundle, ValidatedApkSplit,
};
pub use apk_label::{
    APK_LABEL_PARSER_VERSION, MAX_ADAPTIVE_XML_BYTES, MAX_ARSC_BYTES, MAX_MANIFEST_BYTES,
    ManifestLabel, ManifestPackageInfo, extract_app_icon_candidates_from_bytes,
    extract_app_label_from_bytes, extract_manifest_package_info_from_archive,
    parse_manifest_label_ref, parse_manifest_package_info_from_bytes,
    resolve_adaptive_icon_rasters_from_bytes,
};
pub use app_update::{
    APPDOCK_RELEASES_API_URL, APPDOCK_RELEASES_PAGE_URL, UpdateCheckResult, evaluate_release_json,
    parse_release_response_bytes, parse_semver_triplet,
};
pub use commands::{
    SinglePackageLiveState, build_action_commands, classify_oem_command_error, force_stop_package,
    launch_package, verify_device_physical_serial, verify_single_package_state,
};
pub use controls::{
    build_control_commands, build_control_preview, build_tweak_preview, execute_control_plan,
    execute_tweak_plan, open_app_info_settings, recommended_control_timeout,
};
pub use culprit_bisect::{
    BisectCandidateAction, BisectSessionState, BisectSessionStatus, BisectStepRecord,
    BisectVerdict, advance_bisect_session, cancel_bisect_session, continue_bisect_multi_culprit,
    list_bisect_sessions_for_device, load_bisect_session, resume_bisect_session,
    start_bisect_session,
};
pub use curated_profiles::{
    CuratedProfileSummary, list_curated_profiles, resolve_curated_profile_candidates,
};
pub use dependency::{
    CatalogDependencyHint, DependencyConfidence, DependencyDirection, DependencyEdge,
    PackageDependencyReport, analyze_package_dependencies, enrich_plan_requests_with_dependencies,
};
pub use dex_helper::{
    DEX_HELPER_ENTRY_CLASS, DEX_HELPER_MAX_RESPONSE_BYTES, DEX_HELPER_PROTOCOL_VERSION,
    DEX_HELPER_REMOTE_PATH, DexHelperCapability, DexHelperItem, DexHelperResponse,
    VerifiedDexArtifact, detect_dex_helper_capability, invoke_dex_helper_batch,
    load_verified_dex_artifact, parse_dex_helper_response,
};
pub use error::{CoreError, CoreResult};
pub use executor::{
    BatchExecutionReport, BatchExecutor, BatchProgressUpdate, BatchStepPhase, DeviceLockRegistry,
    ExecutionOptions, StepExecutionOutcome, StepExecutionRecord,
};
pub use health_check::{
    HealthCheckItem, HealthCheckStatus, PostDebloatHealthReport, run_post_debloat_health_check,
};
pub use icons::{
    AUTO_ICON_MAX_APK_USB_BYTES, AUTO_ICON_MAX_APK_WIFI_BYTES, DecodedAppIcon, ExtractedApkVisuals,
    ICON_CACHE_MAX_BYTES, ICON_CACHE_MAX_ENTRIES, ICON_NORMALIZED_PX, MANUAL_ICON_MAX_APK_BYTES,
    MAX_SINGLE_ICON_BYTES, compute_icon_cache_key, compute_icon_cache_key_scoped,
    compute_label_cache_key_scoped, decode_and_normalize_icon_bytes,
    extract_icon_and_label_from_apk_file, extract_icon_from_apk_file,
    extract_icon_from_split_apk_file, load_cached_app_label, load_cached_icon_png,
    load_cached_icon_png_bytes, verify_cached_icon_png_file,
};
pub use multi_profile::{
    DualAppSharedWarning, MultiProfileAuditReport, MultiProfileGhostFinding, ProfileAuditSummary,
    run_multi_profile_audit,
};
pub use oem_assistant::{AdvisorySeverity, OemAdvisory, OemAssistantReport, build_oem_advisories};
pub use ota_guard::{
    OtaDriftItem, PRE_OTA_SNAPSHOT_PREFIX, PostOtaReapplyProposal, PreOtaRestoreMode,
    build_post_ota_reapply_requests, build_pre_ota_restore_requests, detect_ota_drift,
};
pub use planner::{DryRunOutput, DryRunPlanner, DryRunReport, DryRunStepPreview};
pub use profile::{
    DebloatProfile, ProfileEngine, ProfileEntry, ProfileEvaluation, ProfilePortabilityWarning,
};
pub use recovery::{
    EmergencyRecoveryScripts, ReconciledItemOutcome, ReconciledItemReport, ReconciliationReport,
    RecoveryEngine, UndoPlanProposal, WrittenRecoveryScripts,
};
pub use risk::{AppRiskReport, RiskFinding, RiskLevel, analyze_app_risk};
pub use snapshot::{SnapshotDiff, SnapshotEngine, SnapshotStateChange, UnrestorableUserApp};
pub use tame::{
    TameExecutionReport, TameStepFailure, UntameExternalDrift, UntameReport,
    apply_tame_for_package, untame_package,
};
pub use tv_wizard::{TvLauncherCandidate, TvLauncherWizardReport, inspect_tv_launcher_wizard};
