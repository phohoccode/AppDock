//! Wire-protocol framing, device-list parsing, feature parsing, and `shell,v2` decoding.
//!
//! Framing helpers and `parse_devices_l` are selectively adapted from iDock
//! (`crates/idock-android/src/adb.rs`, MIT OR Apache-2.0) and extended with
//! bounded reads, cooperative cancellation, `host:features`, and ADB `shell,v2`.

use crate::error::{AdbError, AdbResult};
use crate::limits::AdbLimits;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_util::sync::CancellationToken;

pub const SHELL_V2_ID_STDIN: u8 = 0;
pub const SHELL_V2_ID_STDOUT: u8 = 1;
pub const SHELL_V2_ID_STDERR: u8 = 2;
pub const SHELL_V2_ID_EXIT: u8 = 3;
pub const SHELL_V2_ID_CLOSE_STDIN: u8 = 4;

pub const LEGACY_EXIT_SENTINEL: &str = "__APPDOCK_RC__:";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AdbDeviceState {
    Device,
    Unauthorized,
    Offline,
    Recovery,
    Sideload,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AdbConnectionKind {
    Usb,
    WifiTcpIp,
    WifiTls,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdbDeviceEntry {
    pub serial: String,
    pub state: AdbDeviceState,
    pub connection: AdbConnectionKind,
    pub model: Option<String>,
    pub device_codename: Option<String>,
    pub product: Option<String>,
    pub transport_id: Option<String>,
}

/// Capabilities reported by ADB `host:features` / `host-serial:<serial>:features`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct DeviceFeatures {
    pub shell_v2: bool,
    pub stat_v2: bool,
    pub sendrecv_v2: bool,
    pub abb_exec: bool,
    pub raw: BTreeSet<String>,
}

/// Structured result of running a remote shell command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub used_v2: bool,
}

impl ShellOutput {
    pub fn is_success(&self) -> bool {
        self.exit_code == 0
    }
}

pub(crate) async fn run_with_timeout_and_cancel<T, F>(
    fut: F,
    timeout: Duration,
    cancel: &CancellationToken,
    context: &str,
) -> AdbResult<T>
where
    F: std::future::Future<Output = AdbResult<T>>,
{
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(AdbError::Cancelled {
            context: context.to_string(),
        }),
        res = tokio::time::timeout(timeout, fut) => match res {
            Ok(inner) => inner,
            Err(_) => Err(AdbError::Timeout {
                context: context.to_string(),
                timeout,
            }),
        }
    }
}

pub(crate) async fn send_command(
    stream: &mut TcpStream,
    cmd: &str,
    limits: &AdbLimits,
    cancel: &CancellationToken,
) -> AdbResult<()> {
    if cmd.len() > 0xFFFF {
        return Err(AdbError::InvalidArgument(format!(
            "ADB command exceeds 65535-byte protocol limit ({} bytes)",
            cmd.len()
        )));
    }
    let payload = format!("{:04x}{cmd}", cmd.len());
    run_with_timeout_and_cancel(
        async {
            stream
                .write_all(payload.as_bytes())
                .await
                .map_err(|source| AdbError::Io {
                    context: format!("write ADB command '{cmd}'"),
                    source,
                })?;
            read_adb_status(stream, cmd, limits.max_host_payload_bytes).await
        },
        limits.protocol_timeout,
        cancel,
        cmd,
    )
    .await
}

pub(crate) async fn read_adb_status(
    stream: &mut TcpStream,
    cmd: &str,
    max_error_bytes: usize,
) -> AdbResult<()> {
    let mut status = [0u8; 4];
    stream
        .read_exact(&mut status)
        .await
        .map_err(|source| AdbError::Io {
            context: format!("read ADB status for '{cmd}'"),
            source,
        })?;
    if &status == b"OKAY" {
        return Ok(());
    }
    if &status == b"FAIL" {
        let reason = read_adb_length_prefixed(stream, max_error_bytes, cmd)
            .await
            .unwrap_or_else(|_| "unknown ADB failure".to_string());
        return Err(AdbError::CommandFailed {
            command: cmd.to_string(),
            reason,
        });
    }
    Err(AdbError::Protocol {
        context: cmd.to_string(),
        detail: format!(
            "unexpected ADB status {:?}",
            String::from_utf8_lossy(&status)
        ),
    })
}

pub(crate) async fn read_adb_length_prefixed(
    stream: &mut TcpStream,
    max_len: usize,
    context: &str,
) -> AdbResult<String> {
    let mut len_hex = [0u8; 4];
    stream
        .read_exact(&mut len_hex)
        .await
        .map_err(|source| AdbError::Io {
            context: format!("read length prefix for '{context}'"),
            source,
        })?;
    let len_str = std::str::from_utf8(&len_hex).map_err(|_| AdbError::Protocol {
        context: context.to_string(),
        detail: "non-UTF-8 hex length prefix".to_string(),
    })?;
    let len = usize::from_str_radix(len_str, 16).map_err(|_| AdbError::Protocol {
        context: context.to_string(),
        detail: format!("invalid hex length '{len_str}'"),
    })?;
    if len > max_len {
        return Err(AdbError::PayloadLimitExceeded {
            context: context.to_string(),
            limit_bytes: max_len as u64,
        });
    }
    let mut buf = vec![0u8; len];
    stream
        .read_exact(&mut buf)
        .await
        .map_err(|source| AdbError::Io {
            context: format!("read {len}-byte payload for '{context}'"),
            source,
        })?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

/// Reads an ADB `shell,v2` framed stream until `ID_EXIT` or clean EOF.
pub(crate) async fn read_shell_v2_stream(
    stream: &mut TcpStream,
    max_bytes: usize,
    context: &str,
) -> AdbResult<ShellOutput> {
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut exit_code: Option<i32> = None;
    let mut total_bytes: usize = 0;

    loop {
        let mut header = [0u8; 5];
        match stream.read_exact(&mut header).await {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(source) => {
                return Err(AdbError::Io {
                    context: format!("read shell,v2 frame header for '{context}'"),
                    source,
                });
            }
        }

        let packet_id = header[0];
        let payload_len = u32::from_le_bytes([header[1], header[2], header[3], header[4]]) as usize;

        if total_bytes.saturating_add(payload_len) > max_bytes {
            return Err(AdbError::PayloadLimitExceeded {
                context: format!("shell,v2 '{context}'"),
                limit_bytes: max_bytes as u64,
            });
        }

        let mut payload = vec![0u8; payload_len];
        if payload_len > 0 {
            stream
                .read_exact(&mut payload)
                .await
                .map_err(|source| AdbError::Io {
                    context: format!("read shell,v2 frame payload for '{context}'"),
                    source,
                })?;
        }

        match packet_id {
            SHELL_V2_ID_STDOUT => {
                total_bytes = total_bytes.saturating_add(payload.len());
                stdout.extend_from_slice(&payload);
            }
            SHELL_V2_ID_STDERR => {
                total_bytes = total_bytes.saturating_add(payload.len());
                stderr.extend_from_slice(&payload);
            }
            SHELL_V2_ID_EXIT => {
                let code = payload.first().copied().map_or(1, i32::from);
                exit_code = Some(code);
                break;
            }
            _ => {
                // Ignore unknown/control packet IDs cleanly.
            }
        }
    }

    let Some(exit_code) = exit_code else {
        return Err(AdbError::Protocol {
            context: format!("shell,v2 '{context}'"),
            detail: "stream closed before receiving EXIT frame (transport disconnected)"
                .to_string(),
        });
    };

    Ok(ShellOutput {
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
        exit_code,
        used_v2: true,
    })
}

/// Reads a bounded legacy `shell:` stream to EOF.
pub(crate) async fn read_bounded_to_end(
    stream: &mut TcpStream,
    max_bytes: usize,
    context: &str,
) -> AdbResult<Vec<u8>> {
    let mut out = Vec::new();
    let mut chunk = vec![0u8; 8192];
    loop {
        let n = stream
            .read(&mut chunk)
            .await
            .map_err(|source| AdbError::Io {
                context: format!("read legacy shell stream for '{context}'"),
                source,
            })?;
        if n == 0 {
            break;
        }
        if out.len().saturating_add(n) > max_bytes {
            return Err(AdbError::PayloadLimitExceeded {
                context: format!("shell '{context}'"),
                limit_bytes: max_bytes as u64,
            });
        }
        out.extend_from_slice(&chunk[..n]);
    }
    Ok(out)
}

/// Parses output from a legacy `shell:` command wrapped with [`LEGACY_EXIT_SENTINEL`].
pub fn parse_legacy_shell_output(raw: &str) -> ShellOutput {
    let normalized = raw.replace("\r\n", "\n");
    if let Some(pos) = normalized.rfind(LEGACY_EXIT_SENTINEL) {
        let body = &normalized[..pos];
        let code_part = normalized[pos + LEGACY_EXIT_SENTINEL.len()..].trim();
        let exit_code = code_part
            .lines()
            .next()
            .and_then(|l| l.trim().parse::<i32>().ok())
            .unwrap_or(-1);
        let cleaned_body = body.strip_suffix('\n').unwrap_or(body).to_string();
        ShellOutput {
            stdout: cleaned_body,
            stderr: String::new(),
            exit_code,
            used_v2: false,
        }
    } else {
        ShellOutput {
            stdout: normalized,
            stderr: String::new(),
            exit_code: -1,
            used_v2: false,
        }
    }
}

/// Parses `host:devices-l` / `host:track-devices-l` payloads into structured entries.
pub fn parse_devices_l(raw: &str) -> Vec<AdbDeviceEntry> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('*') || trimmed.starts_with("List of devices")
        {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(serial) = parts.next() else {
            continue;
        };
        let Some(state_str) = parts.next() else {
            continue;
        };
        let state = match state_str {
            "device" => AdbDeviceState::Device,
            "unauthorized" => AdbDeviceState::Unauthorized,
            "offline" => AdbDeviceState::Offline,
            "recovery" => AdbDeviceState::Recovery,
            "sideload" => AdbDeviceState::Sideload,
            _ => AdbDeviceState::Other,
        };
        let mut model = None;
        let mut device_codename = None;
        let mut product = None;
        let mut transport_id = None;
        for token in parts {
            if let Some(v) = token.strip_prefix("model:") {
                model = Some(v.replace('_', " "));
            } else if let Some(v) = token.strip_prefix("device:") {
                device_codename = Some(v.to_string());
            } else if let Some(v) = token.strip_prefix("product:") {
                product = Some(v.to_string());
            } else if let Some(v) = token.strip_prefix("transport_id:") {
                transport_id = Some(v.to_string());
            }
        }
        let connection = if serial.contains("_adb-tls-connect") {
            AdbConnectionKind::WifiTls
        } else if serial.contains(':') {
            AdbConnectionKind::WifiTcpIp
        } else {
            AdbConnectionKind::Usb
        };
        out.push(AdbDeviceEntry {
            serial: serial.to_string(),
            state,
            connection,
            model,
            device_codename,
            product,
            transport_id,
        });
    }
    out
}

/// Parses comma-separated ADB feature lists (`shell_v2,stat_v2,sendrecv_v2,...`).
pub fn parse_features(raw: &str) -> DeviceFeatures {
    let raw_set: BTreeSet<String> = raw
        .trim()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect();
    DeviceFeatures {
        shell_v2: raw_set.contains("shell_v2"),
        stat_v2: raw_set.contains("stat_v2"),
        sendrecv_v2: raw_set.contains("sendrecv_v2"),
        abb_exec: raw_set.contains("abb_exec"),
        raw: raw_set,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_devices_l_usb_wifi_tls_and_states() {
        let sample = "\
R58M123456A            device product:panther model:Pixel_7 device:panther transport_id:1
192.168.1.42:5555      device product:CPH2251T2 model:CPH2251 device:OP4F83L1 transport_id:2
adb-R58M123456A-abc._adb-tls-connect._tcp device product:panther model:Pixel_7 device:panther transport_id:3
RFCW999999B            unauthorized transport_id:4
OFFLINE123             offline transport_id:5
";
        let devs = parse_devices_l(sample);
        assert_eq!(devs.len(), 5);
        assert_eq!(devs[0].connection, AdbConnectionKind::Usb);
        assert_eq!(devs[0].state, AdbDeviceState::Device);
        assert_eq!(devs[0].model.as_deref(), Some("Pixel 7"));
        assert_eq!(devs[1].connection, AdbConnectionKind::WifiTcpIp);
        assert_eq!(devs[2].connection, AdbConnectionKind::WifiTls);
        assert_eq!(devs[3].state, AdbDeviceState::Unauthorized);
        assert_eq!(devs[4].state, AdbDeviceState::Offline);
    }

    #[test]
    fn parses_features_accurately() {
        let f = parse_features("shell_v2,cmd,stat_v2,ls_v2,abb_exec,sendrecv_v2");
        assert!(f.shell_v2);
        assert!(f.stat_v2);
        assert!(f.sendrecv_v2);
        assert!(f.abb_exec);
    }

    #[test]
    fn parses_legacy_shell_sentinel_cleanly() {
        let raw = "line1\r\nline2\r\n__APPDOCK_RC__:42\r\n";
        let out = parse_legacy_shell_output(raw);
        assert_eq!(out.stdout, "line1\nline2");
        assert_eq!(out.exit_code, 42);
        assert!(!out.used_v2);
    }
}
