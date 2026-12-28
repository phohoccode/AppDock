//! Portable Debloat Profiles (`.appdock-profile.json`) with strict device-revalidation.
//!
//! Safety guarantees:
//! - A Debloat Profile is NEVER trusted blindly or executed directly.
//! - Every imported profile is strictly validated (size cap, schema_version, `PackageId::parse`).
//! - Applying a profile on a target device compares OEM, ROM family, and Android SDK version,
//!   surfaces explicit portability warnings, filters to packages present on the target user,
//!   and produces `Vec<PlanItemRequest>` that MUST pass through [`crate::DryRunPlanner`] and
//!   [`appdock_safety::SafetyEngine`] to produce a sealed `ValidatedExecutionPlan`.

use crate::error::{CoreError, CoreResult};
use appdock_android::{
    DeviceFingerprint, PackageId, PackageInstallState, PackageOrigin, RomFamily, ScannedPackage,
};
use appdock_safety::{PackageAction, PlanItemRequest};
use appdock_store::{MAX_JSON_IMPORT_BYTES, atomic_write_file, read_bounded_json};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use uuid::Uuid;

pub const PROFILE_SCHEMA_VERSION: u32 = 1;
pub const MAX_PROFILE_ENTRIES: usize = 2_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileEntry {
    pub package_id: String,
    pub action: PackageAction,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebloatProfile {
    pub schema_version: u32,
    pub profile_id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub created_at: String,
    pub source_oem: String,
    pub source_rom_family: RomFamily,
    pub source_sdk_int: u32,
    pub source_device_model: String,
    pub entries: Vec<ProfileEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfilePortabilityWarning {
    pub code: String,
    pub message_en: String,
    pub message_vi: String,
}

/// Evaluation of a [`DebloatProfile`] against a live `(target_device, live_packages)` snapshot.
/// Caller MUST pass `plan_requests` through [`crate::DryRunPlanner::build_plan`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileEvaluation {
    pub profile_name: String,
    pub portability_warnings: Vec<ProfilePortabilityWarning>,
    pub plan_requests: Vec<PlanItemRequest>,
    pub already_satisfied: Vec<String>,
    pub not_installed_on_target: Vec<String>,
    pub skipped_incompatible_entries: Vec<String>,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct ProfileEngine;

impl ProfileEngine {
    /// Creates a new portable [`DebloatProfile`] from a set of package entries on `source_device`.
    pub fn build_profile(
        name: impl Into<String>,
        description: impl Into<String>,
        source_device: &DeviceFingerprint,
        entries: Vec<ProfileEntry>,
    ) -> CoreResult<DebloatProfile> {
        let profile = DebloatProfile {
            schema_version: PROFILE_SCHEMA_VERSION,
            profile_id: Uuid::new_v4().to_string(),
            name: name.into(),
            description: description.into(),
            created_at: Timestamp::now().to_string(),
            source_oem: source_device.manufacturer.clone(),
            source_rom_family: source_device.rom_family,
            source_sdk_int: source_device.sdk_int,
            source_device_model: source_device.display_name.clone(),
            entries,
        };
        Self::validate_profile(&profile)?;
        Ok(profile)
    }

    /// Exports a profile containing currently Disabled or UninstalledForUser system packages
    /// on `source_device` (or a specific list of selected package IDs with an action).
    pub fn export_from_device_packages(
        name: impl Into<String>,
        description: impl Into<String>,
        source_device: &DeviceFingerprint,
        packages: &[ScannedPackage],
        selected_only: Option<&BTreeSet<PackageId>>,
        default_action_for_selected: PackageAction,
    ) -> CoreResult<DebloatProfile> {
        let mut entries = Vec::new();
        for pkg in packages {
            if let Some(sel) = selected_only {
                if !sel.contains(&pkg.package_id) {
                    continue;
                }
                entries.push(ProfileEntry {
                    package_id: pkg.package_id.to_string(),
                    action: default_action_for_selected,
                    note: String::new(),
                });
            } else {
                // Export currently debloated (Disabled or UninstalledForUser) packages on this user.
                match pkg.state {
                    PackageInstallState::Disabled => entries.push(ProfileEntry {
                        package_id: pkg.package_id.to_string(),
                        action: PackageAction::Disable,
                        note: "Exported from Disabled state".into(),
                    }),
                    PackageInstallState::UninstalledForUser
                        if pkg.origin != PackageOrigin::User =>
                    {
                        entries.push(ProfileEntry {
                            package_id: pkg.package_id.to_string(),
                            action: PackageAction::UninstallForUser { keep_data: false },
                            note: "Exported from UninstalledForUser system state".into(),
                        });
                    }
                    _ => {}
                }
            }
        }
        Self::build_profile(name, description, source_device, entries)
    }

    /// Validates a profile's schema, bounds, and every `PackageId` (prevents command injection).
    pub fn validate_profile(profile: &DebloatProfile) -> CoreResult<()> {
        if profile.schema_version != PROFILE_SCHEMA_VERSION {
            return Err(CoreError::ProfileError(format!(
                "Unsupported profile schema_version {} (expected {PROFILE_SCHEMA_VERSION}).",
                profile.schema_version
            )));
        }
        if profile.name.trim().is_empty() {
            return Err(CoreError::ProfileError(
                "Profile name must not be empty.".into(),
            ));
        }
        if profile.entries.len() > MAX_PROFILE_ENTRIES {
            return Err(CoreError::ProfileError(format!(
                "Profile contains {} entries, exceeding limit ({MAX_PROFILE_ENTRIES}).",
                profile.entries.len()
            )));
        }
        let mut seen = BTreeSet::new();
        for entry in &profile.entries {
            let pid = PackageId::parse(&entry.package_id).map_err(|e| {
                CoreError::ProfileError(format!(
                    "Invalid package_id '{}' in profile: {e}",
                    entry.package_id
                ))
            })?;
            if !seen.insert(pid) {
                return Err(CoreError::ProfileError(format!(
                    "Duplicate package_id '{}' in profile.",
                    entry.package_id
                )));
            }
        }
        Ok(())
    }

    /// Loads and validates a `.appdock-profile.json` file with strict size limits.
    pub fn load_from_file(path: &Path) -> CoreResult<DebloatProfile> {
        let profile: DebloatProfile = read_bounded_json(path, MAX_JSON_IMPORT_BYTES)?;
        Self::validate_profile(&profile)?;
        Ok(profile)
    }

    /// Saves a validated profile atomically using temp-file + rename.
    pub fn save_to_file(path: &Path, profile: &DebloatProfile) -> CoreResult<()> {
        Self::validate_profile(profile)?;
        let bytes = serde_json::to_vec_pretty(profile)
            .map_err(|e| CoreError::ProfileError(format!("Failed to serialize profile: {e}")))?;
        atomic_write_file(path, &bytes)?;
        Ok(())
    }

    /// Evaluates `profile` against `target_device` and its live `live_packages`, generating
    /// cross-device portability warnings and unvalidated [`PlanItemRequest`]s that MUST still
    /// be passed through [`crate::DryRunPlanner`] and [`appdock_safety::SafetyEngine`].
    pub fn evaluate_for_device(
        profile: &DebloatProfile,
        target_device: &DeviceFingerprint,
        live_packages: &[ScannedPackage],
    ) -> CoreResult<ProfileEvaluation> {
        Self::validate_profile(profile)?;

        let mut warnings = Vec::new();
        if !profile.source_oem.is_empty()
            && !profile
                .source_oem
                .eq_ignore_ascii_case(&target_device.manufacturer)
        {
            warnings.push(ProfilePortabilityWarning {
                code: "OEM_MISMATCH".into(),
                message_en: format!(
                    "Profile was created on OEM '{}' ({}), but target device is '{}' ({}). All packages will be re-validated by Safety Engine.",
                    profile.source_oem,
                    profile.source_device_model,
                    target_device.manufacturer,
                    target_device.display_name
                ),
                message_vi: format!(
                    "Cấu hình tạo từ hãng '{}' ({}), trong khi máy đích là '{}' ({}). Mọi gói sẽ được Safety Engine kiểm tra lại.",
                    profile.source_oem,
                    profile.source_device_model,
                    target_device.manufacturer,
                    target_device.display_name
                ),
            });
        }
        if profile.source_rom_family != target_device.rom_family {
            warnings.push(ProfilePortabilityWarning {
                code: "ROM_FAMILY_MISMATCH".into(),
                message_en: format!(
                    "ROM family differs: profile={:?}, target={:?}. OEM-critical packages differ across ROMs.",
                    profile.source_rom_family, target_device.rom_family
                ),
                message_vi: format!(
                    "Khác họ ROM: cấu hình={:?}, máy đích={:?}. Gói hệ thống cốt lõi khác nhau giữa các ROM.",
                    profile.source_rom_family, target_device.rom_family
                ),
            });
        }
        if profile.source_sdk_int > 0
            && target_device.sdk_int > 0
            && profile.source_sdk_int != target_device.sdk_int
        {
            warnings.push(ProfilePortabilityWarning {
                code: "SDK_MISMATCH".into(),
                message_en: format!(
                    "Android SDK differs: profile SDK {}, target SDK {}. Review Dry Run carefully.",
                    profile.source_sdk_int, target_device.sdk_int
                ),
                message_vi: format!(
                    "Khác phiên bản Android SDK: cấu hình SDK {}, máy đích SDK {}. Hãy xem kỹ Dry Run.",
                    profile.source_sdk_int, target_device.sdk_int
                ),
            });
        }

        let live_map: HashMap<&str, &ScannedPackage> = live_packages
            .iter()
            .map(|p| (p.package_id.as_str(), p))
            .collect();

        let mut plan_requests = Vec::new();
        let mut already_satisfied = Vec::new();
        let mut not_installed_on_target = Vec::new();
        let mut skipped_incompatible_entries = Vec::new();

        for entry in &profile.entries {
            let pid = PackageId::parse(&entry.package_id).map_err(|e| {
                CoreError::ProfileError(format!("Invalid package_id '{}': {e}", entry.package_id))
            })?;

            let Some(&live) = live_map.get(pid.as_str()) else {
                not_installed_on_target.push(entry.package_id.clone());
                continue;
            };

            let satisfied = match entry.action {
                PackageAction::Disable => live.state == PackageInstallState::Disabled,
                PackageAction::Enable | PackageAction::RestoreExisting => {
                    live.state == PackageInstallState::Enabled
                }
                PackageAction::UninstallForUser { .. } => {
                    live.state == PackageInstallState::UninstalledForUser
                }
                PackageAction::UninstallSystemUpdate => {
                    live.origin == PackageOrigin::System
                        && live.state == PackageInstallState::Enabled
                }
            };
            if satisfied {
                already_satisfied.push(entry.package_id.clone());
                continue;
            }

            // Cannot run `RestoreExisting` on a User app or `UninstallSystemUpdate` on non-UpdatedSystem.
            if entry.action == PackageAction::RestoreExisting && live.origin == PackageOrigin::User
            {
                skipped_incompatible_entries.push(format!(
                    "{}: RestoreExisting only applies to system packages",
                    entry.package_id
                ));
                continue;
            }
            if entry.action == PackageAction::UninstallSystemUpdate
                && live.origin != PackageOrigin::UpdatedSystem
            {
                skipped_incompatible_entries.push(format!(
                    "{}: package is not an UpdatedSystem app",
                    entry.package_id
                ));
                continue;
            }

            plan_requests.push(PlanItemRequest {
                package_id: pid,
                action: entry.action,
                known_needed_by: Vec::new(),
            });
        }

        Ok(ProfileEvaluation {
            profile_name: profile.name.clone(),
            portability_warnings: warnings,
            plan_requests,
            already_satisfied,
            not_installed_on_target,
            skipped_incompatible_entries,
        })
    }
}
