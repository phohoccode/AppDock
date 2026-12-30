//! Read-only Android device fingerprinting, multi-user discovery, package scanning,
//! 5-state classification, and `dumpsys package` inspection for AppDock.
//!
//! **Phase 1 strict invariant**: This crate exposes ZERO package mutation operations
//! (no disable, enable, uninstall, restore, or clear-data execution). All mutation
//! commands will be introduced in Phase 2 exclusively behind `SafetyEngine` and
//! `ValidatedExecutionPlan`.

pub mod details;
pub mod device;
pub mod error;
pub mod metadata;
pub mod package_id;
pub mod scanner;
pub mod system_tools;
pub mod user;

pub use details::{
    AppOpEntry, PackageDetails, RuntimePermissionState, StandbyBucket, inspect_package_details,
    is_deep_sleeping_in_dumpsys, parse_appops_output, parse_dumpsys_package, parse_standby_bucket,
};
pub use device::{
    DeviceCapabilities, DeviceFingerprint, DeviceFormFactor, LogicalDevice, RomFamily,
    deduplicate_devices, probe_device_fingerprint,
};
pub use error::{AndroidError, AndroidResult};
pub use metadata::{
    DeviceRiskSignals, PackageStorageBytes, StorageOverview, parse_device_risk_signals,
    parse_diskstats, probe_device_risk_signals, probe_storage_overview,
};
pub use package_id::PackageId;
pub use scanner::{
    PackageInstallState, PackageListMembership, PackageOrigin, PackageScanReport,
    PackageStateCounts, ScannedPackage, classify_package, scan_packages_for_user,
};
pub use system_tools::{
    DeviceHealthSnapshot, ForegroundOverlayReport, OverlayWindowEntry, RunningProcessRam,
    capture_device_screenshot, parse_device_health_output, parse_foreground_and_overlays,
    parse_meminfo_processes, parse_running_services_output, probe_device_health,
    probe_live_foreground_and_overlays, probe_running_ram_processes, probe_running_services,
    read_package_logcat,
};
pub use user::{AndroidUser, UserDiscoveryReport, UserProfileKind, discover_users, parse_users};
