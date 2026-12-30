//! Strongly-typed SQLite storage models for package cache, icons, snapshots, and execution journal.

use crate::error::{StoreError, StoreResult};
use serde::{Deserialize, Serialize};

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TameBaselineRecord {
    pub physical_serial: String,
    pub user_id: u32,
    pub package_id: String,
    pub current_tame_level: String,
    pub baseline_standby_bucket: Option<String>,
    pub baseline_app_ops_json: String,
    pub baseline_permissions_json: String,
    pub applied_actions_json: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BisectSessionRecord {
    pub session_id: String,
    pub physical_serial: String,
    pub user_id: u32,
    pub source_op_id: String,
    pub status: String,
    pub state_json: String,
    pub created_at: String,
    pub updated_at: String,
}
