use appdock_adb::AdbError;
use thiserror::Error;

pub type AndroidResult<T> = Result<T, AndroidError>;

#[derive(Debug, Error)]
pub enum AndroidError {
    #[error("ADB transport error: {0}")]
    Adb(#[from] AdbError),

    #[error("Invalid Android package ID '{0}'")]
    InvalidPackageId(String),

    #[error("Device '{serial}' is not ready (state: {state})")]
    DeviceNotReady { serial: String, state: String },

    #[error("User {user_id} on device '{serial}' is protected or inaccessible: {detail}")]
    UserInaccessible {
        serial: String,
        user_id: u32,
        detail: String,
    },

    #[error("Failed to parse Android output during '{context}': {detail}")]
    Parse { context: String, detail: String },
}
