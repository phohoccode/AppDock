//! SQLite WAL persistence API for metadata/icon caching, package state snapshots,
//! and crash-safe transaction journaling with live-state reconciliation & retention.

use crate::error::{StoreError, StoreResult};
use crate::migrations::configure_and_migrate;
use jiff::{SignedDuration, Timestamp};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Composite invalidation key for `package_cache`.
/// A cached entry is only returned when ALL fields match (handling app updates,
/// split-APK additions/removals, device locale changes, and device identity).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheLookupKey {
    pub physical_serial: String,
    pub package_id: String,
    pub version_code: Option<i64>,
    pub last_update_time: Option<String>,
    pub apk_paths_hash: String,
    pub locale: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedPackageEntry {
    pub physical_serial: String,
    pub package_id: String,
    pub version_code: Option<i64>,
    pub version_name: Option<String>,
    pub last_update_time: Option<String>,
    pub apk_paths_hash: String,
    pub locale: String,
    pub label: Option<String>,
    pub apk_size_bytes: Option<u64>,
    pub installer_package: Option<String>,
    pub icon_cache_key: Option<String>,
    pub cached_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IconCacheEntry {
    pub cache_key: String,
    pub file_rel_path: String,
    pub size_bytes: u64,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IconEvictionStats {
    pub evicted_entries: usize,
    pub freed_bytes: u64,
    pub evicted_rel_paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageSnapshotEntry {
    pub package_id: String,
    pub origin: String,
    pub install_state: String,
    pub version_code: Option<i64>,
    pub base_apk_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageStateSnapshot {
    pub snapshot_id: String,
    pub physical_serial: String,
    pub user_id: u32,
    pub device_model: String,
    pub build_fingerprint: String,
    pub label: String,
    pub created_at: String,
    pub packages: Vec<PackageSnapshotEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JournalOperationStatus {
    Planned,
    Running,
    Completed,
    PartialFailure,
    Interrupted,
    Cancelled,
}

impl JournalOperationStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Planned => "Planned",
            Self::Running => "Running",
            Self::Completed => "Completed",
            Self::PartialFailure => "PartialFailure",
            Self::Interrupted => "Interrupted",
            Self::Cancelled => "Cancelled",
        }
    }

    pub fn parse(s: &str) -> StoreResult<Self> {
        match s {
            "Planned" => Ok(Self::Planned),
            "Running" => Ok(Self::Running),
            "Completed" => Ok(Self::Completed),
            "PartialFailure" => Ok(Self::PartialFailure),
            "Interrupted" => Ok(Self::Interrupted),
            "Cancelled" => Ok(Self::Cancelled),
            other => Err(StoreError::InvalidState(format!(
                "unknown operation status '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JournalItemStatus {
    Pending,
    Executing,
    Committed,
    /// Sent to device, but transport dropped or timed out before confirmation;
    /// MUST be reconciled against live device package state before resuming/undoing.
    Uncertain,
    Interrupted,
    Failed,
    Skipped,
    /// Reconciled by querying live package state on the target device.
    Reconciled,
    RolledBack,
}

impl JournalItemStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::Executing => "Executing",
            Self::Committed => "Committed",
            Self::Uncertain => "Uncertain",
            Self::Interrupted => "Interrupted",
            Self::Failed => "Failed",
            Self::Skipped => "Skipped",
            Self::Reconciled => "Reconciled",
            Self::RolledBack => "RolledBack",
        }
    }

    pub fn parse(s: &str) -> StoreResult<Self> {
        match s {
            "Pending" => Ok(Self::Pending),
            "Executing" => Ok(Self::Executing),
            "Committed" => Ok(Self::Committed),
            "Uncertain" => Ok(Self::Uncertain),
            "Interrupted" => Ok(Self::Interrupted),
            "Failed" => Ok(Self::Failed),
            "Skipped" => Ok(Self::Skipped),
            "Reconciled" => Ok(Self::Reconciled),
            "RolledBack" => Ok(Self::RolledBack),
            other => Err(StoreError::InvalidState(format!(
                "unknown operation item status '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalOperationRecord {
    pub op_id: String,
    pub physical_serial: String,
    pub transport_serial: String,
    pub user_id: u32,
    pub device_model: String,
    pub snapshot_id: Option<String>,
    pub status: JournalOperationStatus,
    pub created_at: String,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewJournalItem<'a> {
    pub op_id: &'a str,
    pub seq_no: i64,
    pub package_id: &'a str,
    pub action: &'a str,
    pub before_state: &'a str,
    pub wanted_state: &'a str,
    pub adb_commands: &'a [String],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalItemRecord {
    pub item_id: i64,
    pub op_id: String,
    pub seq_no: i64,
    pub package_id: String,
    pub action: String,
    pub before_state: String,
    pub wanted_state: String,
    pub after_state: Option<String>,
    pub status: JournalItemStatus,
    pub adb_commands_json: String,
    pub stdout_excerpt: Option<String>,
    pub error_message: Option<String>,
    pub cross_user_note: Option<String>,
    pub reconciliation_note: Option<String>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JournalPruneStats {
    pub deleted_operations: usize,
}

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

    pub fn upsert_package_cache(&mut self, entry: &CachedPackageEntry) -> StoreResult<()> {
        let now = Timestamp::now().to_string();
        self.conn.execute(
            "INSERT INTO package_cache (
                 physical_serial, package_id, version_code, version_name, last_update_time,
                 apk_paths_hash, locale, label, apk_size_bytes, installer_package,
                 icon_cache_key, cached_at, last_accessed_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
             ON CONFLICT(physical_serial, package_id) DO UPDATE SET
                 version_code = excluded.version_code,
                 version_name = excluded.version_name,
                 last_update_time = excluded.last_update_time,
                 apk_paths_hash = excluded.apk_paths_hash,
                 locale = excluded.locale,
                 label = excluded.label,
                 apk_size_bytes = excluded.apk_size_bytes,
                 installer_package = excluded.installer_package,
                 icon_cache_key = excluded.icon_cache_key,
                 cached_at = excluded.cached_at,
                 last_accessed_at = excluded.last_accessed_at",
            params![
                entry.physical_serial,
                entry.package_id,
                entry.version_code,
                entry.version_name,
                entry.last_update_time,
                entry.apk_paths_hash,
                entry.locale,
                entry.label,
                entry
                    .apk_size_bytes
                    .map(|v| i64::try_from(v).unwrap_or(i64::MAX)),
                entry.installer_package,
                entry.icon_cache_key,
                if entry.cached_at.is_empty() {
                    &now
                } else {
                    &entry.cached_at
                },
                &now,
            ],
        )?;
        Ok(())
    }

    /// Returns a cached package entry ONLY if `physical_serial`, `package_id` (case-sensitive),
    /// `version_code`, `last_update_time`, `apk_paths_hash` (split APKs), and `locale` all match.
    pub fn get_valid_package_cache(
        &mut self,
        key: &CacheLookupKey,
    ) -> StoreResult<Option<CachedPackageEntry>> {
        let found: Option<CachedPackageEntry> = self
            .conn
            .query_row(
                "SELECT physical_serial, package_id, version_code, version_name, last_update_time,
                        apk_paths_hash, locale, label, apk_size_bytes, installer_package,
                        icon_cache_key, cached_at
                 FROM package_cache
                 WHERE physical_serial = ?1
                   AND package_id = ?2
                   AND version_code IS ?3
                   AND last_update_time IS ?4
                   AND apk_paths_hash = ?5
                   AND locale = ?6",
                params![
                    key.physical_serial,
                    key.package_id,
                    key.version_code,
                    key.last_update_time,
                    key.apk_paths_hash,
                    key.locale,
                ],
                |row| {
                    let size: Option<i64> = row.get(8)?;
                    Ok(CachedPackageEntry {
                        physical_serial: row.get(0)?,
                        package_id: row.get(1)?,
                        version_code: row.get(2)?,
                        version_name: row.get(3)?,
                        last_update_time: row.get(4)?,
                        apk_paths_hash: row.get(5)?,
                        locale: row.get(6)?,
                        label: row.get(7)?,
                        apk_size_bytes: size.map(|v| v as u64),
                        installer_package: row.get(9)?,
                        icon_cache_key: row.get(10)?,
                        cached_at: row.get(11)?,
                    })
                },
            )
            .optional()?;

        if found.is_some() {
            let now = Timestamp::now().to_string();
            let _ = self.conn.execute(
                "UPDATE package_cache SET last_accessed_at = ?1
                 WHERE physical_serial = ?2 AND package_id = ?3",
                params![now, key.physical_serial, key.package_id],
            );
        }
        Ok(found)
    }

    /// Evicts oldest package metadata cache entries beyond `max_rows` (LRU).
    pub fn evict_package_cache_lru(&mut self, max_rows: usize) -> StoreResult<usize> {
        let deleted = self.conn.execute(
            "DELETE FROM package_cache
             WHERE rowid NOT IN (
                 SELECT rowid FROM package_cache
                 ORDER BY last_accessed_at DESC
                 LIMIT ?1
             )",
            params![i64::try_from(max_rows).unwrap_or(i64::MAX)],
        )?;
        Ok(deleted)
    }

    /// Upserts a resolved Android application label bound to `(physical_serial, package_id, base_apk_path)`.
    /// Storing `base_apk_path` in `apk_paths_hash` naturally invalidates cached labels whenever an app updates.
    pub fn upsert_package_label(
        &mut self,
        physical_serial: &str,
        package_id: &str,
        base_apk_path: &str,
        locale: &str,
        label: &str,
        icon_cache_key: Option<&str>,
    ) -> StoreResult<()> {
        let now = Timestamp::now().to_string();
        self.conn.execute(
            "INSERT INTO package_cache (
                 physical_serial, package_id, version_code, version_name, last_update_time,
                 apk_paths_hash, locale, label, apk_size_bytes, installer_package,
                 icon_cache_key, cached_at, last_accessed_at
             ) VALUES (?1, ?2, NULL, NULL, NULL, ?3, ?4, ?5, NULL, NULL, ?6, ?7, ?7)
             ON CONFLICT(physical_serial, package_id) DO UPDATE SET
                 apk_paths_hash = excluded.apk_paths_hash,
                 locale = excluded.locale,
                 label = excluded.label,
                 icon_cache_key = COALESCE(excluded.icon_cache_key, package_cache.icon_cache_key),
                 last_accessed_at = excluded.last_accessed_at",
            params![
                physical_serial,
                package_id,
                base_apk_path,
                locale,
                label,
                icon_cache_key,
                &now,
            ],
        )?;
        Ok(())
    }

    /// Stores cached package label, icon cache key, and base APK size for instant UI hydration.
    #[allow(clippy::too_many_arguments)]
    pub fn upsert_package_visuals(
        &mut self,
        physical_serial: &str,
        package_id: &str,
        base_apk_path: &str,
        locale: &str,
        label: Option<&str>,
        icon_cache_key: Option<&str>,
        apk_size_bytes: Option<u64>,
    ) -> StoreResult<()> {
        let now = Timestamp::now().to_string();
        let size_i64 = apk_size_bytes.and_then(|v| i64::try_from(v).ok());
        self.conn.execute(
            "INSERT INTO package_cache (
                 physical_serial, package_id, version_code, version_name, last_update_time,
                 apk_paths_hash, locale, label, apk_size_bytes, installer_package,
                 icon_cache_key, cached_at, last_accessed_at
             ) VALUES (?1, ?2, NULL, NULL, NULL, ?3, ?4, ?5, ?6, NULL, ?7, ?8, ?8)
             ON CONFLICT(physical_serial, package_id) DO UPDATE SET
                 apk_paths_hash = excluded.apk_paths_hash,
                 locale = excluded.locale,
                 label = COALESCE(excluded.label, package_cache.label),
                 apk_size_bytes = COALESCE(excluded.apk_size_bytes, package_cache.apk_size_bytes),
                 icon_cache_key = COALESCE(excluded.icon_cache_key, package_cache.icon_cache_key),
                 last_accessed_at = excluded.last_accessed_at",
            params![
                physical_serial,
                package_id,
                base_apk_path,
                locale,
                label,
                size_i64,
                icon_cache_key,
                &now,
            ],
        )?;
        Ok(())
    }

    /// Loads cached `(base_apk_path, label, icon_cache_key, apk_size_bytes)` per package for a device.
    #[allow(clippy::type_complexity)]
    pub fn load_cached_visuals_for_device(
        &self,
        physical_serial: &str,
    ) -> StoreResult<
        std::collections::HashMap<String, (String, Option<String>, Option<String>, Option<u64>)>,
    > {
        let mut stmt = self.conn.prepare(
            "SELECT package_id, apk_paths_hash, label, icon_cache_key, apk_size_bytes, locale
             FROM package_cache
             WHERE physical_serial = ?1",
        )?;
        let rows = stmt.query_map(params![physical_serial], |row| {
            let size_u64 = row
                .get::<_, Option<i64>>(4)?
                .and_then(|v| u64::try_from(v).ok());
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                size_u64,
                row.get::<_, Option<String>>(5)?,
            ))
        })?;
        let mut map = std::collections::HashMap::new();
        for row in rows {
            let (pkg, apk_path, label, icon_key, size_u64, locale) = row?;
            let clean_label = label.filter(|s| !s.is_empty());
            let is_v2 = locale.as_deref().is_some_and(|l| l.ends_with(":v2"));
            let clean_icon = if is_v2 {
                icon_key.filter(|s| !s.is_empty())
            } else {
                None
            };
            if clean_label.is_some() || clean_icon.is_some() || size_u64.is_some() {
                map.insert(pkg, (apk_path, clean_label, clean_icon, size_u64));
            }
        }
        Ok(map)
    }

    /// Loads all cached `(package_id -> (base_apk_path, label))` pairs for a device in one fast SQL query.
    pub fn load_cached_labels_for_device(
        &self,
        physical_serial: &str,
    ) -> StoreResult<std::collections::HashMap<String, (String, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT package_id, apk_paths_hash, label
             FROM package_cache
             WHERE physical_serial = ?1 AND label IS NOT NULL AND label != ''",
        )?;
        let rows = stmt.query_map(params![physical_serial], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        let mut map = std::collections::HashMap::new();
        for row in rows {
            let (pkg, apk_path, label) = row?;
            map.insert(pkg, (apk_path, label));
        }
        Ok(map)
    }

    // -------------------------------------------------------------------------
    // Icon Cache Index & Byte/Count Budget LRU Eviction
    // -------------------------------------------------------------------------

    pub fn upsert_icon_cache_entry(&mut self, entry: &IconCacheEntry) -> StoreResult<()> {
        let now = Timestamp::now().to_string();
        self.conn.execute(
            "INSERT INTO icon_cache_index (
                 cache_key, file_rel_path, size_bytes, width, height, created_at, last_accessed_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(cache_key) DO UPDATE SET
                 file_rel_path = excluded.file_rel_path,
                 size_bytes = excluded.size_bytes,
                 width = excluded.width,
                 height = excluded.height,
                 last_accessed_at = excluded.last_accessed_at",
            params![
                entry.cache_key,
                entry.file_rel_path,
                i64::try_from(entry.size_bytes).unwrap_or(i64::MAX),
                entry.width,
                entry.height,
                &now,
                &now,
            ],
        )?;
        Ok(())
    }

    pub fn touch_icon_cache_entry(&mut self, cache_key: &str) -> StoreResult<()> {
        let now = Timestamp::now().to_string();
        self.conn.execute(
            "UPDATE icon_cache_index SET last_accessed_at = ?1 WHERE cache_key = ?2",
            params![now, cache_key],
        )?;
        Ok(())
    }

    /// Enforces both `max_total_bytes` and `max_entries` using LRU order, returning
    /// the relative file paths removed from the index so disk files can be unlinked.
    pub fn evict_icons_lru(
        &mut self,
        max_total_bytes: u64,
        max_entries: usize,
    ) -> StoreResult<IconEvictionStats> {
        let tx = self.conn.transaction()?;
        let rows: Vec<(String, String, u64)> = {
            let mut stmt = tx.prepare(
                "SELECT cache_key, file_rel_path, size_bytes
                 FROM icon_cache_index
                 ORDER BY last_accessed_at ASC, rowid ASC",
            )?;
            let mapped = stmt.query_map([], |r| {
                let sz: i64 = r.get(2)?;
                Ok((r.get(0)?, r.get(1)?, sz.max(0) as u64))
            })?;
            mapped.collect::<Result<Vec<_>, _>>()?
        };

        let mut total_bytes: u64 = rows.iter().map(|(_, _, sz)| *sz).sum();
        let mut remaining_count = rows.len();
        let mut stats = IconEvictionStats::default();

        for (key, rel_path, sz) in rows {
            if total_bytes <= max_total_bytes && remaining_count <= max_entries {
                break;
            }
            tx.execute(
                "DELETE FROM icon_cache_index WHERE cache_key = ?1",
                params![key],
            )?;
            total_bytes = total_bytes.saturating_sub(sz);
            remaining_count = remaining_count.saturating_sub(1);
            stats.evicted_entries += 1;
            stats.freed_bytes = stats.freed_bytes.saturating_add(sz);
            stats.evicted_rel_paths.push(rel_path);
        }

        tx.commit()?;
        Ok(stats)
    }

    // -------------------------------------------------------------------------
    // Package State Snapshots (Read-only capture; distinct from App Data Backup)
    // -------------------------------------------------------------------------

    pub fn save_snapshot(&mut self, snapshot: &PackageStateSnapshot) -> StoreResult<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO snapshots (
                 snapshot_id, physical_serial, user_id, device_model, build_fingerprint,
                 label, includes_app_data, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7)",
            params![
                snapshot.snapshot_id,
                snapshot.physical_serial,
                snapshot.user_id,
                snapshot.device_model,
                snapshot.build_fingerprint,
                snapshot.label,
                snapshot.created_at,
            ],
        )?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO snapshot_packages (
                     snapshot_id, package_id, origin, install_state, version_code, base_apk_path
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for pkg in &snapshot.packages {
                stmt.execute(params![
                    snapshot.snapshot_id,
                    pkg.package_id,
                    pkg.origin,
                    pkg.install_state,
                    pkg.version_code,
                    pkg.base_apk_path,
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn load_snapshot(&self, snapshot_id: &str) -> StoreResult<Option<PackageStateSnapshot>> {
        let header = self
            .conn
            .query_row(
                "SELECT snapshot_id, physical_serial, user_id, device_model, build_fingerprint,
                        label, created_at
                 FROM snapshots WHERE snapshot_id = ?1",
                params![snapshot_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, u32>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                    ))
                },
            )
            .optional()?;

        let Some((
            id,
            physical_serial,
            user_id,
            device_model,
            build_fingerprint,
            label,
            created_at,
        )) = header
        else {
            return Ok(None);
        };

        let mut stmt = self.conn.prepare(
            "SELECT package_id, origin, install_state, version_code, base_apk_path
             FROM snapshot_packages
             WHERE snapshot_id = ?1
             ORDER BY package_id ASC",
        )?;
        let packages = stmt
            .query_map(params![&id], |r| {
                Ok(PackageSnapshotEntry {
                    package_id: r.get(0)?,
                    origin: r.get(1)?,
                    install_state: r.get(2)?,
                    version_code: r.get(3)?,
                    base_apk_path: r.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Some(PackageStateSnapshot {
            snapshot_id: id,
            physical_serial,
            user_id,
            device_model,
            build_fingerprint,
            label,
            created_at,
            packages,
        }))
    }

    // -------------------------------------------------------------------------
    // Durable Transaction Journal + Live-Device Reconciliation + Retention
    // -------------------------------------------------------------------------

    pub fn operation_exists(&self, op_id: &str) -> StoreResult<bool> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(1) FROM operations WHERE op_id = ?1",
            params![op_id],
            |r| r.get(0),
        )?;
        Ok(count > 0)
    }

    pub fn get_operation(&self, op_id: &str) -> StoreResult<Option<JournalOperationRecord>> {
        let row = self
            .conn
            .query_row(
                "SELECT op_id, physical_serial, transport_serial, user_id, device_model,
                        snapshot_id, status, created_at, finished_at
                 FROM operations WHERE op_id = ?1",
                params![op_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, u32>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, Option<String>>(5)?,
                        r.get::<_, String>(6)?,
                        r.get::<_, String>(7)?,
                        r.get::<_, Option<String>>(8)?,
                    ))
                },
            )
            .optional()?;

        let Some(r) = row else {
            return Ok(None);
        };
        Ok(Some(JournalOperationRecord {
            op_id: r.0,
            physical_serial: r.1,
            transport_serial: r.2,
            user_id: r.3,
            device_model: r.4,
            snapshot_id: r.5,
            status: JournalOperationStatus::parse(&r.6)?,
            created_at: r.7,
            finished_at: r.8,
        }))
    }

    pub fn list_recent_operations(
        &self,
        physical_serial: &str,
        limit: usize,
    ) -> StoreResult<Vec<JournalOperationRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT op_id, physical_serial, transport_serial, user_id, device_model,
                    snapshot_id, status, created_at, finished_at
             FROM operations
             WHERE physical_serial = ?1
             ORDER BY created_at DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(
            params![physical_serial, i64::try_from(limit).unwrap_or(50)],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, u32>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                    r.get::<_, Option<String>>(8)?,
                ))
            },
        )?;
        let mut out = Vec::new();
        for row in rows {
            let r = row?;
            out.push(JournalOperationRecord {
                op_id: r.0,
                physical_serial: r.1,
                transport_serial: r.2,
                user_id: r.3,
                device_model: r.4,
                snapshot_id: r.5,
                status: JournalOperationStatus::parse(&r.6)?,
                created_at: r.7,
                finished_at: r.8,
            });
        }
        Ok(out)
    }

    pub fn list_operation_items(&self, op_id: &str) -> StoreResult<Vec<JournalItemRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT item_id, op_id, seq_no, package_id, action, before_state,
                    wanted_state, after_state, status, adb_commands_json,
                    stdout_excerpt, error_message, cross_user_note,
                    reconciliation_note, started_at, finished_at
             FROM operation_items
             WHERE op_id = ?1
             ORDER BY seq_no ASC",
        )?;
        let rows = stmt.query_map(params![op_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, Option<String>>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, String>(9)?,
                r.get::<_, Option<String>>(10)?,
                r.get::<_, Option<String>>(11)?,
                r.get::<_, Option<String>>(12)?,
                r.get::<_, Option<String>>(13)?,
                r.get::<_, Option<String>>(14)?,
                r.get::<_, Option<String>>(15)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let r = row?;
            out.push(JournalItemRecord {
                item_id: r.0,
                op_id: r.1,
                seq_no: r.2,
                package_id: r.3,
                action: r.4,
                before_state: r.5,
                wanted_state: r.6,
                after_state: r.7,
                status: JournalItemStatus::parse(&r.8)?,
                adb_commands_json: r.9,
                stdout_excerpt: r.10,
                error_message: r.11,
                cross_user_note: r.12,
                reconciliation_note: r.13,
                started_at: r.14,
                finished_at: r.15,
            });
        }
        Ok(out)
    }

    pub fn list_snapshots_for_device(
        &self,
        physical_serial: &str,
        user_id: Option<u32>,
    ) -> StoreResult<Vec<String>> {
        let mut ids = Vec::new();
        if let Some(uid) = user_id {
            let mut stmt = self.conn.prepare(
                "SELECT snapshot_id FROM snapshots
                 WHERE physical_serial = ?1 AND user_id = ?2
                 ORDER BY created_at DESC",
            )?;
            let mapped =
                stmt.query_map(params![physical_serial, uid], |r| r.get::<_, String>(0))?;
            for id in mapped {
                ids.push(id?);
            }
        } else {
            let mut stmt = self.conn.prepare(
                "SELECT snapshot_id FROM snapshots
                 WHERE physical_serial = ?1
                 ORDER BY created_at DESC",
            )?;
            let mapped = stmt.query_map(params![physical_serial], |r| r.get::<_, String>(0))?;
            for id in mapped {
                ids.push(id?);
            }
        }
        Ok(ids)
    }

    pub fn create_operation(&mut self, op: &JournalOperationRecord) -> StoreResult<()> {
        self.conn.execute(
            "INSERT INTO operations (
                 op_id, physical_serial, transport_serial, user_id, device_model,
                 snapshot_id, status, created_at, finished_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                op.op_id,
                op.physical_serial,
                op.transport_serial,
                op.user_id,
                op.device_model,
                op.snapshot_id,
                op.status.as_str(),
                op.created_at,
                op.finished_at,
            ],
        )?;
        Ok(())
    }

    pub fn update_operation_status(
        &mut self,
        op_id: &str,
        status: JournalOperationStatus,
        finished: bool,
    ) -> StoreResult<()> {
        let finished_at = finished.then(|| Timestamp::now().to_string());
        self.conn.execute(
            "UPDATE operations SET status = ?1, finished_at = COALESCE(?2, finished_at)
             WHERE op_id = ?3",
            params![status.as_str(), finished_at, op_id],
        )?;
        Ok(())
    }

    pub fn append_operation_item(&mut self, item: &NewJournalItem<'_>) -> StoreResult<i64> {
        let cmds_json = serde_json::to_string(item.adb_commands)?;
        self.conn.execute(
            "INSERT INTO operation_items (
                 op_id, seq_no, package_id, action, before_state, wanted_state,
                 status, adb_commands_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'Pending', ?7)",
            params![
                item.op_id,
                item.seq_no,
                item.package_id,
                item.action,
                item.before_state,
                item.wanted_state,
                cmds_json,
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Marks an item `Executing` in WAL BEFORE sending the ADB mutation command.
    pub fn mark_item_executing(&mut self, item_id: i64) -> StoreResult<()> {
        let now = Timestamp::now().to_string();
        self.conn.execute(
            "UPDATE operation_items SET status = 'Executing', started_at = ?1 WHERE item_id = ?2",
            params![now, item_id],
        )?;
        Ok(())
    }

    /// Marks an item `Committed` after post-condition verification confirmed `after_state`.
    pub fn mark_item_committed(
        &mut self,
        item_id: i64,
        after_state: &str,
        stdout_excerpt: Option<&str>,
        cross_user_note: Option<&str>,
    ) -> StoreResult<()> {
        let now = Timestamp::now().to_string();
        self.conn.execute(
            "UPDATE operation_items
             SET status = 'Committed',
                 after_state = ?1,
                 stdout_excerpt = ?2,
                 cross_user_note = ?3,
                 finished_at = ?4
             WHERE item_id = ?5",
            params![after_state, stdout_excerpt, cross_user_note, now, item_id],
        )?;
        Ok(())
    }

    /// Marks an item `Failed` (command rejected or post-condition mismatch).
    pub fn mark_item_failed(
        &mut self,
        item_id: i64,
        observed_after_state: Option<&str>,
        stdout_excerpt: Option<&str>,
        error_message: &str,
    ) -> StoreResult<()> {
        let now = Timestamp::now().to_string();
        self.conn.execute(
            "UPDATE operation_items
             SET status = 'Failed',
                 after_state = ?1,
                 stdout_excerpt = ?2,
                 error_message = ?3,
                 finished_at = ?4
             WHERE item_id = ?5",
            params![
                observed_after_state,
                stdout_excerpt,
                error_message,
                now,
                item_id
            ],
        )?;
        Ok(())
    }

    /// Marks an item `Skipped` (e.g. cancelled before start or TOCTOU state drift).
    pub fn mark_item_skipped(&mut self, item_id: i64, reason: &str) -> StoreResult<()> {
        let now = Timestamp::now().to_string();
        self.conn.execute(
            "UPDATE operation_items
             SET status = 'Skipped', error_message = ?1, finished_at = ?2
             WHERE item_id = ?3",
            params![reason, now, item_id],
        )?;
        Ok(())
    }

    /// Marks an item `Interrupted` (e.g. batch aborted due to transport/identity error).
    pub fn mark_item_interrupted(&mut self, item_id: i64, reason: &str) -> StoreResult<()> {
        let now = Timestamp::now().to_string();
        self.conn.execute(
            "UPDATE operation_items
             SET status = 'Interrupted', error_message = ?1, finished_at = ?2
             WHERE item_id = ?3",
            params![reason, now, item_id],
        )?;
        Ok(())
    }

    /// Marks an item as `Uncertain` (executed on device or in-flight, but host lost
    /// connection / timed out before confirming post-state).
    pub fn mark_item_uncertain(&mut self, item_id: i64, error_message: &str) -> StoreResult<()> {
        let now = Timestamp::now().to_string();
        self.conn.execute(
            "UPDATE operation_items
             SET status = 'Uncertain', error_message = ?1, finished_at = ?2
             WHERE item_id = ?3",
            params![error_message, now, item_id],
        )?;
        Ok(())
    }

    /// Reconciles an `Executing` / `Uncertain` / `Interrupted` journal item against the
    /// live package state observed directly from the Android device.
    pub fn reconcile_item_with_live_state(
        &mut self,
        item_id: i64,
        observed_after_state: &str,
        reconciliation_note: &str,
    ) -> StoreResult<()> {
        let now = Timestamp::now().to_string();
        self.conn.execute(
            "UPDATE operation_items
             SET status = 'Reconciled',
                 after_state = ?1,
                 reconciliation_note = ?2,
                 finished_at = ?3
             WHERE item_id = ?4",
            params![observed_after_state, reconciliation_note, now, item_id],
        )?;
        Ok(())
    }

    /// Finds all journal items for `physical_serial` that were left in `Executing`,
    /// `Uncertain`, or `Interrupted` states (e.g. after app crash or USB disconnect)
    /// and therefore require live-device state reconciliation.
    pub fn find_items_requiring_reconciliation(
        &self,
        physical_serial: &str,
    ) -> StoreResult<Vec<JournalItemRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT i.item_id, i.op_id, i.seq_no, i.package_id, i.action, i.before_state,
                    i.wanted_state, i.after_state, i.status, i.adb_commands_json,
                    i.stdout_excerpt, i.error_message, i.cross_user_note,
                    i.reconciliation_note, i.started_at, i.finished_at
             FROM operation_items i
             JOIN operations o ON o.op_id = i.op_id
             WHERE o.physical_serial = ?1
               AND i.status IN ('Executing', 'Uncertain', 'Interrupted')
             ORDER BY o.created_at ASC, i.seq_no ASC",
        )?;

        let rows = stmt.query_map(params![physical_serial], |r| {
            let status_str: String = r.get(8)?;
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, Option<String>>(7)?,
                status_str,
                r.get::<_, String>(9)?,
                r.get::<_, Option<String>>(10)?,
                r.get::<_, Option<String>>(11)?,
                r.get::<_, Option<String>>(12)?,
                r.get::<_, Option<String>>(13)?,
                r.get::<_, Option<String>>(14)?,
                r.get::<_, Option<String>>(15)?,
            ))
        })?;

        let mut out = Vec::new();
        for row in rows {
            let r = row?;
            out.push(JournalItemRecord {
                item_id: r.0,
                op_id: r.1,
                seq_no: r.2,
                package_id: r.3,
                action: r.4,
                before_state: r.5,
                wanted_state: r.6,
                after_state: r.7,
                status: JournalItemStatus::parse(&r.8)?,
                adb_commands_json: r.9,
                stdout_excerpt: r.10,
                error_message: r.11,
                cross_user_note: r.12,
                reconciliation_note: r.13,
                started_at: r.14,
                finished_at: r.15,
            });
        }
        Ok(out)
    }

    /// Prunes old finished operations beyond `retention_days` or `max_operations`,
    /// while NEVER deleting operations that still have unresolved (`Running`/`Interrupted`/
    /// `Executing`/`Uncertain`) items.
    pub fn prune_journal(
        &mut self,
        retention_days: i64,
        max_operations: usize,
    ) -> StoreResult<JournalPruneStats> {
        let cutoff = Timestamp::now()
            .checked_sub(SignedDuration::from_hours(retention_days.max(1) * 24))
            .unwrap_or(Timestamp::UNIX_EPOCH)
            .to_string();
        let tx = self.conn.transaction()?;

        let del_age = tx.execute(
            "DELETE FROM operations
             WHERE status IN ('Completed', 'PartialFailure', 'Cancelled')
               AND created_at < ?1
               AND NOT EXISTS (
                   SELECT 1 FROM operation_items i
                   WHERE i.op_id = operations.op_id
                     AND i.status IN ('Executing', 'Uncertain', 'Interrupted')
               )",
            params![cutoff],
        )?;

        let del_cap = tx.execute(
            "DELETE FROM operations
             WHERE status IN ('Completed', 'PartialFailure', 'Cancelled')
               AND NOT EXISTS (
                   SELECT 1 FROM operation_items i
                   WHERE i.op_id = operations.op_id
                     AND i.status IN ('Executing', 'Uncertain', 'Interrupted')
               )
               AND op_id NOT IN (
                   SELECT op_id FROM operations
                   ORDER BY created_at DESC
                   LIMIT ?1
               )",
            params![i64::try_from(max_operations).unwrap_or(i64::MAX)],
        )?;

        tx.commit()?;
        Ok(JournalPruneStats {
            deleted_operations: del_age + del_cap,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
                    assert_eq!(s.schema_version().ok(), Some(1));
                    assert_eq!(
                        s.journal_mode().ok().map(|m| m.to_ascii_lowercase()),
                        Some("wal".to_string())
                    );
                }
            }
            // Re-opening must cleanly keep schema version 1.
            let reopened = AppDockStore::open(&db_path).ok();
            assert!(reopened.is_some());
            if let Some(s) = reopened {
                assert_eq!(s.schema_version().ok(), Some(1));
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
}
