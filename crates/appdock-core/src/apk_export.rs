//! Strictly read-only APK & Split APK exporter (single `.apk`, split folder, or `.apks` bundle).
//!
//! Guarantees:
//! - Strictly READ-ONLY on the Android device (zero package state changes)
//! - Verifies live `physical_serial` before pulling
//! - Queries all APK paths via `pm path --user <uid> <pkg>` (handles base + split APKs)
//! - Validates remote paths against traversal/metacharacters
//! - Computes SHA-256 digest of every exported APK file
//! - Uses atomic file writes (temp file + rename) so partial/corrupted exports never overwrite targets
//! - Explicitly reports `includes_app_data = false` (APK export does NOT back up `/data/data`)

use crate::apk_install::hex_lower;
use crate::commands::verify_device_physical_serial;
use crate::error::{CoreError, CoreResult};
use appdock_adb::AdbTransport;
use appdock_android::{DeviceFingerprint, PackageId};
use appdock_store::atomic_write_file;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio_util::sync::CancellationToken;
use zip::write::SimpleFileOptions;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApkExportFormat {
    /// Automatically writes `<pkg>.apk` for single-APK apps, or `<pkg>.apks` for split-APK apps.
    AutoSingleOrApks,
    /// Always writes a directory `<dest>/<pkg>/` containing every split + `manifest.json`.
    SplitDirectory,
    /// Always writes a single `.apks` ZIP bundle (`<dest>/<pkg>.apks`).
    ApksBundle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportedApkFile {
    pub remote_path: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApkExportReport {
    pub package_id: String,
    pub physical_serial: String,
    pub user_id: u32,
    pub output_path: PathBuf,
    pub is_split_apk: bool,
    pub files: Vec<ExportedApkFile>,
    pub total_bytes: u64,
    /// Always `false`: APK/Split APK export extracts installation packages ONLY, never `/data/data`.
    pub includes_app_data: bool,
    pub exported_at: String,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct ApkExporter;

impl ApkExporter {
    /// Exports all APK files belonging to `(package_id, user_id)` into `dest_dir`.
    pub async fn export_package<T: AdbTransport + ?Sized>(
        transport: &T,
        device: &DeviceFingerprint,
        user_id: u32,
        package_id: &PackageId,
        dest_dir: &Path,
        format: ApkExportFormat,
        cancel: CancellationToken,
    ) -> CoreResult<ApkExportReport> {
        // 1. Verify live physical serial.
        let live_serial = verify_device_physical_serial(
            transport,
            &device.transport_serial,
            Duration::from_secs(8),
            cancel.clone(),
        )
        .await?;
        if live_serial != device.physical_serial {
            return Err(CoreError::DeviceIdentityMismatch {
                transport: device.transport_serial.clone(),
                expected: device.physical_serial.clone(),
                actual: live_serial,
            });
        }

        // 2. Discover all base + split APK remote paths via `pm path --user <uid> <pkg>`.
        let user_flag = if device.sdk_int == 0 || device.sdk_int >= 21 {
            format!(" --user {user_id}")
        } else {
            String::new()
        };
        let path_cmd = format!("pm path{user_flag} {}", package_id.as_str());
        let out = transport
            .shell(
                &device.transport_serial,
                &path_cmd,
                Some(Duration::from_secs(15)),
                cancel.clone(),
            )
            .await?;

        let remote_paths = parse_pm_path_output(&out.stdout);
        if remote_paths.is_empty() {
            return Err(CoreError::ExportFailed(format!(
                "No APK paths returned for '{}' on user {user_id} (package may be uninstalled or inaccessible).",
                package_id.as_str()
            )));
        }

        for rp in &remote_paths {
            validate_remote_apk_path(rp)?;
        }

        std::fs::create_dir_all(dest_dir)?;
        let temp_dir = tempfile::tempdir_in(dest_dir)?;

        // 3. Pull each APK via ADB `sync:RECV` into private staging dir and hash it.
        let mut pulled: Vec<(ExportedApkFile, PathBuf)> = Vec::with_capacity(remote_paths.len());
        let mut total_bytes = 0u64;

        for (idx, remote_path) in remote_paths.iter().enumerate() {
            if cancel.is_cancelled() {
                return Err(CoreError::Cancelled);
            }
            let base_name = derive_split_filename(remote_path, idx, remote_paths.len() == 1);
            let staged_local = temp_dir.path().join(&base_name);

            let recv_res = transport
                .sync_recv_file(
                    &device.transport_serial,
                    remote_path,
                    &staged_local,
                    cancel.clone(),
                )
                .await;

            let pulled_bytes = match recv_res {
                Ok(n) => n,
                Err(e) => {
                    let msg = e.to_string();
                    if msg.to_ascii_lowercase().contains("permission denied") {
                        return Err(CoreError::ExportFailed(format!(
                            "Android SELinux denied reading '{remote_path}' via non-root ADB ({msg}). System overlays or protected OEM partitions cannot be exported without root."
                        )));
                    }
                    return Err(CoreError::ExportFailed(format!(
                        "Failed to pull '{remote_path}': {msg}"
                    )));
                }
            };

            if pulled_bytes == 0 {
                return Err(CoreError::ExportFailed(format!(
                    "Pulled file for '{remote_path}' is 0 bytes."
                )));
            }

            let sha256 = sha256_file(&staged_local)?;
            total_bytes = total_bytes.saturating_add(pulled_bytes);
            pulled.push((
                ExportedApkFile {
                    remote_path: remote_path.clone(),
                    file_name: base_name,
                    size_bytes: pulled_bytes,
                    sha256,
                },
                staged_local,
            ));
        }

        let is_split = pulled.len() > 1;
        let exported_at = Timestamp::now().to_string();
        let files_meta: Vec<ExportedApkFile> = pulled.iter().map(|(m, _)| m.clone()).collect();

        // 4. Commit atomically to final destination according to chosen format.
        let output_path = match (format, is_split) {
            (ApkExportFormat::AutoSingleOrApks, false) => {
                let target = dest_dir.join(format!("{}.apk", package_id.as_str()));
                let (_, staged) = &pulled[0];
                let bytes = std::fs::read(staged)?;
                atomic_write_file(&target, &bytes)?;
                target
            }
            (ApkExportFormat::AutoSingleOrApks, true) | (ApkExportFormat::ApksBundle, _) => {
                let target = dest_dir.join(format!("{}.apks", package_id.as_str()));
                let tmp_bundle = temp_dir.path().join("bundle.apks.tmp");
                write_apks_zip(
                    &tmp_bundle,
                    package_id.as_str(),
                    device,
                    user_id,
                    &exported_at,
                    &pulled,
                )?;
                let bundle_bytes = std::fs::read(&tmp_bundle)?;
                atomic_write_file(&target, &bundle_bytes)?;
                target
            }
            (ApkExportFormat::SplitDirectory, _) => {
                let target_dir = dest_dir.join(package_id.as_str());
                std::fs::create_dir_all(&target_dir)?;
                for (meta, staged) in &pulled {
                    let bytes = std::fs::read(staged)?;
                    atomic_write_file(&target_dir.join(&meta.file_name), &bytes)?;
                }
                let manifest = serde_json::json!({
                    "schema_version": 1,
                    "package_id": package_id.as_str(),
                    "physical_serial": device.physical_serial,
                    "user_id": user_id,
                    "includes_app_data": false,
                    "note": "APK / Split APK package export only. Does NOT contain user application data (/data/data).",
                    "exported_at": exported_at,
                    "files": files_meta,
                });
                let manifest_bytes = serde_json::to_vec_pretty(&manifest)
                    .map_err(|e| CoreError::ExportFailed(format!("Manifest JSON error: {e}")))?;
                atomic_write_file(&target_dir.join("manifest.json"), &manifest_bytes)?;
                target_dir
            }
        };

        Ok(ApkExportReport {
            package_id: package_id.to_string(),
            physical_serial: device.physical_serial.clone(),
            user_id,
            output_path,
            is_split_apk: is_split,
            files: files_meta,
            total_bytes,
            includes_app_data: false,
            exported_at,
        })
    }
}

pub fn parse_pm_path_output(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter_map(|line| line.trim().strip_prefix("package:"))
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn validate_remote_apk_path(path: &str) -> CoreResult<()> {
    if !path.starts_with('/') || path.contains("..") || path.contains('\0') {
        return Err(CoreError::ExportFailed(format!(
            "Rejected unsafe remote APK path '{path}'."
        )));
    }
    let all_safe = path.chars().all(|c| {
        c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '@' | '=' | '+' | '~')
    });
    if !all_safe {
        return Err(CoreError::ExportFailed(format!(
            "Rejected remote APK path with unsupported characters: '{path}'."
        )));
    }
    Ok(())
}

fn derive_split_filename(remote_path: &str, idx: usize, single: bool) -> String {
    if single {
        return "base.apk".to_string();
    }
    let raw = remote_path.rsplit('/').next().unwrap_or("split.apk");
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        .take(80)
        .collect();
    if clean.is_empty() || !clean.to_ascii_lowercase().ends_with(".apk") {
        format!("split_{idx:03}.apk")
    } else if idx > 0 && clean == "base.apk" {
        format!("split_{idx:03}_{clean}")
    } else {
        clean
    }
}

fn sha256_file(path: &Path) -> CoreResult<String> {
    let mut f = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex_lower(&hasher.finalize()))
}

fn write_apks_zip(
    out_path: &Path,
    package_id: &str,
    device: &DeviceFingerprint,
    user_id: u32,
    exported_at: &str,
    pulled: &[(ExportedApkFile, PathBuf)],
) -> CoreResult<()> {
    let f = File::create(out_path)?;
    let mut writer = zip::ZipWriter::new(f);
    // APKs are already compressed ZIPs; store without re-compressing for speed & zero bloat.
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);

    for (meta, staged) in pulled {
        writer
            .start_file(&meta.file_name, stored)
            .map_err(|e| CoreError::ExportFailed(format!("ZIP write error: {e}")))?;
        let mut src = File::open(staged)?;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = src.read(&mut buf)?;
            if n == 0 {
                break;
            }
            writer.write_all(&buf[..n])?;
        }
    }

    let meta_json = serde_json::json!({
        "schema_version": 1,
        "package_id": package_id,
        "physical_serial": device.physical_serial,
        "user_id": user_id,
        "includes_app_data": false,
        "note": "APK / Split APK bundle exported by AppDock. Does NOT include user application data.",
        "exported_at": exported_at,
        "files": pulled.iter().map(|(m, _)| m).collect::<Vec<_>>(),
    });
    let deflated =
        SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    writer
        .start_file("appdock_export_meta.json", deflated)
        .map_err(|e| CoreError::ExportFailed(format!("ZIP metadata error: {e}")))?;
    writer.write_all(
        &serde_json::to_vec_pretty(&meta_json)
            .map_err(|e| CoreError::ExportFailed(format!("JSON error: {e}")))?,
    )?;
    writer
        .finish()
        .map_err(|e| CoreError::ExportFailed(format!("ZIP finalize error: {e}")))?;
    Ok(())
}
