//! Package metadata, label, and visual cache repository.

use super::{AppDockStore, CacheLookupKey, CachedPackageEntry};
use crate::error::StoreResult;
use jiff::Timestamp;
use rusqlite::{OptionalExtension, params};

impl AppDockStore {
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
                 label = CASE
                     WHEN package_cache.apk_paths_hash = excluded.apk_paths_hash
                      AND package_cache.locale = excluded.locale
                     THEN COALESCE(excluded.label, package_cache.label)
                     ELSE excluded.label
                 END,
                 apk_size_bytes = CASE
                     WHEN package_cache.apk_paths_hash = excluded.apk_paths_hash
                     THEN COALESCE(excluded.apk_size_bytes, package_cache.apk_size_bytes)
                     ELSE excluded.apk_size_bytes
                 END,
                 icon_cache_key = CASE
                     WHEN package_cache.apk_paths_hash = excluded.apk_paths_hash
                     THEN COALESCE(excluded.icon_cache_key, package_cache.icon_cache_key)
                     ELSE excluded.icon_cache_key
                 END,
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
    /// When `expected_label_locale` is provided, cached labels are only returned if their stored
    /// `locale` tag (e.g. `"vi:v3"`) matches exactly, ensuring invalidation on locale or parser upgrades.
    #[allow(clippy::type_complexity)]
    pub fn load_cached_visuals_for_device_scoped(
        &self,
        physical_serial: &str,
        expected_label_locale: Option<&str>,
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
            let label_locale_ok =
                expected_label_locale.is_none_or(|exp| locale.as_deref() == Some(exp));
            let clean_label = if label_locale_ok {
                label.filter(|s| !s.is_empty())
            } else {
                None
            };
            let is_supported_icon_ver = locale
                .as_deref()
                .is_some_and(|l| l.ends_with(":v2") || l.ends_with(":v3"));
            let clean_icon = if is_supported_icon_ver {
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

    /// Loads cached `(base_apk_path, label, icon_cache_key, apk_size_bytes)` per package for a device.
    #[allow(clippy::type_complexity)]
    pub fn load_cached_visuals_for_device(
        &self,
        physical_serial: &str,
    ) -> StoreResult<
        std::collections::HashMap<String, (String, Option<String>, Option<String>, Option<u64>)>,
    > {
        self.load_cached_visuals_for_device_scoped(physical_serial, None)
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
}
