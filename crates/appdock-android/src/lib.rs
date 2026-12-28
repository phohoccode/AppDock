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
pub mod package_id;
pub mod scanner;
pub mod user;

pub use details::{PackageDetails, inspect_package_details, parse_dumpsys_package};
pub use device::{
    DeviceFingerprint, LogicalDevice, RomFamily, deduplicate_devices, probe_device_fingerprint,
};
pub use error::{AndroidError, AndroidResult};
pub use package_id::PackageId;
pub use scanner::{
    PackageInstallState, PackageListMembership, PackageOrigin, PackageScanReport,
    PackageStateCounts, ScannedPackage, classify_package, scan_packages_for_user,
};
pub use user::{AndroidUser, UserDiscoveryReport, UserProfileKind, discover_users, parse_users};
