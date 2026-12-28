//! Package State Snapshot capture, live diffing, and safe restore-request generation.
//!
//! Strictly distinguishes **Package State Snapshot** (installed/disabled/uninstalled state
//! for a device + Android user) from **Application Data Backup** (user data inside `/data/data`,
//! which rootless ADB cannot reliably back up or restore on modern Android).

use crate::commands::{install_state_label, origin_label, verify_device_physical_serial};
use crate::error::{CoreError, CoreResult};
use appdock_adb::AdbTransport;
use appdock_android::{
    DeviceFingerprint, PackageId, PackageInstallState, PackageOrigin, ScannedPackage,
    scan_packages_for_user,
};
use appdock_safety::{PackageAction, PlanItemRequest};
use appdock_store::{AppDockStore, PackageSnapshotEntry, PackageStateSnapshot};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotStateChange {
    pub package_id: String,
    pub origin: String,
    pub snapshot_state: String,
    pub live_state: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnrestorableUserApp {
    pub package_id: String,
    pub reason: String,
}

/// Comparison between a stored [`PackageStateSnapshot`] and live packages on the device.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotDiff {
    pub snapshot_id: String,
    pub includes_app_data: bool,
    pub state_changes: Vec<SnapshotStateChange>,
    pub newly_installed_on_device: Vec<String>,
    pub missing_from_device_system: Vec<String>,
    /// User-installed apps present in snapshot that are no longer installed on device.
    /// Explicitly separated because Package State Snapshot CANNOT restore user APKs or app data.
    pub unrestorable_user_apps: Vec<UnrestorableUserApp>,
    pub unchanged_count: usize,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SnapshotEngine;

impl SnapshotEngine {
    /// Captures a read-only Package State Snapshot for `(device, user_id)` and persists it
    /// atomically into SQLite WAL.
    pub async fn capture_snapshot<T: AdbTransport + ?Sized>(
        transport: &T,
        store: &mut AppDockStore,
        device: &DeviceFingerprint,
        user_id: u32,
        label: impl Into<String>,
        cancel: CancellationToken,
    ) -> CoreResult<PackageStateSnapshot> {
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

        let scan = scan_packages_for_user(
            transport,
            &device.transport_serial,
            user_id,
            device.sdk_int,
            false,
            cancel,
        )
        .await?;

        let snapshot = PackageStateSnapshot {
            snapshot_id: Uuid::new_v4().to_string(),
            physical_serial: device.physical_serial.clone(),
            user_id,
            device_model: device.display_name.clone(),
            build_fingerprint: device.build_fingerprint.clone(),
            label: label.into(),
            created_at: Timestamp::now().to_string(),
            packages: scan
                .packages
                .into_iter()
                .map(|p| PackageSnapshotEntry {
                    package_id: p.package_id.to_string(),
                    origin: origin_label(p.origin).to_string(),
                    install_state: install_state_label(p.state).to_string(),
                    version_code: None,
                    base_apk_path: p.base_apk_path,
                })
                .collect(),
        };

        store.save_snapshot(&snapshot)?;
        Ok(snapshot)
    }

    /// Computes an honest diff between `snapshot` and `live_packages`.
    pub fn diff_snapshot(
        snapshot: &PackageStateSnapshot,
        live_packages: &[ScannedPackage],
    ) -> SnapshotDiff {
        let live_map: HashMap<&str, &ScannedPackage> = live_packages
            .iter()
            .map(|p| (p.package_id.as_str(), p))
            .collect();
        let snap_map: HashMap<&str, &PackageSnapshotEntry> = snapshot
            .packages
            .iter()
            .map(|p| (p.package_id.as_str(), p))
            .collect();

        let mut diff = SnapshotDiff {
            snapshot_id: snapshot.snapshot_id.clone(),
            includes_app_data: false,
            ..SnapshotDiff::default()
        };

        for entry in &snapshot.packages {
            if let Some(&live) = live_map.get(entry.package_id.as_str()) {
                let live_state = install_state_label(live.state);
                if entry.install_state == live_state {
                    diff.unchanged_count += 1;
                } else {
                    diff.state_changes.push(SnapshotStateChange {
                        package_id: entry.package_id.clone(),
                        origin: origin_label(live.origin).to_string(),
                        snapshot_state: entry.install_state.clone(),
                        live_state: live_state.to_string(),
                    });
                }
            } else if entry.origin == "User" {
                diff.unrestorable_user_apps.push(UnrestorableUserApp {
                    package_id: entry.package_id.clone(),
                    reason: "User-installed app was removed; Package State Snapshot does not store APKs or application data.".to_string(),
                });
            } else {
                diff.missing_from_device_system
                    .push(entry.package_id.clone());
            }
        }

        for live in live_packages {
            if !snap_map.contains_key(live.package_id.as_str()) {
                diff.newly_installed_on_device
                    .push(live.package_id.to_string());
            }
        }

        diff
    }

    /// Generates safe restore [`PlanItemRequest`]s for packages whose state drifted from
    /// `snapshot` (caller MUST still pass these requests through [`crate::DryRunPlanner`]
    /// and [`appdock_safety::SafetyEngine`]).
    pub fn build_restore_requests(diff: &SnapshotDiff) -> Vec<PlanItemRequest> {
        let mut requests = Vec::new();
        for ch in &diff.state_changes {
            let Ok(pkg_id) = PackageId::parse(&ch.package_id) else {
                continue;
            };
            let action = match (ch.live_state.as_str(), ch.snapshot_state.as_str()) {
                ("Disabled", "Enabled") => Some(PackageAction::Enable),
                ("UninstalledForUser", "Enabled") if ch.origin != "User" => {
                    Some(PackageAction::RestoreExisting)
                }
                ("Enabled", "Disabled") => Some(PackageAction::Disable),
                _ => None,
            };
            if let Some(action) = action {
                requests.push(PlanItemRequest {
                    package_id: pkg_id,
                    action,
                    known_needed_by: Vec::new(),
                });
            }
        }
        requests
    }
}

/// Helper for checking whether a live state matches a desired [`PackageInstallState`].
pub fn live_matches_target(
    live: &crate::commands::SinglePackageLiveState,
    origin: PackageOrigin,
    action: PackageAction,
    expected_after: PackageInstallState,
) -> bool {
    match live {
        crate::commands::SinglePackageLiveState::Absent => {
            origin == PackageOrigin::User
                && matches!(action, PackageAction::UninstallForUser { .. })
        }
        crate::commands::SinglePackageLiveState::Present {
            origin: live_origin,
            state,
            ..
        } => {
            if action == PackageAction::UninstallSystemUpdate {
                *live_origin == PackageOrigin::System && *state == PackageInstallState::Enabled
            } else {
                *state == expected_after
            }
        }
    }
}
