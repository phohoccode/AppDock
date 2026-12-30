//! Durable write-ahead execution journal, reconciliation queries, and safe pruning.

use super::{
    AppDockStore, JournalItemRecord, JournalItemStatus, JournalOperationRecord,
    JournalOperationStatus, JournalPruneStats, NewJournalItem,
};
use crate::error::StoreResult;
use jiff::{SignedDuration, Timestamp};
use rusqlite::{OptionalExtension, params};

impl AppDockStore {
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
