use appdock_adb::AdbError;
use appdock_android::AndroidError;
use appdock_safety::SafetyError;
use appdock_store::StoreError;
use thiserror::Error;

pub type CoreResult<T> = Result<T, CoreError>;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("ADB error: {0}")]
    Adb(#[from] AdbError),

    #[error("Android error: {0}")]
    Android(#[from] AndroidError),

    #[error("Safety check rejected operation: {0}")]
    Safety(#[from] SafetyError),

    #[error("Storage error: {0}")]
    Store(#[from] StoreError),

    #[error(
        "Session generation mismatch: plan bound to generation {expected}, active session is {actual}; re-run Dry Run"
    )]
    SessionGenerationMismatch { expected: u64, actual: u64 },

    #[error(
        "Device identity mismatch on transport '{transport}': expected physical serial '{expected}', device reported '{actual}'"
    )]
    DeviceIdentityMismatch {
        transport: String,
        expected: String,
        actual: String,
    },

    #[error("Android user {user_id} on '{serial}' does not exist or is not accessible: {reason}")]
    UserUnavailable {
        serial: String,
        user_id: u32,
        reason: String,
    },

    #[error(
        "Duplicate operation rejected: plan/operation '{op_id}' already exists in transaction journal"
    )]
    DuplicateOperation { op_id: String },

    #[error(
        "Safety condition degraded right before execution (TOCTOU): {reason}. Execution aborted before any mutation."
    )]
    PreExecutionSafetyDegraded { reason: String },

    #[error("Operation cancelled before completion")]
    Cancelled,

    #[error("Invalid APK / Split APK input: {0}")]
    InvalidApk(String),

    #[error("Archive security check rejected input: {0}")]
    ArchiveSecurity(String),

    #[error("APK installation failed: {0}")]
    InstallFailed(String),

    #[error("APK export failed: {0}")]
    ExportFailed(String),

    #[error("Debloat profile error: {0}")]
    ProfileError(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Invalid core state: {0}")]
    InvalidState(String),
}
