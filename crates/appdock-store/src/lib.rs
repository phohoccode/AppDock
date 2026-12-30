//! Crash-safe SQLite WAL persistence, versioned migrations, bounded cache eviction,
//! journal/snapshot storage, and CWD-independent atomic file I/O for AppDock.

pub mod db;
pub mod error;
pub mod fs;
pub mod migrations;

pub use db::{
    AppDockStore, BisectSessionRecord, CacheLookupKey, CachedPackageEntry, IconCacheEntry,
    IconEvictionStats, JournalItemRecord, JournalItemStatus, JournalOperationRecord,
    JournalOperationStatus, JournalPruneStats, NewJournalItem, PackageSnapshotEntry,
    PackageStateSnapshot, TameBaselineRecord,
};
pub use error::{StoreError, StoreResult};
pub use fs::{
    MAX_JSON_IMPORT_BYTES, app_data_dir, atomic_write_file, cache_dir, default_db_path,
    icons_cache_dir, read_bounded_json,
};
pub use migrations::LATEST_SCHEMA_VERSION;
