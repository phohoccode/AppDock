use thiserror::Error;

pub type StoreResult<T> = Result<T, StoreError>;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("JSON serialization/deserialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Filesystem I/O error ({context}): {source}")]
    Io {
        context: String,
        #[source]
        source: std::io::Error,
    },

    #[error("File '{path}' exceeds safety limit of {limit_bytes} bytes (actual: {actual_bytes})")]
    FileTooLarge {
        path: String,
        limit_bytes: u64,
        actual_bytes: u64,
    },

    #[error(
        "Schema version mismatch: database version {found} is newer than supported {supported}"
    )]
    UnsupportedSchemaVersion { found: i64, supported: i64 },

    #[error("Invalid store state or argument: {0}")]
    InvalidState(String),
}
