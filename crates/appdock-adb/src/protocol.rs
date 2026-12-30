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
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_util::sync::CancellationToken;

pub const SHELL_V2_ID_STDIN: u8 = 0;
pub const SHELL_V2_ID_STDOUT: u8 = 1;
pub const SHELL_V2_ID_STDERR: u8 = 2;
pub const SHELL_V2_ID_EXIT: u8 = 3;
pub const SHELL_V2_ID_CLOSE_STDIN: u8 = 4;

/// Hard per-frame packet cap for ADB `shell,v2` frames (prevents oversized single-frame allocation).
pub const SHELL_V2_MAX_PACKET_BYTES: usize = 1024 * 1024;
/// Default stderr byte cap for binary `shell_bytes` calls (`64 KiB`).
pub const SHELL_BYTES_MAX_STDERR_BYTES: usize = 64 * 1024;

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

/// Binary-safe result of running a remote command via ADB `shell,v2,raw:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellBytesOutput {
    pub stdout: Vec<u8>,
    pub stderr: String,
    pub exit_code: i32,
}

impl ShellBytesOutput {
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

/// Reads an ADB `shell,v2` framed stream into raw binary `stdout` + bounded `stderr`,
/// enforcing per-frame and cumulative byte caps **before** allocating packet buffers.
pub(crate) async fn read_shell_v2_bytes_from<R: AsyncRead + Unpin>(
    stream: &mut R,
    max_stdout_bytes: usize,
    max_stderr_bytes: usize,
    context: &str,
) -> AdbResult<ShellBytesOutput> {
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut packet_buf = Vec::new();
    let mut exit_code: Option<i32> = None;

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

        // Enforce strict packet-level and stream-level limits BEFORE allocating any memory.
        if payload_len > SHELL_V2_MAX_PACKET_BYTES {
            return Err(AdbError::PayloadLimitExceeded {
                context: format!("shell,v2 packet '{context}'"),
                limit_bytes: SHELL_V2_MAX_PACKET_BYTES as u64,
            });
        }
        match packet_id {
            SHELL_V2_ID_STDOUT => {
                if stdout.len().saturating_add(payload_len) > max_stdout_bytes {
                    return Err(AdbError::PayloadLimitExceeded {
                        context: format!("shell,v2 stdout '{context}'"),
                        limit_bytes: max_stdout_bytes as u64,
                    });
                }
            }
            SHELL_V2_ID_STDERR => {
                if stderr.len().saturating_add(payload_len) > max_stderr_bytes {
                    return Err(AdbError::PayloadLimitExceeded {
                        context: format!("shell,v2 stderr '{context}'"),
                        limit_bytes: max_stderr_bytes as u64,
                    });
                }
            }
            SHELL_V2_ID_EXIT => {
                if payload_len > 16 {
                    return Err(AdbError::PayloadLimitExceeded {
                        context: format!("shell,v2 exit '{context}'"),
                        limit_bytes: 16,
                    });
                }
            }
            _ => {
                if payload_len > 64 * 1024 {
                    return Err(AdbError::PayloadLimitExceeded {
                        context: format!("shell,v2 control '{context}'"),
                        limit_bytes: 64 * 1024,
                    });
                }
            }
        }

        if payload_len > 0 {
            packet_buf.resize(payload_len, 0);
            stream
                .read_exact(&mut packet_buf)
                .await
                .map_err(|source| AdbError::Io {
                    context: format!("read shell,v2 frame payload for '{context}'"),
                    source,
                })?;
        } else {
            packet_buf.clear();
        }

        match packet_id {
            SHELL_V2_ID_STDOUT => {
                stdout.extend_from_slice(&packet_buf);
            }
            SHELL_V2_ID_STDERR => {
                stderr.extend_from_slice(&packet_buf);
            }
            SHELL_V2_ID_EXIT => {
                let code = packet_buf.first().copied().map_or(1, i32::from);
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

    Ok(ShellBytesOutput {
        stdout,
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
        exit_code,
    })
}

/// Reads an ADB `shell,v2` framed stream until `ID_EXIT` or clean EOF.
pub(crate) async fn read_shell_v2_stream(
    stream: &mut TcpStream,
    max_bytes: usize,
    context: &str,
) -> AdbResult<ShellOutput> {
    let raw = read_shell_v2_bytes_from(stream, max_bytes, max_bytes, context).await?;
    Ok(ShellOutput {
        stdout: String::from_utf8_lossy(&raw.stdout).into_owned(),
        stderr: raw.stderr,
        exit_code: raw.exit_code,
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

    #[tokio::test]
    #[allow(clippy::expect_used)]
    async fn shell_v2_bytes_preserves_binary_and_enforces_prealloc_limits() {
        fn push_frame(dst: &mut Vec<u8>, id: u8, payload: &[u8]) {
            dst.push(id);
            dst.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            dst.extend_from_slice(payload);
        }

        // Binary payload with NUL, high bytes, CR, LF must pass through untouched
        let mut wire = Vec::new();
        let binary_chunk = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x00, 0xFF];
        push_frame(&mut wire, SHELL_V2_ID_STDOUT, &binary_chunk);
        push_frame(&mut wire, SHELL_V2_ID_STDERR, b"warn");
        push_frame(&mut wire, SHELL_V2_ID_EXIT, &[0]);

        let mut cursor = &wire[..];
        let out = read_shell_v2_bytes_from(&mut cursor, 1024, 64, "test")
            .await
            .expect("binary frame should decode");
        assert_eq!(out.stdout, binary_chunk);
        assert_eq!(out.stderr, "warn");
        assert_eq!(out.exit_code, 0);

        // Oversized single-packet header (claiming 2 GiB) MUST be rejected before allocation!
        let mut malicious = Vec::new();
        malicious.push(SHELL_V2_ID_STDOUT);
        malicious.extend_from_slice(&(u32::MAX / 2).to_le_bytes());
        let mut cur_mal = &malicious[..];
        let err = read_shell_v2_bytes_from(&mut cur_mal, 4096, 64, "malicious")
            .await
            .expect_err("oversized packet header must fail before allocation");
        assert!(matches!(err, AdbError::PayloadLimitExceeded { .. }));

        // Stderr limit enforced independently of stdout limit
        let mut big_err = Vec::new();
        push_frame(&mut big_err, SHELL_V2_ID_STDERR, &[b'e'; 100]);
        push_frame(&mut big_err, SHELL_V2_ID_EXIT, &[1]);
        let mut cur_err = &big_err[..];
        let err = read_shell_v2_bytes_from(&mut cur_err, 4096, 32, "stderr-cap")
            .await
            .expect_err("stderr exceeding cap must fail");
        assert!(matches!(err, AdbError::PayloadLimitExceeded { .. }));
    }
}
