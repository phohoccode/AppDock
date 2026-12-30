//! OTA Bloatware Drift Guard.
//!
//! Compares the live package state of a connected device against the user's committed
//! operation history in SQLite WAL for the exact `(physical_serial, user_id)` pair.
//! When an OEM ROM/OTA update silently re-enables or restores a package that the user
//! previously disabled or uninstalled (and never later re-enabled), it is surfaced for
//! explicit user review (never auto-disabled).

use appdock_android::{PackageInstallState, ScannedPackage};
use appdock_store::{AppDockStore, JournalItemStatus};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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
}
