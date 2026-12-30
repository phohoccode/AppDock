//! Package state snapshot persistence (explicitly distinct from application data backup).

use super::{AppDockStore, PackageSnapshotEntry, PackageStateSnapshot};
use crate::error::StoreResult;
use rusqlite::{OptionalExtension, params};

impl AppDockStore {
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
}
