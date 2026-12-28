use thiserror::Error;

pub type ClassifyResult<T> = Result<T, ClassifyError>;

#[derive(Debug, Error)]
pub enum ClassifyError {
    #[error("Catalog JSON is malformed: {0}")]
    MalformedJson(#[from] serde_json::Error),

    #[error("Catalog file '{path}' exceeds safety size limit ({limit_bytes} bytes)")]
    FileTooLarge { path: String, limit_bytes: u64 },

    #[error("Catalog validation failed: {0}")]
    ValidationFailed(String),

    #[error("External feed requires explicit GPL-3.0 license acknowledgment before activation")]
    ExternalFeedLicenseNotAcknowledged,

    #[error("Explicit user consent is required before downloading external catalog data")]
    DownloadConsentRequired,

    #[error("Unsafe catalog URL rejected (HTTPS required): '{0}'")]
    InsecureUrl(String),

    #[error("Catalog checksum mismatch: expected {expected}, actual {actual}")]
    ChecksumMismatch { expected: String, actual: String },

    #[error("Catalog cryptographic signature verification failed: {0}")]
    InvalidSignature(String),

    #[error("Rollback unavailable: no previous known-good version exists for '{0}'")]
    NoRollbackAvailable(String),

    #[error("Network download failed: {0}")]
    Network(String),

    #[error("Storage error: {0}")]
    Store(#[from] appdock_store::StoreError),

    #[error("I/O error reading catalog '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}
