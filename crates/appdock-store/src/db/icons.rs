//! Disk icon cache index and LRU eviction repository.

use super::{AppDockStore, IconCacheEntry, IconEvictionStats};
use crate::error::StoreResult;
use jiff::Timestamp;
use rusqlite::params;

impl AppDockStore {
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
}
