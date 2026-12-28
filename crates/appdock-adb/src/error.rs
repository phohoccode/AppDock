use std::time::Duration;
use thiserror::Error;

pub type AdbResult<T> = Result<T, AdbError>;

#[derive(Debug, Error)]
pub enum AdbError {
    #[error("ADB server unreachable at {addr}: {detail}")]
    ServerUnreachable { addr: String, detail: String },

    #[error("ADB binary not found on this system")]
    BinaryNotFound,

    #[error("Failed to start local ADB server: {0}")]
    ServerStartFailed(String),

    #[error(
        "Incompatible ADB server protocol version {actual} at {addr} (minimum supported: {min_supported})"
    )]
    IncompatibleServerVersion {
        addr: String,
        actual: u32,
        min_supported: u32,
    },

    #[error("ADB command '{command}' failed: {reason}")]
    CommandFailed { command: String, reason: String },

    #[error("ADB protocol error during '{context}': {detail}")]
    Protocol { context: String, detail: String },

    #[error("ADB payload exceeded safety limit ({limit_bytes} bytes) during '{context}'")]
    PayloadLimitExceeded { context: String, limit_bytes: u64 },

    #[error("ADB operation '{context}' timed out after {timeout:?}")]
    Timeout { context: String, timeout: Duration },

    #[error("ADB operation '{context}' was cancelled")]
    Cancelled { context: String },

    #[error("Invalid ADB argument: {0}")]
    InvalidArgument(String),

    #[error("Wireless ADB pairing failed for {endpoint}: {reason}")]
    WirelessPairingFailed { endpoint: String, reason: String },

    #[error("Wireless ADB connection failed for {endpoint}: {reason}")]
    WirelessConnectFailed { endpoint: String, reason: String },

    #[error("I/O error during '{context}': {source}")]
    Io {
        context: String,
        #[source]
        source: std::io::Error,
    },
}
