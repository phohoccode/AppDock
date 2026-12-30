//! OTA Bloatware Drift Guard.
//!
//! Compares the live package state of a connected device against the user's committed
//! operation history in SQLite WAL for the exact `(physical_serial, user_id)` pair.
//! When an OEM ROM/OTA update silently re-enables or restores a package that the user
//! previously disabled or uninstalled (and never later re-enabled), it is surfaced for
//! explicit user review (never auto-disabled).

use crate::error::{CoreError, CoreResult};
use appdock_android::{
    DeviceFingerprint, PackageId, PackageInstallState, PackageOrigin, ScannedPackage,
};
use appdock_safety::{PackageAction, PlanItemRequest};
use appdock_store::{AppDockStore, JournalItemStatus, PackageStateSnapshot};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const PRE_OTA_SNAPSHOT_PREFIX: &str = "Pre-OTA Checkpoint";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PreOtaRestoreMode {
    OtaCriticalOnly,
    AllDebloatedSystem,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostOtaReapplyProposal {
    pub snapshot_id: String,
    pub previous_build_fingerprint: String,
    pub current_build_fingerprint: String,
    pub ota_fingerprint_changed: bool,
    pub user_id: u32,
    pub reapply_requests: Vec<PlanItemRequest>,
    pub skipped_already_applied_or_missing: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OtaDriftItem {
    pub package_id: String,
    pub previous_action: String,
    pub acted_at: String,
}

/// Detects packages that are currently `Enabled` on the device even though the user's
/// most recent committed AppDock action on this `(physical_serial, user_id)` was
/// `Disable` or `UninstallForUser`.
pub fn detect_ota_drift(
    store: &AppDockStore,
    physical_serial: &str,
    user_id: u32,
    live_packages: &[ScannedPackage],
) -> Vec<OtaDriftItem> {
    let Ok(ops) = store.list_recent_operations(physical_serial, 80) else {
        return Vec::new();
    };

    // Map package_id -> (most recent committed action, timestamp).
    // `list_recent_operations` returns newest operations first.
    let mut latest_committed: HashMap<String, (String, String)> = HashMap::new();

    for op in ops {
        if op.user_id != user_id {
            continue;
        }
        let Ok(items) = store.list_operation_items(&op.op_id) else {
            continue;
        };
        for item in items.into_iter().rev() {
            if item.status != JournalItemStatus::Committed {
                continue;
            }
            let ts = item
                .finished_at
                .clone()
                .unwrap_or_else(|| op.created_at.clone());
            latest_committed
                .entry(item.package_id)
                .or_insert((item.action, ts));
        }
    }

    let mut drifted = Vec::new();
    for pkg in live_packages {
        if pkg.state != PackageInstallState::Enabled {
            continue;
        }
        let pid = pkg.package_id.as_str();
        if let Some((action, acted_at)) = latest_committed.get(pid)
            && (action == "Disable" || action.starts_with("UninstallForUser"))
        {
            drifted.push(OtaDriftItem {
                package_id: pid.to_string(),
                previous_action: action.clone(),
                acted_at: acted_at.clone(),
            });
        }
    }

    drifted.sort_by(|a, b| a.package_id.cmp(&b.package_id));
    drifted
}

/// Builds restore `PlanItemRequest`s prior to taking an OTA update (MUST pass `DryRunPlanner -> SafetyEngine`).
pub fn build_pre_ota_restore_requests(
    packages: &[ScannedPackage],
    mode: PreOtaRestoreMode,
) -> Vec<PlanItemRequest> {
    let is_ota_critical = |pid: &str| -> bool {
        let lower = pid.to_ascii_lowercase();
        lower.contains("ota")
            || lower.contains("updater")
            || lower.contains("update")
            || lower.contains("setupwizard")
            || lower.contains("wssyncmldm")
            || lower.contains("soagent")
            || lower.contains("gms")
            || lower.contains("gsf")
            || lower.contains("webview")
            || lower.contains("ims")
            || lower.contains("carrier")
    };

    let mut reqs = Vec::new();
    for pkg in packages {
        if pkg.origin == PackageOrigin::User {
            continue;
        }
        let pid_str = pkg.package_id.as_str();
        if mode == PreOtaRestoreMode::OtaCriticalOnly && !is_ota_critical(pid_str) {
            continue;
        }
        let action = match pkg.state {
            PackageInstallState::Disabled => Some(PackageAction::Enable),
            PackageInstallState::UninstalledForUser => Some(PackageAction::RestoreExisting),
            PackageInstallState::Enabled => None,
        };
        if let Some(act) = action {
            reqs.push(PlanItemRequest {
                package_id: pkg.package_id.clone(),
                action: act,
                known_needed_by: Vec::new(),
            });
        }
    }
    reqs
}

/// Derives candidate Post-OTA re-apply requests from a saved Pre-OTA snapshot.
/// Caller MUST pass `reapply_requests` through `DryRunPlanner::build_plan -> SafetyEngine::validate_plan`
/// to mint a brand-new sealed `ValidatedExecutionPlan` checked against the live post-OTA ROM & user.
pub fn build_post_ota_reapply_requests(
    snapshot: &PackageStateSnapshot,
    device: &DeviceFingerprint,
    user_id: u32,
    live_packages: &[ScannedPackage],
) -> CoreResult<PostOtaReapplyProposal> {
    if snapshot.physical_serial != device.physical_serial {
        return Err(CoreError::DeviceIdentityMismatch {
            transport: device.transport_serial.clone(),
            expected: snapshot.physical_serial.clone(),
            actual: device.physical_serial.clone(),
        });
    }
    if snapshot.user_id != user_id {
        return Err(CoreError::InvalidState(format!(
            "Pre-OTA snapshot belongs to user {} (active user is {}). Switch to user {} first.",
            snapshot.user_id, user_id, snapshot.user_id
        )));
    }

    let live_map: HashMap<&str, &ScannedPackage> = live_packages
        .iter()
        .map(|p| (p.package_id.as_str(), p))
        .collect();

    let mut reapply_requests = Vec::new();
    let mut skipped = 0usize;

    for entry in &snapshot.packages {
        if entry.origin == "User" {
            continue;
        }
        let action = match entry.install_state.as_str() {
            // Safe-first: re-apply disabled or uninstalled system apps as Disable through Safety Engine
            "Disabled" | "UninstalledForUser" => Some(PackageAction::Disable),
            _ => None,
        };
        let Some(act) = action else {
            continue;
        };

        let Some(live) = live_map.get(entry.package_id.as_str()) else {
            skipped += 1;
            continue;
        };
        if live.state != PackageInstallState::Enabled {
            skipped += 1;
            continue;
        }
        if let Ok(pid) = PackageId::parse(&entry.package_id) {
            reapply_requests.push(PlanItemRequest {
                package_id: pid,
                action: act,
                known_needed_by: Vec::new(),
            });
        }
    }

    Ok(PostOtaReapplyProposal {
        snapshot_id: snapshot.snapshot_id.clone(),
        previous_build_fingerprint: snapshot.build_fingerprint.clone(),
        current_build_fingerprint: device.build_fingerprint.clone(),
        ota_fingerprint_changed: snapshot.build_fingerprint != device.build_fingerprint,
        user_id,
        reapply_requests,
        skipped_already_applied_or_missing: skipped,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use appdock_android::{PackageId, PackageOrigin};
    use appdock_store::{JournalOperationRecord, JournalOperationStatus, NewJournalItem};

    fn make_pkg(id: &str, state: PackageInstallState) -> ScannedPackage {
        ScannedPackage {
            package_id: PackageId::parse(id).unwrap(),
            origin: PackageOrigin::System,
            state,
            base_apk_path: "/system/app/Demo/base.apk".into(),
            has_launcher: false,
            has_leanback_launcher: false,
            apk_size_bytes: None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn record_op(
        store: &mut AppDockStore,
        op_id: &str,
        serial: &str,
        user_id: u32,
        created_at: &str,
        pkg: &str,
        action: &str,
        after: &str,
    ) {
        store
            .create_operation(&JournalOperationRecord {
                op_id: op_id.into(),
                physical_serial: serial.into(),
                transport_serial: serial.into(),
                user_id,
                device_model: "CPH2641".into(),
                snapshot_id: None,
                status: JournalOperationStatus::Completed,
                created_at: created_at.into(),
                finished_at: Some(created_at.into()),
            })
            .unwrap();
        let cmds = ["pm disable-user --user 0".to_string()];
        let item_id = store
            .append_operation_item(&NewJournalItem {
                op_id,
                seq_no: 1,
                package_id: pkg,
                action,
                before_state: "Enabled",
                wanted_state: after,
                adb_commands: &cmds,
            })
            .unwrap();
        store
            .mark_item_committed(item_id, after, Some("ok"), None)
            .unwrap();
    }

    #[test]
    fn detects_re_enabled_packages_and_ignores_user_re_enabled_or_other_users() {
        let mut store = AppDockStore::open_in_memory().unwrap();
        // 1. Disabled com.heytap.pictorial -> now live Enabled (DRIFT!)
        record_op(
            &mut store,
            "op-1",
            "SER1",
            0,
            "2026-12-20T10:00:00Z",
            "com.heytap.pictorial",
            "Disable",
            "Disabled",
        );
        // 2. Disabled com.coloros.weather2 -> later user explicitly Enabled it (NOT drift)
        record_op(
            &mut store,
            "op-2",
            "SER1",
            0,
            "2026-12-20T10:05:00Z",
            "com.coloros.weather2",
            "Disable",
            "Disabled",
        );
        record_op(
            &mut store,
            "op-3",
            "SER1",
            0,
            "2026-12-21T10:05:00Z",
            "com.coloros.weather2",
            "Enable",
            "Enabled",
        );
        // 3. Disabled com.heytap.mcs -> still Disabled (NOT drift)
        record_op(
            &mut store,
            "op-4",
            "SER1",
            0,
            "2026-12-20T11:00:00Z",
            "com.heytap.mcs",
            "Disable",
            "Disabled",
        );
        // 4. Disabled on user 10 -> should NOT trigger for user 0
        record_op(
            &mut store,
            "op-5",
            "SER1",
            10,
            "2026-12-20T12:00:00Z",
            "com.other.user",
            "Disable",
            "Disabled",
        );

        let live = vec![
            make_pkg("com.heytap.pictorial", PackageInstallState::Enabled),
            make_pkg("com.coloros.weather2", PackageInstallState::Enabled),
            make_pkg("com.heytap.mcs", PackageInstallState::Disabled),
            make_pkg("com.other.user", PackageInstallState::Enabled),
        ];

        let drift = detect_ota_drift(&store, "SER1", 0, &live);
        assert_eq!(drift.len(), 1);
        assert_eq!(drift[0].package_id, "com.heytap.pictorial");
        assert_eq!(drift[0].previous_action, "Disable");
    }

    #[test]
    fn post_ota_reapply_enforces_serial_and_user_and_builds_fresh_requests() {
        let dev = appdock_android::DeviceFingerprint {
            physical_serial: "SER1".into(),
            transport_serial: "SER1".into(),
            connection: appdock_adb::AdbConnectionKind::Usb,
            manufacturer: "OPPO".into(),
            brand: "OPPO".into(),
            model: "CPH".into(),
            market_name: None,
            android_release: "15".into(),
            sdk_int: 35,
            build_display_id: "NEW_BUILD".into(),
            build_fingerprint: "fp_new".into(),
            locale: "en-US".into(),
            rom_family: appdock_android::RomFamily::ColorOs,
            form_factor: appdock_android::DeviceFormFactor::Phone,
            capabilities: appdock_android::DeviceCapabilities::default(),
            battery_percent: Some(90),
            display_name: "CPH".into(),
        };
        let snap = PackageStateSnapshot {
            snapshot_id: "pre-ota-1".into(),
            physical_serial: "SER1".into(),
            user_id: 0,
            device_model: "CPH".into(),
            build_fingerprint: "fp_old".into(),
            label: PRE_OTA_SNAPSHOT_PREFIX.into(),
            created_at: "2026-12-29T10:00:00Z".into(),
            packages: vec![appdock_store::PackageSnapshotEntry {
                package_id: "com.heytap.pictorial".into(),
                origin: "System".into(),
                install_state: "Disabled".into(),
                version_code: Some(10),
                base_apk_path: "/system/app/p.apk".into(),
            }],
        };
        let live = vec![make_pkg(
            "com.heytap.pictorial",
            PackageInstallState::Enabled,
        )];

        // Wrong user rejected
        assert!(build_post_ota_reapply_requests(&snap, &dev, 10, &live).is_err());

        let prop = build_post_ota_reapply_requests(&snap, &dev, 0, &live).unwrap();
        assert!(prop.ota_fingerprint_changed);
        assert_eq!(prop.reapply_requests.len(), 1);
        assert_eq!(prop.reapply_requests[0].action, PackageAction::Disable);
    }
}
