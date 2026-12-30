//! SQLite WAL persistence for AppDock metadata cache, icon LRU index,
//! package state snapshots, and durable write-ahead execution journal.

mod cache;
mod icons;
mod intelligent;
mod journal;
mod models;
mod snapshots;

pub use models::{
    BisectSessionRecord, CacheLookupKey, CachedPackageEntry, IconCacheEntry, IconEvictionStats,
    JournalItemRecord, JournalItemStatus, JournalOperationRecord, JournalOperationStatus,
    JournalPruneStats, NewJournalItem, PackageSnapshotEntry, PackageStateSnapshot,
    TameBaselineRecord,
};

use crate::error::{StoreError, StoreResult};
use crate::migrations::configure_and_migrate;
use rusqlite::Connection;
use std::path::Path;

#[derive(Debug)]
pub struct AppDockStore {
    conn: Connection,
}

impl AppDockStore {
    /// Opens or creates an on-disk SQLite WAL database and runs pending migrations.
    pub fn open(path: &Path) -> StoreResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| StoreError::Io {
                context: format!("create DB directory '{}'", parent.display()),
                source,
            })?;
        }
        let mut conn = Connection::open(path)?;
        configure_and_migrate(&mut conn)?;
        Ok(Self { conn })
    }

    /// Opens an isolated in-memory SQLite database (for automated tests).
    pub fn open_in_memory() -> StoreResult<Self> {
        let mut conn = Connection::open_in_memory()?;
        configure_and_migrate(&mut conn)?;
        Ok(Self { conn })
    }

    pub fn schema_version(&self) -> StoreResult<i64> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )?)
    }

    pub fn journal_mode(&self) -> StoreResult<String> {
        Ok(self
            .conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))?)
    }

    // -------------------------------------------------------------------------
    // Package Metadata Cache (invalidated by device + version + splits + locale)
    // -------------------------------------------------------------------------
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use jiff::{SignedDuration, Timestamp};

    #[test]
    fn migrations_are_idempotent_and_enable_wal_on_disk() {
        let dir = tempfile::tempdir().ok();
        assert!(dir.is_some());
        if let Some(dir) = dir {
            let db_path = dir.path().join("appdock.db");
            {
                let store = AppDockStore::open(&db_path).ok();
                assert!(store.is_some());
                if let Some(s) = store {
                    assert_eq!(s.schema_version().ok(), Some(crate::LATEST_SCHEMA_VERSION));
                    assert_eq!(
                        s.journal_mode().ok().map(|m| m.to_ascii_lowercase()),
                        Some("wal".to_string())
                    );
                }
            }
            // Re-opening must cleanly keep latest schema version.
            let reopened = AppDockStore::open(&db_path).ok();
            assert!(reopened.is_some());
            if let Some(s) = reopened {
                assert_eq!(s.schema_version().ok(), Some(crate::LATEST_SCHEMA_VERSION));
            }
        }
    }

    #[test]
    fn package_cache_invalidates_on_version_split_locale_and_device_identity() {
        let mut store = AppDockStore::open_in_memory().ok();
        assert!(store.is_some());
        if let Some(ref mut s) = store {
            let entry = CachedPackageEntry {
                physical_serial: "SER_A".into(),
                package_id: "com.qualcomm.qti.uceShimService".into(),
                version_code: Some(100),
                version_name: Some("1.0".into()),
                last_update_time: Some("2026-01-01 00:00:00".into()),
                apk_paths_hash: "hash_splits_v1".into(),
                locale: "vi-VN".into(),
                label: Some("UCE Service".into()),
                apk_size_bytes: Some(12345),
                installer_package: None,
                icon_cache_key: Some("ico_1".into()),
                cached_at: String::new(),
            };
            assert!(s.upsert_package_cache(&entry).is_ok());

            let base_key = CacheLookupKey {
                physical_serial: "SER_A".into(),
                package_id: "com.qualcomm.qti.uceShimService".into(),
                version_code: Some(100),
                last_update_time: Some("2026-01-01 00:00:00".into()),
                apk_paths_hash: "hash_splits_v1".into(),
                locale: "vi-VN".into(),
            };
            assert!(
                s.get_valid_package_cache(&base_key)
                    .ok()
                    .flatten()
                    .is_some()
            );

            // Case sensitivity (COLLATE BINARY)
            let wrong_case = CacheLookupKey {
                package_id: "com.qualcomm.qti.uceshimservice".into(),
                ..base_key.clone()
            };
            assert!(
                s.get_valid_package_cache(&wrong_case)
                    .ok()
                    .flatten()
                    .is_none()
            );

            // Package update invalidation
            let updated_ver = CacheLookupKey {
                version_code: Some(101),
                ..base_key.clone()
            };
            assert!(
                s.get_valid_package_cache(&updated_ver)
                    .ok()
                    .flatten()
                    .is_none()
            );

            // Split APK change invalidation
            let changed_splits = CacheLookupKey {
                apk_paths_hash: "hash_splits_v2".into(),
                ..base_key.clone()
            };
            assert!(
                s.get_valid_package_cache(&changed_splits)
                    .ok()
                    .flatten()
                    .is_none()
            );

            // Locale change invalidation
            let changed_locale = CacheLookupKey {
                locale: "en-US".into(),
                ..base_key.clone()
            };
            assert!(
                s.get_valid_package_cache(&changed_locale)
                    .ok()
                    .flatten()
                    .is_none()
            );

            // Device identity change invalidation
            let other_device = CacheLookupKey {
                physical_serial: "SER_B".into(),
                ..base_key
            };
            assert!(
                s.get_valid_package_cache(&other_device)
                    .ok()
                    .flatten()
                    .is_none()
            );
        }
    }

    #[test]
    fn icon_cache_lru_eviction_respects_byte_and_count_budgets() {
        let mut store = AppDockStore::open_in_memory().ok();
        assert!(store.is_some());
        if let Some(ref mut s) = store {
            for i in 0..4 {
                let e = IconCacheEntry {
                    cache_key: format!("k{i}"),
                    file_rel_path: format!("k{i}.png"),
                    size_bytes: 1000,
                    width: 64,
                    height: 64,
                };
                assert!(s.upsert_icon_cache_entry(&e).is_ok());
            }
            let stats = s.evict_icons_lru(2000, 10).ok();
            assert!(stats.is_some());
            if let Some(st) = stats {
                assert_eq!(st.evicted_entries, 2);
                assert_eq!(st.freed_bytes, 2000);
                assert_eq!(st.evicted_rel_paths, vec!["k0.png", "k1.png"]);
            }
        }
    }

    #[test]
    fn journal_tracks_uncertain_items_reconciles_with_live_state_and_protects_during_prune() {
        let mut store = AppDockStore::open_in_memory().ok();
        assert!(store.is_some());
        if let Some(ref mut s) = store {
            let old_ts = Timestamp::now()
                .checked_sub(SignedDuration::from_hours(90 * 24))
                .unwrap_or(Timestamp::UNIX_EPOCH)
                .to_string();
            let op_unresolved = JournalOperationRecord {
                op_id: "op-uncertain".into(),
                physical_serial: "SER_X".into(),
                transport_serial: "SER_X".into(),
                user_id: 0,
                device_model: "Pixel".into(),
                snapshot_id: None,
                status: JournalOperationStatus::Interrupted,
                created_at: old_ts.clone(),
                finished_at: None,
            };
            assert!(s.create_operation(&op_unresolved).is_ok());
            let cmds = vec!["pm disable-user --user 0 com.oem.bloat".into()];
            let item_id = s
                .append_operation_item(&NewJournalItem {
                    op_id: "op-uncertain",
                    seq_no: 1,
                    package_id: "com.oem.bloat",
                    action: "Disable",
                    before_state: "Enabled",
                    wanted_state: "Disabled",
                    adb_commands: &cmds,
                })
                .ok()
                .unwrap_or(0);
            assert!(item_id > 0);
            assert!(s.mark_item_executing(item_id).is_ok());
            assert!(
                s.mark_item_uncertain(item_id, "USB disconnected mid-command")
                    .is_ok()
            );

            // Completed old op should be pruned, while unresolved op MUST be preserved.
            let op_done = JournalOperationRecord {
                op_id: "op-old-done".into(),
                status: JournalOperationStatus::Completed,
                finished_at: Some(old_ts),
                ..op_unresolved
            };
            assert!(s.create_operation(&op_done).is_ok());

            let prune = s.prune_journal(30, 100).ok();
            assert_eq!(prune.map(|p| p.deleted_operations), Some(1));

            let pending = s
                .find_items_requiring_reconciliation("SER_X")
                .ok()
                .unwrap_or_default();
            assert_eq!(pending.len(), 1);
            assert_eq!(pending[0].status, JournalItemStatus::Uncertain);

            // Reconcile against live observed state on the device.
            assert!(
                s.reconcile_item_with_live_state(
                    item_id,
                    "Disabled",
                    "Verified disabled on device after reconnect"
                )
                .is_ok()
            );
            let after = s
                .find_items_requiring_reconciliation("SER_X")
                .ok()
                .unwrap_or_default();
            assert_eq!(after.len(), 0);
        }
    }

    #[test]
    fn snapshots_round_trip_cleanly() {
        let mut store = AppDockStore::open_in_memory().ok();
        assert!(store.is_some());
        if let Some(ref mut s) = store {
            let snap = PackageStateSnapshot {
                snapshot_id: "snap-1".into(),
                physical_serial: "SER_1".into(),
                user_id: 10,
                device_model: "CPH2251".into(),
                build_fingerprint: "OPPO/CPH2251".into(),
                label: "Pre-debloat".into(),
                created_at: Timestamp::now().to_string(),
                packages: vec![PackageSnapshotEntry {
                    package_id: "com.android.systemui".into(),
                    origin: "System".into(),
                    install_state: "Enabled".into(),
                    version_code: Some(33),
                    base_apk_path: "/system/priv-app/SystemUI/SystemUI.apk".into(),
                }],
            };
            assert!(s.save_snapshot(&snap).is_ok());
            let loaded = s.load_snapshot("snap-1").ok().flatten();
            assert_eq!(loaded, Some(snap));
        }
    }

    #[test]
    fn tame_baseline_is_preserved_across_level_changes() {
        let mut store = AppDockStore::open_in_memory().unwrap();
        let rec1 = TameBaselineRecord {
            physical_serial: "SER_1".into(),
            user_id: 0,
            package_id: "com.example.demo".into(),
            current_tame_level: "Gentle".into(),
            baseline_standby_bucket: Some("working_set".into()),
            baseline_app_ops_json: r#"{"RUN_ANY_IN_BACKGROUND":"allow"}"#.into(),
            baseline_permissions_json: "{}".into(),
            applied_actions_json: r#"["RUN_ANY_IN_BACKGROUND","StandbyBucket"]"#.into(),
            created_at: String::new(),
            updated_at: String::new(),
        };
        store.upsert_tame_baseline_preserve_original(&rec1).unwrap();

        // Switching to Aggressive must NOT overwrite working_set or RUN_ANY_IN_BACKGROUND=allow.
        let rec2 = TameBaselineRecord {
            physical_serial: "SER_1".into(),
            user_id: 0,
            package_id: "com.example.demo".into(),
            current_tame_level: "Aggressive".into(),
            baseline_standby_bucket: Some("rare".into()),
            baseline_app_ops_json:
                r#"{"RUN_ANY_IN_BACKGROUND":"ignore","POST_NOTIFICATION":"allow"}"#.into(),
            baseline_permissions_json: r#"{"android.permission.POST_NOTIFICATIONS":true}"#.into(),
            applied_actions_json: r#"["RUN_ANY_IN_BACKGROUND","POST_NOTIFICATION"]"#.into(),
            created_at: String::new(),
            updated_at: String::new(),
        };
        store.upsert_tame_baseline_preserve_original(&rec2).unwrap();

        let saved = store
            .get_tame_baseline("SER_1", 0, "com.example.demo")
            .unwrap()
            .unwrap();
        assert_eq!(saved.current_tame_level, "Aggressive");
        assert_eq!(
            saved.baseline_standby_bucket.as_deref(),
            Some("working_set")
        );
        let ops: std::collections::BTreeMap<String, String> =
            serde_json::from_str(&saved.baseline_app_ops_json).unwrap();
        assert_eq!(
            ops.get("RUN_ANY_IN_BACKGROUND").map(String::as_str),
            Some("allow")
        );
        assert_eq!(
            ops.get("POST_NOTIFICATION").map(String::as_str),
            Some("allow")
        );
    }

    #[test]
    fn bisect_sessions_round_trip() {
        let mut store = AppDockStore::open_in_memory().unwrap();
        let rec = BisectSessionRecord {
            session_id: "bisect-1".into(),
            physical_serial: "SER_1".into(),
            user_id: 0,
            source_op_id: "op-1".into(),
            status: "Active".into(),
            state_json: r#"{"step":1}"#.into(),
            created_at: String::new(),
            updated_at: String::new(),
        };
        store.save_bisect_session(&rec).unwrap();
        let loaded = store.get_bisect_session("bisect-1").unwrap().unwrap();
        assert_eq!(loaded.source_op_id, "op-1");
        assert_eq!(loaded.status, "Active");
    }
}
