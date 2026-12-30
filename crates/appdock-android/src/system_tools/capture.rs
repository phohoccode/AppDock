//! Read-only device screenshot capture and bounded package logcat reader.

use crate::error::{AndroidError, AndroidResult};
use crate::package_id::PackageId;
use appdock_adb::AdbTransport;
use std::path::Path;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

const MAX_SCREENSHOT_BYTES: u64 = 20 * 1024 * 1024;
const MAX_LOGCAT_BYTES: usize = 256 * 1024;

/// and removes the remote temporary file.
pub async fn capture_device_screenshot<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    dest_path: &Path,
    cancel: CancellationToken,
) -> AndroidResult<u64> {
    let remote = "/data/local/tmp/appdock_capture.png";
    let cap_out = transport
        .shell(
            serial,
            &format!("screencap -p {remote}"),
            Some(Duration::from_secs(15)),
            cancel.clone(),
        )
        .await?;
    if !cap_out.is_success() {
        return Err(AndroidError::Parse {
            context: "screencap".to_string(),
            detail: format!("{} {}", cap_out.stdout.trim(), cap_out.stderr.trim()),
        });
    }

    let stat = transport.sync_stat(serial, remote).await?;
    let size = stat.map_or(0, |s| s.size);
    if size == 0 || size > MAX_SCREENSHOT_BYTES {
        let _ = transport
            .shell(
                serial,
                &format!("rm -f {remote}"),
                Some(Duration::from_secs(5)),
                cancel,
            )
            .await;
        return Err(AndroidError::Parse {
            context: "screencap".to_string(),
            detail: format!("Screenshot size ({size} bytes) is empty or exceeds safety cap."),
        });
    }

    let recv_res = transport
        .sync_recv_file(serial, remote, dest_path, cancel.clone())
        .await;
    let _ = transport
        .shell(
            serial,
            &format!("rm -f {remote}"),
            Some(Duration::from_secs(5)),
            CancellationToken::new(),
        )
        .await;
    recv_res?;

    let header = std::fs::read(dest_path).map_err(|e| AndroidError::Parse {
        context: "screencap".to_string(),
        detail: format!("Failed reading saved screenshot: {e}"),
    })?;
    if header.len() < 8 || &header[..8] != b"\x89PNG\r\n\x1a\n" {
        let _ = std::fs::remove_file(dest_path);
        return Err(AndroidError::Parse {
            context: "screencap".to_string(),
            detail: "Captured screenshot is not a valid PNG image.".to_string(),
        });
    }

    Ok(header.len() as u64)
}

/// Reads bounded recent Logcat lines associated with `package_id` (read-only, capped to 256 KiB).
pub async fn read_package_logcat<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    package_id: &PackageId,
    max_lines: u32,
    cancel: CancellationToken,
) -> AndroidResult<String> {
    let capped = max_lines.clamp(20, 300);
    let pkg = package_id.as_str();
    let cmd = format!(
        "PID=$(pidof -s {pkg} 2>/dev/null); \
         if [ -n \"$PID\" ]; then echo ===PID===; logcat -d --pid=\"$PID\" -t {capped} -v time 2>/dev/null; \
         else echo ===ALL===; logcat -d -t 500 -v time 2>/dev/null; fi"
    );
    let out = transport
        .shell(serial, &cmd, Some(Duration::from_secs(12)), cancel)
        .await?;

    let mut pid_mode = false;
    let mut collected = String::new();
    let mut matched = 0usize;
    for line in out.stdout.lines() {
        let clean = line.trim_end_matches('\r');
        if clean == "===PID===" {
            pid_mode = true;
            continue;
        }
        if clean == "===ALL===" {
            pid_mode = false;
            continue;
        }
        if !pid_mode && !clean.contains(pkg) {
            continue;
        }
        if collected.len() + clean.len() + 1 > MAX_LOGCAT_BYTES {
            break;
        }
        collected.push_str(clean);
        collected.push('\n');
        matched += 1;
        if matched >= capped as usize {
            break;
        }
    }

    Ok(collected)
}
