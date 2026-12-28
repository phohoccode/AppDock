use std::time::Duration;

/// Safety bounds for ADB smart-socket I/O, preventing unbounded memory growth
/// or hung connections when communicating with untrusted or unresponsive devices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdbLimits {
    /// TCP connect timeout to the local ADB daemon (`127.0.0.1:5037`).
    pub connect_timeout: Duration,
    /// Timeout for short host/protocol commands (`OKAY`/`FAIL`, length headers).
    pub protocol_timeout: Duration,
    /// Default timeout for device shell invocations.
    pub default_shell_timeout: Duration,
    /// Per-read/write I/O timeout during `sync:SEND` and `sync:RECV`.
    pub sync_io_timeout: Duration,
    /// Maximum length-prefixed host payload accepted into memory (default: 4 MiB).
    pub max_host_payload_bytes: usize,
    /// Maximum combined stdout + stderr bytes accepted from a single shell call (default: 16 MiB).
    pub max_shell_output_bytes: usize,
    /// Maximum file size permitted for `sync:SEND` / `sync:RECV` (default: 2 GiB).
    pub max_sync_file_bytes: u64,
    /// Chunk size for ADB `sync:` DATA packets (ADB protocol max is 64 KiB).
    pub sync_chunk_bytes: usize,
}

impl Default for AdbLimits {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_millis(500),
            protocol_timeout: Duration::from_secs(8),
            default_shell_timeout: Duration::from_secs(30),
            sync_io_timeout: Duration::from_secs(30),
            max_host_payload_bytes: 4 * 1024 * 1024,
            max_shell_output_bytes: 16 * 1024 * 1024,
            max_sync_file_bytes: 2 * 1024 * 1024 * 1024,
            sync_chunk_bytes: 64 * 1024,
        }
    }
}
