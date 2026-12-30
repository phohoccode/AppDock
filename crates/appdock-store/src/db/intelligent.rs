//! Durable storage for Tamed Mode pre-tame baselines and Culprit Bisect sessions.

use super::{AppDockStore, BisectSessionRecord, TameBaselineRecord};
use crate::error::StoreResult;
use jiff::Timestamp;
use rusqlite::{OptionalExtension, params};
use std::collections::BTreeMap;

impl AppDockStore {
    /// Records or updates a Tamed Mode baseline while strictly preserving existing
    /// pre-tame values when upgrading/downgrading between `Gentle`/`Balanced`/`Aggressive`.
    pub fn upsert_tame_baseline_preserve_original(
        &mut self,
        rec: &TameBaselineRecord,
    ) -> StoreResult<()> {
        let now = Timestamp::now().to_string();
        if let Some(existing) =
            self.get_tame_baseline(&rec.physical_serial, rec.user_id, &rec.package_id)?
        {
            let mut merged_ops: BTreeMap<String, String> =
                serde_json::from_str(&existing.baseline_app_ops_json).unwrap_or_default();
            let incoming_ops: BTreeMap<String, String> =
                serde_json::from_str(&rec.baseline_app_ops_json).unwrap_or_default();
            for (k, v) in incoming_ops {
                merged_ops.entry(k).or_insert(v);
            }

            let mut merged_perms: BTreeMap<String, bool> =
                serde_json::from_str(&existing.baseline_permissions_json).unwrap_or_default();
            let incoming_perms: BTreeMap<String, bool> =
                serde_json::from_str(&rec.baseline_permissions_json).unwrap_or_default();
            for (k, v) in incoming_perms {
                merged_perms.entry(k).or_insert(v);
            }

            let merged_bucket = existing
                .baseline_standby_bucket
                .or_else(|| rec.baseline_standby_bucket.clone());

            let ops_json = serde_json::to_string(&merged_ops).unwrap_or_else(|_| "{}".to_string());
            let perms_json =
                serde_json::to_string(&merged_perms).unwrap_or_else(|_| "{}".to_string());

            self.conn.execute(
                "UPDATE tame_baselines
                 SET current_tame_level = ?1,
                     baseline_standby_bucket = ?2,
                     baseline_app_ops_json = ?3,
                     baseline_permissions_json = ?4,
                     applied_actions_json = ?5,
                     updated_at = ?6
                 WHERE physical_serial = ?7 AND user_id = ?8 AND package_id = ?9",
                params![
                    rec.current_tame_level,
                    merged_bucket,
                    ops_json,
                    perms_json,
                    rec.applied_actions_json,
                    now,
                    rec.physical_serial,
                    rec.user_id,
                    rec.package_id,
                ],
            )?;
        } else {
            self.conn.execute(
                "INSERT INTO tame_baselines (
                    physical_serial, user_id, package_id, current_tame_level,
                    baseline_standby_bucket, baseline_app_ops_json,
                    baseline_permissions_json, applied_actions_json,
                    created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    rec.physical_serial,
                    rec.user_id,
                    rec.package_id,
                    rec.current_tame_level,
                    rec.baseline_standby_bucket,
                    rec.baseline_app_ops_json,
                    rec.baseline_permissions_json,
                    rec.applied_actions_json,
                    if rec.created_at.is_empty() {
                        &now
                    } else {
                        &rec.created_at
                    },
                    now,
                ],
            )?;
        }
        Ok(())
    }

    pub fn get_tame_baseline(
        &self,
        physical_serial: &str,
        user_id: u32,
        package_id: &str,
    ) -> StoreResult<Option<TameBaselineRecord>> {
        self.conn
            .query_row(
                "SELECT physical_serial, user_id, package_id, current_tame_level,
                        baseline_standby_bucket, baseline_app_ops_json,
                        baseline_permissions_json, applied_actions_json,
                        created_at, updated_at
                 FROM tame_baselines
                 WHERE physical_serial = ?1 AND user_id = ?2 AND package_id = ?3",
                params![physical_serial, user_id, package_id],
                |r| {
                    Ok(TameBaselineRecord {
                        physical_serial: r.get(0)?,
                        user_id: r.get(1)?,
                        package_id: r.get(2)?,
                        current_tame_level: r.get(3)?,
                        baseline_standby_bucket: r.get(4)?,
                        baseline_app_ops_json: r.get(5)?,
                        baseline_permissions_json: r.get(6)?,
                        applied_actions_json: r.get(7)?,
                        created_at: r.get(8)?,
                        updated_at: r.get(9)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn list_tame_baselines(
        &self,
        physical_serial: &str,
        user_id: u32,
    ) -> StoreResult<Vec<TameBaselineRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT physical_serial, user_id, package_id, current_tame_level,
                    baseline_standby_bucket, baseline_app_ops_json,
                    baseline_permissions_json, applied_actions_json,
                    created_at, updated_at
             FROM tame_baselines
             WHERE physical_serial = ?1 AND user_id = ?2
             ORDER BY package_id ASC",
        )?;
        let rows = stmt.query_map(params![physical_serial, user_id], |r| {
            Ok(TameBaselineRecord {
                physical_serial: r.get(0)?,
                user_id: r.get(1)?,
                package_id: r.get(2)?,
                current_tame_level: r.get(3)?,
                baseline_standby_bucket: r.get(4)?,
                baseline_app_ops_json: r.get(5)?,
                baseline_permissions_json: r.get(6)?,
                applied_actions_json: r.get(7)?,
                created_at: r.get(8)?,
                updated_at: r.get(9)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Updates baseline after a partial untame so only unresolved keys remain tracked.
    #[allow(clippy::too_many_arguments)]
    pub fn update_tame_baseline_remaining(
        &mut self,
        physical_serial: &str,
        user_id: u32,
        package_id: &str,
        baseline_standby_bucket: Option<&str>,
        baseline_app_ops_json: &str,
        baseline_permissions_json: &str,
        applied_actions_json: &str,
    ) -> StoreResult<()> {
        let now = Timestamp::now().to_string();
        self.conn.execute(
            "UPDATE tame_baselines
             SET baseline_standby_bucket = ?1,
                 baseline_app_ops_json = ?2,
                 baseline_permissions_json = ?3,
                 applied_actions_json = ?4,
                 updated_at = ?5
             WHERE physical_serial = ?6 AND user_id = ?7 AND package_id = ?8",
            params![
                baseline_standby_bucket,
                baseline_app_ops_json,
                baseline_permissions_json,
                applied_actions_json,
                now,
                physical_serial,
                user_id,
                package_id,
            ],
        )?;
        Ok(())
    }

    pub fn delete_tame_baseline(
        &mut self,
        physical_serial: &str,
        user_id: u32,
        package_id: &str,
    ) -> StoreResult<bool> {
        let affected = self.conn.execute(
            "DELETE FROM tame_baselines
             WHERE physical_serial = ?1 AND user_id = ?2 AND package_id = ?3",
            params![physical_serial, user_id, package_id],
        )?;
        Ok(affected > 0)
    }

    pub fn save_bisect_session(&mut self, rec: &BisectSessionRecord) -> StoreResult<()> {
        let now = Timestamp::now().to_string();
        self.conn.execute(
            "INSERT INTO bisect_sessions (
                session_id, physical_serial, user_id, source_op_id,
                status, state_json, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(session_id) DO UPDATE SET
                status = excluded.status,
                state_json = excluded.state_json,
                updated_at = excluded.updated_at",
            params![
                rec.session_id,
                rec.physical_serial,
                rec.user_id,
                rec.source_op_id,
                rec.status,
                rec.state_json,
                if rec.created_at.is_empty() {
                    &now
                } else {
                    &rec.created_at
                },
                now,
            ],
        )?;
        Ok(())
    }

    pub fn get_bisect_session(&self, session_id: &str) -> StoreResult<Option<BisectSessionRecord>> {
        self.conn
            .query_row(
                "SELECT session_id, physical_serial, user_id, source_op_id,
                        status, state_json, created_at, updated_at
                 FROM bisect_sessions
                 WHERE session_id = ?1",
                params![session_id],
                |r| {
                    Ok(BisectSessionRecord {
                        session_id: r.get(0)?,
                        physical_serial: r.get(1)?,
                        user_id: r.get(2)?,
                        source_op_id: r.get(3)?,
                        status: r.get(4)?,
                        state_json: r.get(5)?,
                        created_at: r.get(6)?,
                        updated_at: r.get(7)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn list_bisect_sessions(
        &self,
        physical_serial: &str,
        user_id: u32,
        limit: usize,
    ) -> StoreResult<Vec<BisectSessionRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT session_id, physical_serial, user_id, source_op_id,
                    status, state_json, created_at, updated_at
             FROM bisect_sessions
             WHERE physical_serial = ?1 AND user_id = ?2
             ORDER BY updated_at DESC
             LIMIT ?3",
        )?;
        let rows = stmt.query_map(
            params![physical_serial, user_id, i64::try_from(limit).unwrap_or(20)],
            |r| {
                Ok(BisectSessionRecord {
                    session_id: r.get(0)?,
                    physical_serial: r.get(1)?,
                    user_id: r.get(2)?,
                    source_op_id: r.get(3)?,
                    status: r.get(4)?,
                    state_json: r.get(5)?,
                    created_at: r.get(6)?,
                    updated_at: r.get(7)?,
                })
            },
        )?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }
}
