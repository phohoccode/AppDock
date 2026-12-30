//! Versioned, transactional SQLite schema migrations.
//!
//! All package identifiers use `COLLATE BINARY` because Android package names
//! are case-sensitive (e.g. `com.qualcomm.qti.uceShimService` vs `.uceshimservice`).

use crate::error::{StoreError, StoreResult};
use jiff::Timestamp;
use rusqlite::Connection;
use tracing::info;

pub const LATEST_SCHEMA_VERSION: i64 = 2;

struct Migration {
    version: i64,
    name: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "initial_schema_devices_cache_icons_journal_snapshots",
        sql: r"
        CREATE TABLE IF NOT EXISTS devices (
            physical_serial       TEXT PRIMARY KEY COLLATE BINARY,
            last_transport_serial TEXT NOT NULL,
            manufacturer          TEXT NOT NULL,
            model                 TEXT NOT NULL,
            sdk_int               INTEGER NOT NULL,
            rom_family            TEXT NOT NULL,
            build_fingerprint     TEXT NOT NULL,
            locale                TEXT NOT NULL,
            last_seen_at          TEXT NOT NULL
        );

        -- Metadata cache invalidated automatically when ANY of:
        -- (physical_serial, package_id, version_code, last_update_time, apk_paths_hash, locale)
        -- changes (handles app updates, split APK changes, locale switch, and device identity).
        CREATE TABLE IF NOT EXISTS package_cache (
            physical_serial       TEXT NOT NULL COLLATE BINARY,
            package_id            TEXT NOT NULL COLLATE BINARY,
            version_code          INTEGER,
            version_name          TEXT,
            last_update_time      TEXT,
            apk_paths_hash        TEXT NOT NULL COLLATE BINARY,
            locale                TEXT NOT NULL COLLATE BINARY,
            label                 TEXT,
            apk_size_bytes        INTEGER,
            installer_package     TEXT,
            icon_cache_key        TEXT COLLATE BINARY,
            cached_at             TEXT NOT NULL,
            last_accessed_at      TEXT NOT NULL,
            PRIMARY KEY (physical_serial, package_id)
        );
        CREATE INDEX IF NOT EXISTS idx_package_cache_lru
            ON package_cache (last_accessed_at ASC);

        -- Disk icon cache index supporting strict byte-budget & count LRU eviction.
        CREATE TABLE IF NOT EXISTS icon_cache_index (
            cache_key             TEXT PRIMARY KEY COLLATE BINARY,
            file_rel_path         TEXT NOT NULL,
            size_bytes            INTEGER NOT NULL CHECK (size_bytes >= 0),
            width                 INTEGER NOT NULL,
            height                INTEGER NOT NULL,
            created_at            TEXT NOT NULL,
            last_accessed_at      TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_icon_cache_lru
            ON icon_cache_index (last_accessed_at ASC);

        -- Package State Snapshots (explicitly distinct from Application Data Backup).
        CREATE TABLE IF NOT EXISTS snapshots (
            snapshot_id           TEXT PRIMARY KEY COLLATE BINARY,
            physical_serial       TEXT NOT NULL COLLATE BINARY,
            user_id               INTEGER NOT NULL,
            device_model          TEXT NOT NULL,
            build_fingerprint     TEXT NOT NULL,
            label                 TEXT NOT NULL,
            includes_app_data     INTEGER NOT NULL DEFAULT 0 CHECK (includes_app_data = 0),
            created_at            TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_snapshots_device_user
            ON snapshots (physical_serial, user_id, created_at DESC);

        CREATE TABLE IF NOT EXISTS snapshot_packages (
            snapshot_id           TEXT NOT NULL COLLATE BINARY
                                  REFERENCES snapshots(snapshot_id) ON DELETE CASCADE,
            package_id            TEXT NOT NULL COLLATE BINARY,
            origin                TEXT NOT NULL,
            install_state         TEXT NOT NULL,
            version_code          INTEGER,
            base_apk_path         TEXT NOT NULL,
            PRIMARY KEY (snapshot_id, package_id)
        );

        -- Durable Transaction Journal (Phase 2 mutation executor writes here BEFORE & AFTER ADB).
        -- Explicitly models Uncertain / Interrupted / Reconciled states so recovery reconciles
        -- against live device package state instead of trusting journal entries blindly.
        CREATE TABLE IF NOT EXISTS operations (
            op_id                 TEXT PRIMARY KEY COLLATE BINARY,
            physical_serial       TEXT NOT NULL COLLATE BINARY,
            transport_serial      TEXT NOT NULL,
            user_id               INTEGER NOT NULL,
            device_model          TEXT NOT NULL,
            snapshot_id           TEXT COLLATE BINARY
                                  REFERENCES snapshots(snapshot_id) ON DELETE SET NULL,
            status                TEXT NOT NULL CHECK (
                status IN ('Planned', 'Running', 'Completed', 'PartialFailure', 'Interrupted', 'Cancelled')
            ),
            created_at            TEXT NOT NULL,
            finished_at           TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_operations_device_created
            ON operations (physical_serial, created_at DESC);

        CREATE TABLE IF NOT EXISTS operation_items (
            item_id               INTEGER PRIMARY KEY AUTOINCREMENT,
            op_id                 TEXT NOT NULL COLLATE BINARY
                                  REFERENCES operations(op_id) ON DELETE CASCADE,
            seq_no                INTEGER NOT NULL,
            package_id            TEXT NOT NULL COLLATE BINARY,
            action                TEXT NOT NULL,
            before_state          TEXT NOT NULL,
            wanted_state          TEXT NOT NULL,
            after_state           TEXT,
            status                TEXT NOT NULL CHECK (
                status IN (
                    'Pending', 'Executing', 'Committed', 'Uncertain',
                    'Interrupted', 'Failed', 'Skipped', 'Reconciled', 'RolledBack'
                )
            ),
            adb_commands_json     TEXT NOT NULL,
            stdout_excerpt        TEXT,
            error_message         TEXT,
            cross_user_note       TEXT,
            reconciliation_note   TEXT,
            started_at            TEXT,
            finished_at           TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_operation_items_op
            ON operation_items (op_id, seq_no ASC);
        CREATE INDEX IF NOT EXISTS idx_operation_items_unresolved
            ON operation_items (status)
            WHERE status IN ('Executing', 'Uncertain', 'Interrupted');
    ",
    },
    Migration {
        version: 2,
        name: "intelligent_management_tame_and_bisect",
        sql: r"
        -- Pre-tame baseline state per (physical_serial, user_id, package_id).
        -- Preserves exact pre-tame AppOps, Runtime Permissions, and Standby Bucket
        -- without ever overwriting the baseline when switching TameLevel.
        CREATE TABLE IF NOT EXISTS tame_baselines (
            physical_serial           TEXT NOT NULL COLLATE BINARY,
            user_id                   INTEGER NOT NULL,
            package_id                TEXT NOT NULL COLLATE BINARY,
            current_tame_level        TEXT NOT NULL,
            baseline_standby_bucket   TEXT,
            baseline_app_ops_json     TEXT NOT NULL,
            baseline_permissions_json TEXT NOT NULL,
            applied_actions_json      TEXT NOT NULL,
            created_at                TEXT NOT NULL,
            updated_at                TEXT NOT NULL,
            PRIMARY KEY (physical_serial, user_id, package_id)
        );
        CREATE INDEX IF NOT EXISTS idx_tame_baselines_device_user
            ON tame_baselines (physical_serial, user_id);

        -- Durable binary-search culprit finder sessions (supports cancel, resume,
        -- multi-culprit detection, flaky/non-deterministic outcomes, and Inconclusive verdicts).
        CREATE TABLE IF NOT EXISTS bisect_sessions (
            session_id       TEXT PRIMARY KEY COLLATE BINARY,
            physical_serial  TEXT NOT NULL COLLATE BINARY,
            user_id          INTEGER NOT NULL,
            source_op_id     TEXT NOT NULL COLLATE BINARY,
            status           TEXT NOT NULL CHECK (status IN ('Active', 'Completed', 'Cancelled')),
            state_json       TEXT NOT NULL,
            created_at       TEXT NOT NULL,
            updated_at       TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_bisect_sessions_device_user
            ON bisect_sessions (physical_serial, user_id, updated_at DESC);
    ",
    },
];

/// Configures SQLite durability PRAGMAs and applies all pending schema migrations atomically.
pub fn configure_and_migrate(conn: &mut Connection) -> StoreResult<i64> {
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA foreign_keys = ON;
         PRAGMA synchronous = FULL;
         PRAGMA busy_timeout = 5000;",
    )?;

    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
             version    INTEGER PRIMARY KEY,
             name       TEXT NOT NULL,
             applied_at TEXT NOT NULL
         );",
    )?;

    let current: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;

    if current > LATEST_SCHEMA_VERSION {
        return Err(StoreError::UnsupportedSchemaVersion {
            found: current,
            supported: LATEST_SCHEMA_VERSION,
        });
    }

    for m in MIGRATIONS {
        if m.version > current {
            info!(
                version = m.version,
                name = m.name,
                "Applying SQLite schema migration"
            );
            let tx = conn.transaction()?;
            tx.execute_batch(m.sql)?;
            tx.execute(
                "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                rusqlite::params![m.version, m.name, Timestamp::now().to_string()],
            )?;
            tx.commit()?;
        }
    }

    Ok(LATEST_SCHEMA_VERSION)
}
