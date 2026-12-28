use appdock_adb::AdbError;
use appdock_android::AndroidError;
use thiserror::Error;

pub type SafetyResult<T> = Result<T, SafetyError>;

#[derive(Debug, Error)]
pub enum SafetyError {
    #[error("ADB error during safety verification: {0}")]
    Adb(#[from] AdbError),

    #[error("Android error during safety verification: {0}")]
    Android(#[from] AndroidError),

    #[error("Invalid operation target: {0}")]
    InvalidTarget(String),

    #[error(
        "Execution plan is stale (age {age_secs}s exceeds max {max_age_secs}s); re-run Dry Run"
    )]
    StalePlan { age_secs: i64, max_age_secs: i64 },

    #[error(
        "Required safety acknowledgment missing: {requirement}. Confirm explicitly before execution."
    )]
    MissingAcknowledgment { requirement: String },

    #[error("Plan contains no executable steps (all requested items were blocked or no-op)")]
    EmptyExecutablePlan,
}
