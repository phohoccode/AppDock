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

    #[error("I/O error reading catalog '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}
