//! Pure-Rust async ADB smart-socket client and `AdbTransport` abstraction.
//!
//! Selected framing helpers adapted from iDock (`crates/idock-android/src/adb.rs`,
//! MIT OR Apache-2.0).

use crate::error::{AdbError, AdbResult};
use crate::limits::AdbLimits;
use crate::protocol::{
    AdbDeviceEntry, DeviceFeatures, LEGACY_EXIT_SENTINEL, SHELL_BYTES_MAX_STDERR_BYTES,
    ShellBytesOutput, ShellOutput, parse_devices_l, parse_features, parse_legacy_shell_output,
    read_adb_length_prefixed, read_bounded_to_end, read_shell_v2_bytes_from, read_shell_v2_stream,
    run_with_timeout_and_cancel, send_command,
};
use crate::server::{
    AdbServerInfo, AdbServerOwnership, MIN_SUPPORTED_ADB_PROTOCOL_VERSION, discover_adb_binary,
    parse_server_version_hex, resolve_adb_addr, start_local_adb_server,
};
use crate::sync::{
    RemoteStat, TransferProgress, sync_recv_file_on_stream, sync_send_file_on_stream,
    sync_stat_on_stream,
};
use async_trait::async_trait;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tracing::{debug, warn};

/// Abstract transport interface consumed by higher crates (`appdock-android`, tests).
#[async_trait]
pub trait AdbTransport: Send + Sync {
    async fn ensure_server_ready(&self) -> AdbResult<AdbServerInfo>;
    async fn list_devices(&self) -> AdbResult<Vec<AdbDeviceEntry>>;
    async fn device_features(&self, serial: &str) -> AdbResult<DeviceFeatures>;
    async fn shell(
        &self,
        serial: &str,
        cmd: &str,
        timeout: Option<Duration>,
        cancel: CancellationToken,
    ) -> AdbResult<ShellOutput>;
    /// Executes a binary-safe remote command via ADB `shell,v2,raw:` with explicit stdout byte cap.
    /// Default implementation returns unsupported so existing test mocks remain unaffected.
    async fn shell_bytes(
        &self,
        _serial: &str,
        cmd: &str,
        _max_stdout_bytes: usize,
        _timeout: Option<Duration>,
        _cancel: CancellationToken,
    ) -> AdbResult<ShellBytesOutput> {
        Err(AdbError::CommandFailed {
            command: cmd.to_string(),
            reason: "shell_bytes is not implemented for this transport".to_string(),
        })
    }
    async fn sync_stat(&self, serial: &str, remote_path: &str) -> AdbResult<Option<RemoteStat>>;
    async fn sync_send_file(
        &self,
        serial: &str,
        local_path: &Path,
        remote_path: &str,
        unix_mode: u32,
        cancel: CancellationToken,
    ) -> AdbResult<u64>;
    async fn sync_recv_file(
        &self,
        serial: &str,
        remote_path: &str,
        local_path: &Path,
        cancel: CancellationToken,
    ) -> AdbResult<u64>;
}

/// Pure-Rust ADB smart-socket client speaking directly to the local ADB server TCP port.
#[derive(Debug, Clone)]
pub struct AdbClient {
    addr: String,
    custom_adb_path: Option<PathBuf>,
    limits: AdbLimits,
}

impl Default for AdbClient {
    fn default() -> Self {
        Self::new(resolve_adb_addr(), None, AdbLimits::default())
    }
}

impl AdbClient {
    pub fn new(
        addr: impl Into<String>,
        custom_adb_path: Option<PathBuf>,
        limits: AdbLimits,
    ) -> Self {
        Self {
            addr: addr.into(),
            custom_adb_path,
            limits,
        }
    }

    pub fn addr(&self) -> &str {
        &self.addr
    }

    pub fn limits(&self) -> &AdbLimits {
        &self.limits
    }

    fn parsed_port(&self) -> Option<u16> {
        self.addr
            .rsplit_once(':')
            .and_then(|(_, p)| p.parse::<u16>().ok())
    }

    /// Checks whether an ADB server is currently listening without spawning any process.
    pub async fn is_server_running(&self) -> bool {
        tokio::time::timeout(self.limits.connect_timeout, TcpStream::connect(&self.addr))
            .await
            .is_ok_and(|res| res.is_ok())
    }

    /// Connects to an existing ADB server or starts one on demand if none is listening.
    ///
    /// **Non-interference guarantee**: Never kills or restarts an already-running server.
    pub async fn ensure_server_ready(&self) -> AdbResult<AdbServerInfo> {
        let discovered_bin = discover_adb_binary(self.custom_adb_path.as_deref());
        let ownership = if self.is_server_running().await {
            AdbServerOwnership::ExternalRunning
        } else {
            let Some(ref adb_bin) = discovered_bin else {
                return Err(AdbError::BinaryNotFound);
            };
            start_local_adb_server(adb_bin, self.parsed_port()).await?;
            if !self.is_server_running().await {
                return Err(AdbError::ServerStartFailed(format!(
                    "ADB server still unreachable at {} after start-server",
                    self.addr
                )));
            }
            AdbServerOwnership::StartedByAppDock
        };

        let protocol_version = self.server_version().await?;
        if protocol_version < MIN_SUPPORTED_ADB_PROTOCOL_VERSION {
            return Err(AdbError::IncompatibleServerVersion {
                addr: self.addr.clone(),
                actual: protocol_version,
                min_supported: MIN_SUPPORTED_ADB_PROTOCOL_VERSION,
            });
        }

        Ok(AdbServerInfo {
            addr: self.addr.clone(),
            protocol_version,
            binary_path: discovered_bin,
            ownership,
        })
    }

    async fn connect_raw(&self) -> AdbResult<TcpStream> {
        let stream =
            tokio::time::timeout(self.limits.connect_timeout, TcpStream::connect(&self.addr))
                .await
                .map_err(|_| AdbError::ServerUnreachable {
                    addr: self.addr.clone(),
                    detail: format!("connect timeout ({:?})", self.limits.connect_timeout),
                })?
                .map_err(|e| AdbError::ServerUnreachable {
                    addr: self.addr.clone(),
                    detail: e.to_string(),
                })?;
        let _ = stream.set_nodelay(true);
        Ok(stream)
    }

    /// Sends a host service query and reads its 4-hex-char length-prefixed response.
    pub async fn host_query(&self, cmd: &str) -> AdbResult<String> {
        let cancel = CancellationToken::new();
        let mut stream = self.connect_raw().await?;
        send_command(&mut stream, cmd, &self.limits, &cancel).await?;
        run_with_timeout_and_cancel(
            read_adb_length_prefixed(&mut stream, self.limits.max_host_payload_bytes, cmd),
            self.limits.protocol_timeout,
            &cancel,
            cmd,
        )
        .await
    }

    /// Queries the ADB server protocol version (`host:version`, e.g. `41` for `0029`).
    pub async fn server_version(&self) -> AdbResult<u32> {
        let raw = self.host_query("host:version").await?;
        parse_server_version_hex(&raw)
    }

    /// Lists all attached USB and Wireless devices via `host:devices-l`.
    pub async fn list_devices(&self) -> AdbResult<Vec<AdbDeviceEntry>> {
        let raw = self.host_query("host:devices-l").await?;
        Ok(parse_devices_l(&raw))
    }

    /// Opens a persistent `host:track-devices-l` push stream from the ADB server so
    /// device attach/detach/auth changes arrive immediately without polling.
    pub async fn track_devices(
        &self,
        cancel: CancellationToken,
    ) -> AdbResult<mpsc::Receiver<AdbResult<Vec<AdbDeviceEntry>>>> {
        let mut stream = self.connect_raw().await?;
        send_command(&mut stream, "host:track-devices-l", &self.limits, &cancel).await?;

        let (tx, rx) = mpsc::channel(16);
        let max_payload = self.limits.max_host_payload_bytes;

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    biased;
                    () = cancel.cancelled() => {
                        debug!("ADB track-devices-l stream cancelled cleanly");
                        break;
                    }
                    res = read_adb_length_prefixed(&mut stream, max_payload, "host:track-devices-l") => {
                        match res {
                            Ok(raw) => {
                                let entries = parse_devices_l(&raw);
                                if tx.send(Ok(entries)).await.is_err() {
                                    break;
                                }
                            }
                            Err(e) => {
                                let _ = tx.send(Err(e)).await;
                                break;
                            }
                        }
                    }
                }
            }
        });

        Ok(rx)
    }

    /// Queries negotiated ADB features for `serial` (`host-serial:<serial>:features`).
    pub async fn device_features(&self, serial: &str) -> AdbResult<DeviceFeatures> {
        let cmd = format!("host-serial:{serial}:features");
        match self.host_query(&cmd).await {
            Ok(raw) => Ok(parse_features(&raw)),
            Err(AdbError::CommandFailed { .. }) => {
                // Fallback to host:features if older daemon rejects host-serial form.
                let raw = self.host_query("host:features").await?;
                Ok(parse_features(&raw))
            }
            Err(e) => Err(e),
        }
    }

    /// Opens a dedicated transport stream bound to `serial`.
    pub async fn open_transport(
        &self,
        serial: &str,
        cancel: &CancellationToken,
    ) -> AdbResult<TcpStream> {
        if serial.trim().is_empty() {
            return Err(AdbError::InvalidArgument(
                "device serial must not be empty".to_string(),
            ));
        }
        let mut stream = self.connect_raw().await?;
        send_command(
            &mut stream,
            &format!("host:transport:{serial}"),
            &self.limits,
            cancel,
        )
        .await?;
        Ok(stream)
    }

    /// Runs `cmd` via ADB `shell,v2,raw:` and returns raw binary `stdout` bytes with separate
    /// `stdout` and `stderr` bounds. Never falls back to legacy PTY `shell:` so binary streams
    /// are never corrupted by `\r\n` translation.
    pub async fn shell_bytes(
        &self,
        serial: &str,
        cmd: &str,
        max_stdout_bytes: usize,
        timeout: Option<Duration>,
        cancel: &CancellationToken,
    ) -> AdbResult<ShellBytesOutput> {
        let mut stream = self.open_transport(serial, cancel).await?;
        send_command(
            &mut stream,
            &format!("shell,v2,raw:{cmd}"),
            &self.limits,
            cancel,
        )
        .await?;
        run_with_timeout_and_cancel(
            read_shell_v2_bytes_from(
                &mut stream,
                max_stdout_bytes,
                SHELL_BYTES_MAX_STDERR_BYTES,
                cmd,
            ),
            timeout.unwrap_or(self.limits.default_shell_timeout),
            cancel,
            cmd,
        )
        .await
    }

    /// Runs `cmd` via ADB `shell,v2,raw:` (separate stdout/stderr and exact exit code).
    pub async fn shell_v2(
        &self,
        serial: &str,
        cmd: &str,
        timeout: Option<Duration>,
        cancel: &CancellationToken,
    ) -> AdbResult<ShellOutput> {
        let mut stream = self.open_transport(serial, cancel).await?;
        send_command(
            &mut stream,
            &format!("shell,v2,raw:{cmd}"),
            &self.limits,
            cancel,
        )
        .await?;
        run_with_timeout_and_cancel(
            read_shell_v2_stream(&mut stream, self.limits.max_shell_output_bytes, cmd),
            timeout.unwrap_or(self.limits.default_shell_timeout),
            cancel,
            cmd,
        )
        .await
    }

    /// Runs `cmd` via legacy `shell:` wrapped with an exit-code sentinel.
    pub async fn shell_legacy(
        &self,
        serial: &str,
        cmd: &str,
        timeout: Option<Duration>,
        cancel: &CancellationToken,
    ) -> AdbResult<ShellOutput> {
        let mut stream = self.open_transport(serial, cancel).await?;
        let wrapped = format!("{cmd}; printf '\\n{LEGACY_EXIT_SENTINEL}%d\\n' $?");
        send_command(
            &mut stream,
            &format!("shell:{wrapped}"),
            &self.limits,
            cancel,
        )
        .await?;
        let bytes = run_with_timeout_and_cancel(
            read_bounded_to_end(&mut stream, self.limits.max_shell_output_bytes, cmd),
            timeout.unwrap_or(self.limits.default_shell_timeout),
            cancel,
            cmd,
        )
        .await?;
        let raw = String::from_utf8_lossy(&bytes);
        Ok(parse_legacy_shell_output(&raw))
    }

    /// Executes a shell command on `serial`, preferring `shell,v2,raw:` and transparently
    /// falling back to legacy `shell:` (with exit-code sentinel) when `shell,v2` is unsupported.
    pub async fn shell(
        &self,
        serial: &str,
        cmd: &str,
        timeout: Option<Duration>,
        cancel: CancellationToken,
    ) -> AdbResult<ShellOutput> {
        match self.shell_v2(serial, cmd, timeout, &cancel).await {
            Ok(out) => Ok(out),
            Err(AdbError::CommandFailed { reason, .. })
                if is_shell_v2_unsupported_reason(&reason) =>
            {
                warn!(
                    serial,
                    reason, "Device/server rejected shell,v2; falling back to legacy shell"
                );
                self.shell_legacy(serial, cmd, timeout, &cancel).await
            }
            Err(e) => Err(e),
        }
    }

    /// Queries remote file metadata (`STA2` when supported, otherwise `STAT`).
    pub async fn sync_stat(
        &self,
        serial: &str,
        remote_path: &str,
    ) -> AdbResult<Option<RemoteStat>> {
        let cancel = CancellationToken::new();
        let use_v2 = self.device_features(serial).await.is_ok_and(|f| f.stat_v2);
        let mut stream = self.open_transport(serial, &cancel).await?;
        send_command(&mut stream, "sync:", &self.limits, &cancel).await?;
        sync_stat_on_stream(&mut stream, remote_path, use_v2, &self.limits, &cancel).await
    }

    /// Streams `local_path` to `remote_path` via ADB `sync:SEND` with progress callback.
    pub async fn sync_send_file_with_progress<F>(
        &self,
        serial: &str,
        local_path: &Path,
        remote_path: &str,
        unix_mode: u32,
        cancel: CancellationToken,
        on_progress: F,
    ) -> AdbResult<u64>
    where
        F: FnMut(TransferProgress),
    {
        let mut stream = self.open_transport(serial, &cancel).await?;
        send_command(&mut stream, "sync:", &self.limits, &cancel).await?;
        sync_send_file_on_stream(
            &mut stream,
            local_path,
            remote_path,
            unix_mode,
            &self.limits,
            &cancel,
            on_progress,
        )
        .await
    }

    /// Streams `remote_path` to `local_path` via ADB `sync:RECV` with progress callback.
    pub async fn sync_recv_file_with_progress<F>(
        &self,
        serial: &str,
        remote_path: &str,
        local_path: &Path,
        cancel: CancellationToken,
        on_progress: F,
    ) -> AdbResult<u64>
    where
        F: FnMut(TransferProgress),
    {
        let expected_size = self
            .sync_stat(serial, remote_path)
            .await
            .ok()
            .flatten()
            .map(|s| s.size);
        let mut stream = self.open_transport(serial, &cancel).await?;
        send_command(&mut stream, "sync:", &self.limits, &cancel).await?;
        sync_recv_file_on_stream(
            &mut stream,
            remote_path,
            local_path,
            expected_size,
            &self.limits,
            &cancel,
            on_progress,
        )
        .await
    }

    /// Connects the local ADB server to a wireless endpoint (`<ip>:<port>`).
    /// Works for both classic TCP/IP (`:5555`) and already-paired Android 11+ TLS ports.
    pub async fn connect_wifi(&self, endpoint: &str) -> AdbResult<String> {
        let ep = endpoint.trim();
        if ep.is_empty() {
            return Err(AdbError::InvalidArgument(
                "wireless endpoint must not be empty".to_string(),
            ));
        }
        let reply = self.host_query(&format!("host:connect:{ep}")).await?;
        let lower = reply.to_ascii_lowercase();
        if lower.contains("cannot") || lower.contains("failed") || lower.contains("unable") {
            return Err(AdbError::WirelessConnectFailed {
                endpoint: ep.to_string(),
                reason: reply,
            });
        }
        Ok(reply)
    }

    /// Disconnects a wireless endpoint from the local ADB server.
    pub async fn disconnect_wifi(&self, endpoint: &str) -> AdbResult<String> {
        let ep = endpoint.trim();
        if ep.is_empty() {
            return Err(AdbError::InvalidArgument(
                "wireless endpoint must not be empty".to_string(),
            ));
        }
        self.host_query(&format!("host:disconnect:{ep}")).await
    }

    /// Explicit user-initiated action: pairs with Android 11+ Wireless Debugging
    /// (`<ip>:<pair_port>` + 6-digit pairing code).
    pub async fn pair_wireless(
        &self,
        pair_endpoint: &str,
        pairing_code: &str,
    ) -> AdbResult<String> {
        let ep = pair_endpoint.trim();
        let code = pairing_code.trim();
        if ep.is_empty() || code.is_empty() {
            return Err(AdbError::InvalidArgument(
                "pair endpoint and pairing code must not be empty".to_string(),
            ));
        }
        let reply = self.host_query(&format!("host:pair:{code}:{ep}")).await?;
        if !reply.to_ascii_lowercase().contains("successfully") {
            return Err(AdbError::WirelessPairingFailed {
                endpoint: ep.to_string(),
                reason: reply,
            });
        }
        Ok(reply)
    }

    /// Explicit user-initiated action: switches a USB-attached Android device to ADB over TCP/IP.
    /// MUST ONLY be invoked when the user explicitly requests enabling wireless TCP/IP mode.
    pub async fn enable_tcpip(&self, usb_serial: &str, port: u16) -> AdbResult<String> {
        if port == 0 {
            return Err(AdbError::InvalidArgument(
                "TCP/IP port must be non-zero".to_string(),
            ));
        }
        let cancel = CancellationToken::new();
        let mut stream = self.open_transport(usb_serial, &cancel).await?;
        send_command(&mut stream, &format!("tcpip:{port}"), &self.limits, &cancel).await?;
        let bytes = run_with_timeout_and_cancel(
            read_bounded_to_end(&mut stream, 4096, "tcpip"),
            Duration::from_secs(3),
            &cancel,
            "tcpip",
        )
        .await
        .unwrap_or_default();
        Ok(String::from_utf8_lossy(&bytes).trim().to_string())
    }
}

fn is_shell_v2_unsupported_reason(reason: &str) -> bool {
    let lower = reason.to_ascii_lowercase();
    lower.contains("unknown")
        || lower.contains("unsupported")
        || lower.contains("closed")
        || lower.contains("shell,v2")
        || lower.contains("invalid")
}

#[async_trait]
impl AdbTransport for AdbClient {
    async fn ensure_server_ready(&self) -> AdbResult<AdbServerInfo> {
        Self::ensure_server_ready(self).await
    }

    async fn list_devices(&self) -> AdbResult<Vec<AdbDeviceEntry>> {
        Self::list_devices(self).await
    }

    async fn device_features(&self, serial: &str) -> AdbResult<DeviceFeatures> {
        Self::device_features(self, serial).await
    }

    async fn shell(
        &self,
        serial: &str,
        cmd: &str,
        timeout: Option<Duration>,
        cancel: CancellationToken,
    ) -> AdbResult<ShellOutput> {
        Self::shell(self, serial, cmd, timeout, cancel).await
    }

    async fn shell_bytes(
        &self,
        serial: &str,
        cmd: &str,
        max_stdout_bytes: usize,
        timeout: Option<Duration>,
        cancel: CancellationToken,
    ) -> AdbResult<ShellBytesOutput> {
        Self::shell_bytes(self, serial, cmd, max_stdout_bytes, timeout, &cancel).await
    }

    async fn sync_stat(&self, serial: &str, remote_path: &str) -> AdbResult<Option<RemoteStat>> {
        Self::sync_stat(self, serial, remote_path).await
    }

    async fn sync_send_file(
        &self,
        serial: &str,
        local_path: &Path,
        remote_path: &str,
        unix_mode: u32,
        cancel: CancellationToken,
    ) -> AdbResult<u64> {
        self.sync_send_file_with_progress(
            serial,
            local_path,
            remote_path,
            unix_mode,
            cancel,
            |_| {},
        )
        .await
    }

    async fn sync_recv_file(
        &self,
        serial: &str,
        remote_path: &str,
        local_path: &Path,
        cancel: CancellationToken,
    ) -> AdbResult<u64> {
        self.sync_recv_file_with_progress(serial, remote_path, local_path, cancel, |_| {})
            .await
    }
}
