//! ADB server discovery, startup, version compatibility, and non-interference lifecycle.
//!
//! Portions adapted from iDock (`crates/idock-android/src/adb.rs`, MIT OR Apache-2.0).

use crate::error::{AdbError, AdbResult};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tracing::{debug, info};

pub const DEFAULT_ADB_HOST: &str = "127.0.0.1";
pub const DEFAULT_ADB_PORT: u16 = 5037;

/// Minimum ADB host protocol version supported (`host:version`, hex).
/// Protocol 39 (ADB 1.0.39+) supports modern `host:devices-l`, `host:track-devices-l`,
/// `shell,v2`, and `sync:` cleanly.
pub const MIN_SUPPORTED_ADB_PROTOCOL_VERSION: u32 = 39;

/// Indicates whether the local ADB server was already running (owned by another tool
/// or user) or started on demand by AppDock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdbServerOwnership {
    /// Connected to an already-running server; AppDock will never stop or restart it.
    ExternalRunning,
    /// Started cleanly by AppDock via `adb start-server` because no server was listening.
    StartedByAppDock,
    /// Server is not running and could not be started (e.g. ADB binary absent).
    NotRunning,
}

/// Verified metadata about the connected local ADB server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdbServerInfo {
    pub addr: String,
    pub protocol_version: u32,
    pub binary_path: Option<PathBuf>,
    pub ownership: AdbServerOwnership,
}

/// Resolves the ADB server TCP address, honoring `ANDROID_ADB_SERVER_PORT` when valid.
pub fn resolve_adb_addr() -> String {
    let port = std::env::var("ANDROID_ADB_SERVER_PORT")
        .ok()
        .and_then(|v| v.trim().parse::<u16>().ok())
        .filter(|&p| p > 0)
        .unwrap_or(DEFAULT_ADB_PORT);
    format!("{DEFAULT_ADB_HOST}:{port}")
}

/// Parses the 4-hex-digit response of `host:version` (e.g. `"0029"` -> `41`).
pub fn parse_server_version_hex(raw: &str) -> AdbResult<u32> {
    let trimmed = raw.trim();
    u32::from_str_radix(trimmed, 16).map_err(|_| AdbError::Protocol {
        context: "host:version".to_string(),
        detail: format!("invalid hex protocol version '{trimmed}'"),
    })
}

/// Locates an already-installed `adb` binary without downloading external files.
pub fn discover_adb_binary(custom_path: Option<&Path>) -> Option<PathBuf> {
    if let Some(custom) = custom_path
        && custom.is_file()
    {
        return Some(custom.to_path_buf());
    }

    let exe_name = if cfg!(target_os = "windows") {
        "adb.exe"
    } else {
        "adb"
    };

    // 1. Sibling to current executable or bundled `platform-tools/`
    if let Ok(cur_exe) = std::env::current_exe()
        && let Some(dir) = cur_exe.parent()
    {
        let direct = dir.join(exe_name);
        if direct.is_file() {
            return Some(direct);
        }
        let bundled = dir.join("platform-tools").join(exe_name);
        if bundled.is_file() {
            return Some(bundled);
        }
    }

    // 2. AppDock managed tools directory
    if let Some(managed) = appdock_managed_adb_path(exe_name)
        && managed.is_file()
    {
        return Some(managed);
    }

    // 3. System PATH
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    // 4. Standard Android SDK & package-manager locations
    standard_sdk_adb_candidates(exe_name)
        .into_iter()
        .find(|candidate| candidate.is_file())
}

fn appdock_managed_adb_path(exe_name: &str) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let base = std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)?;
        Some(
            base.join("AppDock")
                .join("tools")
                .join("platform-tools")
                .join(exe_name),
        )
    }
    #[cfg(not(target_os = "windows"))]
    {
        let base = std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .filter(|v| !v.is_empty())
                    .map(|h| PathBuf::from(h).join(".local").join("share"))
            })?;
        Some(
            base.join("appdock")
                .join("tools")
                .join("platform-tools")
                .join(exe_name),
        )
    }
}

fn standard_sdk_adb_candidates(exe_name: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for env_key in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Some(root) = std::env::var_os(env_key).filter(|v| !v.is_empty()) {
            out.push(PathBuf::from(root).join("platform-tools").join(exe_name));
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            out.push(
                PathBuf::from(local)
                    .join("Android")
                    .join("Sdk")
                    .join("platform-tools")
                    .join(exe_name),
            );
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            out.push(
                PathBuf::from(home)
                    .join("Library")
                    .join("Android")
                    .join("sdk")
                    .join("platform-tools")
                    .join(exe_name),
            );
        }
        out.push(PathBuf::from("/opt/homebrew/bin").join(exe_name));
        out.push(PathBuf::from("/usr/local/bin").join(exe_name));
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            out.push(
                PathBuf::from(home)
                    .join("Android")
                    .join("Sdk")
                    .join("platform-tools")
                    .join(exe_name),
            );
        }
        out.push(PathBuf::from("/usr/bin").join(exe_name));
        out.push(PathBuf::from("/usr/local/bin").join(exe_name));
    }
    out
}

/// Starts the local ADB server using `adb start-server` without creating a console window
/// on Windows. Only called when no server is listening on the target port.
pub(crate) async fn start_local_adb_server(adb_bin: &Path, port: Option<u16>) -> AdbResult<()> {
    info!(path = %adb_bin.display(), "Starting local ADB daemon");
    let mut cmd = tokio::process::Command::new(adb_bin);
    if let Some(p) = port {
        cmd.env("ANDROID_ADB_SERVER_PORT", p.to_string());
    }
    cmd.arg("start-server")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = tokio::time::timeout(Duration::from_secs(10), cmd.output())
        .await
        .map_err(|_| AdbError::ServerStartFailed("timed out running adb start-server".into()))?
        .map_err(|e| {
            AdbError::ServerStartFailed(format!("failed spawning adb start-server: {e}"))
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(AdbError::ServerStartFailed(format!(
            "adb start-server exited with {}: {}",
            output.status, stderr
        )));
    }
    debug!("Local ADB daemon started cleanly");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_and_invalid_hex_server_versions() {
        assert_eq!(parse_server_version_hex("0029").ok(), Some(41));
        assert_eq!(parse_server_version_hex("0027\n").ok(), Some(39));
        assert!(parse_server_version_hex("zzzz").is_err());
        assert!(parse_server_version_hex("").is_err());
    }
}
