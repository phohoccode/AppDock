//! Pure-Rust ADB `sync:` file transfer primitives (`STAT`, `STA2`, streaming `SEND` & `RECV`).
//!
//! Designed for bounded memory usage (64 KiB streaming chunks), strict file-size
//! limits, Windows-safe atomic destination replacement, and cooperative cancellation.

use crate::error::{AdbError, AdbResult};
use crate::limits::AdbLimits;
use crate::protocol::run_with_timeout_and_cancel;
use std::path::Path;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_util::sync::CancellationToken;

/// Regular file mode bit (`S_IFREG`, octal `0o100000`) required by `adbd` for `sync:SEND`.
pub const S_IFREG: u32 = 0o100_000;
pub const DEFAULT_FILE_MODE: u32 = S_IFREG | 0o644;

/// Remote file metadata returned by `sync:STAT` or `sync:STA2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemoteStat {
    pub mode: u32,
    pub size: u64,
    pub mtime: i64,
}

/// Progress update emitted during streaming `sync:SEND` and `sync:RECV`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransferProgress {
    pub transferred_bytes: u64,
    pub total_bytes: Option<u64>,
}

/// Queries remote file metadata via `sync:STA2` (64-bit) when `use_stat_v2` is true,
/// falling back to legacy 32-bit `sync:STAT`.
pub(crate) async fn sync_stat_on_stream(
    stream: &mut TcpStream,
    remote_path: &str,
    use_stat_v2: bool,
    limits: &AdbLimits,
    cancel: &CancellationToken,
) -> AdbResult<Option<RemoteStat>> {
    validate_remote_path(remote_path)?;
    let path_bytes = remote_path.as_bytes();
    let cmd_tag: &[u8; 4] = if use_stat_v2 { b"STA2" } else { b"STAT" };

    let mut req = Vec::with_capacity(8 + path_bytes.len());
    req.extend_from_slice(cmd_tag);
    req.extend_from_slice(&(path_bytes.len() as u32).to_le_bytes());
    req.extend_from_slice(path_bytes);

    let res = run_with_timeout_and_cancel(
        async {
            stream
                .write_all(&req)
                .await
                .map_err(|source| AdbError::Io {
                    context: format!("sync {remote_path} stat write"),
                    source,
                })?;

            if use_stat_v2 {
                // STA2 response: 4-byte tag + 68-byte struct = 72 bytes total.
                // Layout (little-endian):
                // [0..4]   "STA2"
                // [4..8]   error (u32, 0 = ok)
                // [8..16]  dev (u64)
                // [16..24] ino (u64)
                // [24..28] mode (u32)
                // [28..32] nlink (u32)
                // [32..36] uid (u32)
                // [36..40] gid (u32)
                // [40..48] size (u64)
                // [48..56] atime (i64)
                // [56..64] mtime (i64)
                // [64..72] ctime (i64)
                let mut resp = [0u8; 72];
                stream
                    .read_exact(&mut resp)
                    .await
                    .map_err(|source| AdbError::Io {
                        context: format!("sync STA2 read for {remote_path}"),
                        source,
                    })?;
                if &resp[0..4] != b"STA2" {
                    return Ok(None);
                }
                let err_code = u32::from_le_bytes([resp[4], resp[5], resp[6], resp[7]]);
                let mode = u32::from_le_bytes([resp[24], resp[25], resp[26], resp[27]]);
                let size = u64::from_le_bytes([
                    resp[40], resp[41], resp[42], resp[43], resp[44], resp[45], resp[46], resp[47],
                ]);
                let mtime = i64::from_le_bytes([
                    resp[56], resp[57], resp[58], resp[59], resp[60], resp[61], resp[62], resp[63],
                ]);
                if err_code != 0 || mode == 0 {
                    Ok(None)
                } else {
                    Ok(Some(RemoteStat { mode, size, mtime }))
                }
            } else {
                let mut resp = [0u8; 16];
                stream
                    .read_exact(&mut resp)
                    .await
                    .map_err(|source| AdbError::Io {
                        context: format!("sync STAT read for {remote_path}"),
                        source,
                    })?;
                if &resp[0..4] != b"STAT" {
                    return Ok(None);
                }
                let mode = u32::from_le_bytes([resp[4], resp[5], resp[6], resp[7]]);
                let size = u32::from_le_bytes([resp[8], resp[9], resp[10], resp[11]]);
                let mtime = u32::from_le_bytes([resp[12], resp[13], resp[14], resp[15]]);
                if mode == 0 {
                    Ok(None)
                } else {
                    Ok(Some(RemoteStat {
                        mode,
                        size: u64::from(size),
                        mtime: i64::from(mtime),
                    }))
                }
            }
        },
        limits.protocol_timeout,
        cancel,
        "sync:stat",
    )
    .await;

    let _ = stream.write_all(b"QUIT\0\0\0\0").await;
    res
}

/// Streams a local file to `remote_path` via ADB `sync:SEND` using bounded 64 KiB chunks.
pub(crate) async fn sync_send_file_on_stream<F>(
    stream: &mut TcpStream,
    local_path: &Path,
    remote_path: &str,
    unix_mode: u32,
    limits: &AdbLimits,
    cancel: &CancellationToken,
    mut on_progress: F,
) -> AdbResult<u64>
where
    F: FnMut(TransferProgress),
{
    validate_remote_path(remote_path)?;
    let meta = tokio::fs::metadata(local_path)
        .await
        .map_err(|source| AdbError::Io {
            context: format!("stat local file '{}'", local_path.display()),
            source,
        })?;
    let file_size = meta.len();
    if file_size > limits.max_sync_file_bytes {
        return Err(AdbError::PayloadLimitExceeded {
            context: format!("sync:SEND '{}'", local_path.display()),
            limit_bytes: limits.max_sync_file_bytes,
        });
    }

    let mut file = tokio::fs::File::open(local_path)
        .await
        .map_err(|source| AdbError::Io {
            context: format!("open local file '{}'", local_path.display()),
            source,
        })?;

    // Ensure regular-file mode bits are set so adbd honors permissions.
    let effective_mode = if unix_mode & 0o170_000 == 0 {
        S_IFREG | unix_mode
    } else {
        unix_mode
    };
    let spec = format!("{remote_path},{effective_mode}");
    let spec_bytes = spec.as_bytes();
    let mut hdr = Vec::with_capacity(8 + spec_bytes.len());
    hdr.extend_from_slice(b"SEND");
    hdr.extend_from_slice(&(spec_bytes.len() as u32).to_le_bytes());
    hdr.extend_from_slice(spec_bytes);

    run_with_timeout_and_cancel(
        async {
            stream.write_all(&hdr).await.map_err(|source| AdbError::Io {
                context: format!("sync:SEND header for {remote_path}"),
                source,
            })
        },
        limits.sync_io_timeout,
        cancel,
        "sync:SEND header",
    )
    .await?;

    let chunk_cap = limits.sync_chunk_bytes.clamp(1024, 64 * 1024);
    let mut buf = vec![0u8; chunk_cap];
    let mut sent: u64 = 0;

    loop {
        if cancel.is_cancelled() {
            let _ = stream.write_all(b"QUIT\0\0\0\0").await;
            return Err(AdbError::Cancelled {
                context: format!("sync:SEND {remote_path}"),
            });
        }

        let n = file.read(&mut buf).await.map_err(|source| AdbError::Io {
            context: format!("read local file '{}'", local_path.display()),
            source,
        })?;
        if n == 0 {
            break;
        }
        if sent.saturating_add(n as u64) > limits.max_sync_file_bytes {
            let _ = stream.write_all(b"QUIT\0\0\0\0").await;
            return Err(AdbError::PayloadLimitExceeded {
                context: format!("sync:SEND {remote_path}"),
                limit_bytes: limits.max_sync_file_bytes,
            });
        }

        let mut ch = [0u8; 8];
        ch[0..4].copy_from_slice(b"DATA");
        ch[4..8].copy_from_slice(&(n as u32).to_le_bytes());

        run_with_timeout_and_cancel(
            async {
                stream.write_all(&ch).await.map_err(|source| AdbError::Io {
                    context: format!("sync:SEND DATA header for {remote_path}"),
                    source,
                })?;
                stream
                    .write_all(&buf[..n])
                    .await
                    .map_err(|source| AdbError::Io {
                        context: format!("sync:SEND DATA body for {remote_path}"),
                        source,
                    })
            },
            limits.sync_io_timeout,
            cancel,
            "sync:SEND chunk",
        )
        .await?;

        sent = sent.saturating_add(n as u64);
        on_progress(TransferProgress {
            transferred_bytes: sent,
            total_bytes: Some(file_size),
        });
    }

    let mtime = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as u32);
    let mut done = [0u8; 8];
    done[0..4].copy_from_slice(b"DONE");
    done[4..8].copy_from_slice(&mtime.to_le_bytes());

    let reply = run_with_timeout_and_cancel(
        async {
            stream
                .write_all(&done)
                .await
                .map_err(|source| AdbError::Io {
                    context: format!("sync:SEND DONE for {remote_path}"),
                    source,
                })?;
            let mut status = [0u8; 8];
            stream
                .read_exact(&mut status)
                .await
                .map_err(|source| AdbError::Io {
                    context: format!("sync:SEND reply for {remote_path}"),
                    source,
                })?;
            if &status[0..4] == b"OKAY" {
                Ok(())
            } else {
                let err_len =
                    u32::from_le_bytes([status[4], status[5], status[6], status[7]]) as usize;
                let mut msg = vec![0u8; err_len.min(1024)];
                if !msg.is_empty() {
                    let _ = stream.read_exact(&mut msg).await;
                }
                Err(AdbError::CommandFailed {
                    command: format!("sync:SEND {remote_path}"),
                    reason: String::from_utf8_lossy(&msg).into_owned(),
                })
            }
        },
        limits.sync_io_timeout,
        cancel,
        "sync:SEND finalize",
    )
    .await;

    let _ = stream.write_all(b"QUIT\0\0\0\0").await;
    reply?;
    Ok(sent)
}

/// Streams a remote file from `remote_path` to `local_path` via ADB `sync:RECV`.
/// Writes to a sibling temporary file first, then atomically renames into place
/// so interrupted transfers never corrupt an existing local file.
pub(crate) async fn sync_recv_file_on_stream<F>(
    stream: &mut TcpStream,
    remote_path: &str,
    local_path: &Path,
    expected_total_bytes: Option<u64>,
    limits: &AdbLimits,
    cancel: &CancellationToken,
    mut on_progress: F,
) -> AdbResult<u64>
where
    F: FnMut(TransferProgress),
{
    validate_remote_path(remote_path)?;
    let parent = local_path.parent().ok_or_else(|| {
        AdbError::InvalidArgument(format!(
            "local destination '{}' has no parent directory",
            local_path.display()
        ))
    })?;
    tokio::fs::create_dir_all(parent)
        .await
        .map_err(|source| AdbError::Io {
            context: format!("create parent dir '{}'", parent.display()),
            source,
        })?;

    let file_name = local_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("appdock_recv");
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    let tmp_path = parent.join(format!(".{file_name}.tmp.{}.{nanos}", std::process::id()));

    let result = recv_into_temp(
        stream,
        remote_path,
        &tmp_path,
        expected_total_bytes,
        limits,
        cancel,
        &mut on_progress,
    )
    .await;

    let _ = stream.write_all(b"QUIT\0\0\0\0").await;

    match result {
        Ok(total) => {
            replace_file_atomically(&tmp_path, local_path).await?;
            Ok(total)
        }
        Err(e) => {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            Err(e)
        }
    }
}

async fn recv_into_temp<F>(
    stream: &mut TcpStream,
    remote_path: &str,
    tmp_path: &Path,
    expected_total_bytes: Option<u64>,
    limits: &AdbLimits,
    cancel: &CancellationToken,
    on_progress: &mut F,
) -> AdbResult<u64>
where
    F: FnMut(TransferProgress),
{
    let mut out_file = tokio::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(tmp_path)
        .await
        .map_err(|source| AdbError::Io {
            context: format!("create temp file '{}'", tmp_path.display()),
            source,
        })?;

    let path_bytes = remote_path.as_bytes();
    let mut req = Vec::with_capacity(8 + path_bytes.len());
    req.extend_from_slice(b"RECV");
    req.extend_from_slice(&(path_bytes.len() as u32).to_le_bytes());
    req.extend_from_slice(path_bytes);

    run_with_timeout_and_cancel(
        async {
            stream.write_all(&req).await.map_err(|source| AdbError::Io {
                context: format!("sync:RECV request for {remote_path}"),
                source,
            })
        },
        limits.sync_io_timeout,
        cancel,
        "sync:RECV request",
    )
    .await?;

    let mut received: u64 = 0;
    let mut chunk_buf = Vec::new();

    loop {
        let mut hdr = [0u8; 8];
        run_with_timeout_and_cancel(
            async {
                stream
                    .read_exact(&mut hdr)
                    .await
                    .map_err(|source| AdbError::Io {
                        context: format!("sync:RECV packet header for {remote_path}"),
                        source,
                    })
            },
            limits.sync_io_timeout,
            cancel,
            "sync:RECV header",
        )
        .await?;

        let tag = &hdr[0..4];
        let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;

        if tag == b"DATA" {
            // Guard against malicious/corrupt huge DATA chunk headers (ADB spec max is 64 KiB,
            // allow up to 1 MiB for defensive compatibility with custom servers).
            if len > 1024 * 1024 {
                return Err(AdbError::PayloadLimitExceeded {
                    context: format!("sync:RECV chunk for {remote_path}"),
                    limit_bytes: 1024 * 1024,
                });
            }
            if received.saturating_add(len as u64) > limits.max_sync_file_bytes {
                return Err(AdbError::PayloadLimitExceeded {
                    context: format!("sync:RECV {remote_path}"),
                    limit_bytes: limits.max_sync_file_bytes,
                });
            }
            chunk_buf.resize(len, 0);
            run_with_timeout_and_cancel(
                async {
                    stream
                        .read_exact(&mut chunk_buf)
                        .await
                        .map_err(|source| AdbError::Io {
                            context: format!("sync:RECV DATA body for {remote_path}"),
                            source,
                        })
                },
                limits.sync_io_timeout,
                cancel,
                "sync:RECV data",
            )
            .await?;

            out_file
                .write_all(&chunk_buf)
                .await
                .map_err(|source| AdbError::Io {
                    context: format!("write temp file '{}'", tmp_path.display()),
                    source,
                })?;

            received = received.saturating_add(len as u64);
            on_progress(TransferProgress {
                transferred_bytes: received,
                total_bytes: expected_total_bytes,
            });
        } else if tag == b"DONE" {
            break;
        } else if tag == b"FAIL" {
            let mut msg = vec![0u8; len.min(1024)];
            if !msg.is_empty() {
                let _ = stream.read_exact(&mut msg).await;
            }
            return Err(AdbError::CommandFailed {
                command: format!("sync:RECV {remote_path}"),
                reason: String::from_utf8_lossy(&msg).into_owned(),
            });
        } else {
            return Err(AdbError::Protocol {
                context: format!("sync:RECV {remote_path}"),
                detail: format!("unexpected sync tag {:?}", String::from_utf8_lossy(tag)),
            });
        }
    }

    out_file.sync_all().await.map_err(|source| AdbError::Io {
        context: format!("sync temp file '{}'", tmp_path.display()),
        source,
    })?;
    Ok(received)
}

async fn replace_file_atomically(tmp: &Path, dst: &Path) -> AdbResult<()> {
    match tokio::fs::rename(tmp, dst).await {
        Ok(()) => Ok(()),
        Err(rename_err) => {
            #[cfg(target_os = "windows")]
            {
                if dst.exists() {
                    let backup = tmp.with_extension("bak");
                    if tokio::fs::rename(dst, &backup).await.is_ok() {
                        match tokio::fs::rename(tmp, dst).await {
                            Ok(()) => {
                                let _ = tokio::fs::remove_file(&backup).await;
                                return Ok(());
                            }
                            Err(e2) => {
                                let _ = tokio::fs::rename(&backup, dst).await;
                                let _ = tokio::fs::remove_file(tmp).await;
                                return Err(AdbError::Io {
                                    context: format!("replace '{}'", dst.display()),
                                    source: e2,
                                });
                            }
                        }
                    }
                }
            }
            let _ = tokio::fs::remove_file(tmp).await;
            Err(AdbError::Io {
                context: format!("rename '{}' -> '{}'", tmp.display(), dst.display()),
                source: rename_err,
            })
        }
    }
}

fn validate_remote_path(remote_path: &str) -> AdbResult<()> {
    if remote_path.is_empty() || remote_path.contains('\0') {
        return Err(AdbError::InvalidArgument(
            "remote path must be non-empty and contain no NUL bytes".to_string(),
        ));
    }
    if remote_path.len() > 1024 {
        return Err(AdbError::InvalidArgument(
            "remote path exceeds 1024-byte ADB sync limit".to_string(),
        ));
    }
    Ok(())
}
