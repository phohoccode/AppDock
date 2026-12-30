//! Safe APK & Split APK installer (`.apk`, multiple `.apk`, `.apks`, `.xapk`, `.apkm`).
//!
//! Security & transaction guarantees:
//! - Validates every input file & ZIP archive BEFORE touching ADB:
//!   - Strict size caps (max total payload, max single entry, max entry count)
//!   - Path-traversal / Zip-Slip rejection (`..`, absolute paths, drive prefixes, NUL bytes)
//!   - ZIP-bomb ratio defense (rejects entries with uncompressed/compressed ratio > 100x
//!     above threshold or exceeding streaming byte cap)
//!   - Structural APK verification (valid ZIP containing binary `AndroidManifest.xml`)
//! - Verifies live `physical_serial` and target Android `user_id` before any mutation
//! - Acquires per-device execution lock (`DeviceLockRegistry`)
//! - Writes a durable SQLite WAL journal record (`ApkInstall`) BEFORE `pm install-commit`
//! - On commit disconnect/timeout: marks journal `Uncertain` (NEVER blindly retries commit)
//! - On any pre-commit failure/cancellation: automatically calls `pm install-abandon` and
//!   cleans up `/data/local/tmp/appdock_stage_<id>`

use crate::commands::verify_device_physical_serial;
use crate::error::{CoreError, CoreResult};
use crate::executor::DeviceLockRegistry;
use appdock_adb::AdbTransport;
use appdock_android::{DeviceFingerprint, discover_users};
use appdock_store::{AppDockStore, JournalOperationRecord, JournalOperationStatus, NewJournalItem};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;
use tempfile::TempDir;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};
use uuid::Uuid;

/// Maximum total uncompressed install payload (2 GiB).
pub const MAX_INSTALL_TOTAL_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Maximum single APK split file size (1 GiB).
pub const MAX_SINGLE_APK_BYTES: u64 = 1024 * 1024 * 1024;
/// Maximum number of APK splits inside a single install session or bundle.
pub const MAX_SPLIT_COUNT: usize = 128;
/// Maximum total entries allowed inside an `.apks`/`.xapk`/`.apkm` archive.
pub const MAX_BUNDLE_ENTRIES: usize = 512;
/// Maximum allowed decompression ratio for entries larger than 1 MiB (anti-ZIP-bomb).
pub const MAX_ZIP_EXPANSION_RATIO: u64 = 100;
/// Threshold above which expansion ratio enforcement activates (1 MiB).
pub const ZIP_BOMB_CHECK_THRESHOLD_BYTES: u64 = 1024 * 1024;
/// Android Binary XML magic (`RES_XML_TYPE = 0x0003`, header size `0x0008`).
const ANDROID_BINARY_XML_MAGIC: [u8; 4] = [0x03, 0x00, 0x08, 0x00];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
pub struct ApkInstallOptions {
    /// Pass `-r` (replace existing app / keep data).
    pub replace_existing: bool,
    /// Pass `-t` (allow `android:testOnly="true"` debug/OEM APKs).
    pub allow_test_packages: bool,
    /// Pass `-d` (allow version code downgrade; only honored for debuggable/user opt-in).
    pub allow_downgrade: bool,
    /// Pass `-g` (grant all runtime permissions on install, SDK >= 23).
    pub grant_runtime_permissions: bool,
    /// Per-command shell timeout.
    pub command_timeout: Duration,
}

impl Default for ApkInstallOptions {
    fn default() -> Self {
        Self {
            replace_existing: true,
            allow_test_packages: true,
            allow_downgrade: false,
            grant_runtime_permissions: false,
            command_timeout: Duration::from_secs(120),
        }
    }
}

/// Validated local APK split ready for streaming to Android.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidatedApkSplit {
    pub split_name: String,
    pub local_path: PathBuf,
    pub size_bytes: u64,
    pub sha256: String,
}

/// Self-contained validated install payload; holds a private `TempDir` when extracted
/// from `.apks` / `.xapk` / `.apkm` so temporary files are wiped automatically on drop.
#[derive(Debug)]
pub struct StagedInstallBundle {
    pub source_label: String,
    pub splits: Vec<ValidatedApkSplit>,
    pub total_bytes: u64,
    _temp_dir: Option<TempDir>,
}

/// Lightweight pre-install metadata inspected locally from `.apk` / `.apks` / `.xapk` / `.apkm`
/// BEFORE transferring any bytes over ADB.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApkInspectInfo {
    pub source_label: String,
    pub split_count: usize,
    pub total_bytes: u64,
    pub package_id: Option<String>,
    pub app_label: Option<String>,
    pub version_code: Option<u64>,
    pub version_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApkInstallOutcome {
    Succeeded,
    Failed,
    Uncertain,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApkInstallReport {
    pub op_id: String,
    pub physical_serial: String,
    pub user_id: u32,
    pub source_label: String,
    pub split_count: usize,
    pub total_bytes: u64,
    pub outcome: ApkInstallOutcome,
    pub session_id: Option<String>,
    pub detail: String,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct ApkInstaller;

impl ApkInstaller {
    /// Inspects one or more local `.apk` files OR a single `.apks` / `.xapk` / `.apkm` archive
    /// locally to extract `package_id`, `version_code`, `version_name`, and `app_label`
    /// WITHOUT transferring any bytes over ADB.
    pub fn inspect_inputs(inputs: &[PathBuf], preferred_lang: &str) -> CoreResult<ApkInspectInfo> {
        if inputs.is_empty() {
            return Err(CoreError::InvalidApk(
                "No APK or split bundle files were selected.".into(),
            ));
        }
        if inputs.len() == 1 && is_bundle_archive(&inputs[0]) {
            return inspect_bundle_archive(&inputs[0], preferred_lang);
        }
        if inputs.len() > MAX_SPLIT_COUNT {
            return Err(CoreError::InvalidApk(format!(
                "Too many APK split files ({} > limit {MAX_SPLIT_COUNT}).",
                inputs.len()
            )));
        }

        let mut total_bytes = 0u64;
        let mut base_meta: Option<(crate::apk_label::ManifestPackageInfo, Option<String>)> = None;
        let mut fallback_meta: Option<(crate::apk_label::ManifestPackageInfo, Option<String>)> =
            None;

        for path in inputs {
            if !is_apk_extension(path) {
                return Err(CoreError::InvalidApk(format!(
                    "File '{}' is not a supported .apk (or single .apks/.xapk/.apkm bundle).",
                    path.display()
                )));
            }
            let meta = std::fs::metadata(path)?;
            let size = meta.len();
            if size == 0 {
                return Err(CoreError::InvalidApk(format!(
                    "APK '{}' is empty (0 bytes).",
                    path.display()
                )));
            }
            if size > MAX_SINGLE_APK_BYTES {
                return Err(CoreError::InvalidApk(format!(
                    "APK '{}' ({size} bytes) exceeds max single APK limit ({MAX_SINGLE_APK_BYTES} bytes).",
                    path.display()
                )));
            }
            total_bytes = total_bytes
                .checked_add(size)
                .ok_or_else(|| CoreError::InvalidApk("Total APK size overflow".into()))?;
            if total_bytes > MAX_INSTALL_TOTAL_BYTES {
                return Err(CoreError::InvalidApk(format!(
                    "Total install payload ({total_bytes} bytes) exceeds safety limit ({MAX_INSTALL_TOTAL_BYTES} bytes)."
                )));
            }

            if base_meta.is_none()
                && let Some((info, label)) = inspect_single_apk_metadata(path, preferred_lang)?
            {
                if info.split_name.is_none() {
                    base_meta = Some((info, label));
                } else if fallback_meta.is_none() {
                    fallback_meta = Some((info, label));
                }
            }
        }

        let source_label = if inputs.len() == 1 {
            inputs[0]
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("app.apk")
                .to_string()
        } else {
            format!("{} split APKs", inputs.len())
        };
        let chosen = base_meta.or(fallback_meta);
        Ok(ApkInspectInfo {
            source_label,
            split_count: inputs.len(),
            total_bytes,
            package_id: chosen.as_ref().map(|(i, _)| i.package_id.clone()),
            app_label: chosen.as_ref().and_then(|(_, l)| l.clone()),
            version_code: chosen.as_ref().and_then(|(i, _)| i.version_code),
            version_name: chosen.and_then(|(i, _)| i.version_name),
        })
    }

    /// Validates one or more local `.apk` files OR a single `.apks` / `.xapk` / `.apkm` archive.
    ///
    /// Performs strict size bounds, path-traversal / Zip-Slip defense, ZIP-bomb ratio defense,
    /// and binary `AndroidManifest.xml` structural verification before any ADB I/O.
    pub fn prepare_and_validate(inputs: &[PathBuf]) -> CoreResult<StagedInstallBundle> {
        if inputs.is_empty() {
            return Err(CoreError::InvalidApk(
                "No APK or split bundle files were selected.".into(),
            ));
        }

        if inputs.len() == 1 && is_bundle_archive(&inputs[0]) {
            return extract_and_validate_bundle(&inputs[0]);
        }

        if inputs.len() > MAX_SPLIT_COUNT {
            return Err(CoreError::InvalidApk(format!(
                "Too many APK split files ({} > limit {MAX_SPLIT_COUNT}).",
                inputs.len()
            )));
        }

        let mut splits = Vec::with_capacity(inputs.len());
        let mut seen_hashes = std::collections::HashSet::with_capacity(inputs.len());
        let mut total_bytes = 0u64;

        for (idx, path) in inputs.iter().enumerate() {
            if !is_apk_extension(path) {
                return Err(CoreError::InvalidApk(format!(
                    "File '{}' is not a supported .apk (or single .apks/.xapk/.apkm bundle).",
                    path.display()
                )));
            }
            let validated = validate_single_apk_file(path, idx)?;
            if !seen_hashes.insert(validated.sha256.clone()) {
                return Err(CoreError::InvalidApk(format!(
                    "Duplicate APK split '{}' detected in the same install request (identical SHA-256).",
                    path.display()
                )));
            }
            total_bytes = total_bytes
                .checked_add(validated.size_bytes)
                .ok_or_else(|| CoreError::InvalidApk("Total APK size overflow".into()))?;
            if total_bytes > MAX_INSTALL_TOTAL_BYTES {
                return Err(CoreError::InvalidApk(format!(
                    "Total install payload ({total_bytes} bytes) exceeds safety limit ({MAX_INSTALL_TOTAL_BYTES} bytes)."
                )));
            }
            splits.push(validated);
        }

        let source_label = if splits.len() == 1 {
            splits[0].split_name.clone()
        } else {
            format!("{} split APKs", splits.len())
        };

        Ok(StagedInstallBundle {
            source_label,
            splits,
            total_bytes,
            _temp_dir: None,
        })
    }

    /// Installs a pre-validated [`StagedInstallBundle`] onto `(device, user_id)` using
    /// `pm install-create` -> `pm install-write` -> `pm install-commit`, with durable
    /// journaling, automatic `pm install-abandon` + remote temp cleanup, and zero blind retries.
    #[allow(clippy::too_many_arguments)]
    pub async fn install<T: AdbTransport + ?Sized>(
        transport: &T,
        store: &mut AppDockStore,
        locks: &DeviceLockRegistry,
        device: &DeviceFingerprint,
        user_id: u32,
        bundle: &StagedInstallBundle,
        options: ApkInstallOptions,
        cancel: CancellationToken,
    ) -> CoreResult<ApkInstallReport> {
        if bundle.splits.is_empty() {
            return Err(CoreError::InvalidApk(
                "Staged bundle contains zero APK splits.".into(),
            ));
        }

        let dev_lock = locks.device_mutex(&device.physical_serial);
        let _guard = dev_lock.lock().await;

        // 1. Verify live physical serial BEFORE touching device storage or PM.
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

        // 2. Verify target Android user exists and is accessible (never hardcode user 0).
        let users_rep = discover_users(
            transport,
            &device.transport_serial,
            device.sdk_int,
            cancel.clone(),
        )
        .await?;
        match users_rep.users.iter().find(|u| u.id == user_id) {
            None => {
                return Err(CoreError::UserUnavailable {
                    serial: device.physical_serial.clone(),
                    user_id,
                    reason: "Android user profile does not exist on target device".into(),
                });
            }
            Some(u) if !u.accessible => {
                return Err(CoreError::UserUnavailable {
                    serial: device.physical_serial.clone(),
                    user_id,
                    reason: "Android user profile is inaccessible via ADB (restricted/protected)"
                        .into(),
                });
            }
            Some(_) => {}
        }

        let op_id = Uuid::new_v4().to_string();
        let now = Timestamp::now().to_string();
        let op_rec = JournalOperationRecord {
            op_id: op_id.clone(),
            physical_serial: device.physical_serial.clone(),
            transport_serial: device.transport_serial.clone(),
            user_id,
            device_model: device.display_name.clone(),
            snapshot_id: None,
            status: JournalOperationStatus::Running,
            created_at: now,
            finished_at: None,
        };
        let item_label = format!("install:{}", bundle.source_label);
        let action_label = if bundle.splits.len() > 1 {
            "SplitApkInstall"
        } else {
            "ApkInstall"
        };
        let create_preview =
            build_install_create_cmd(user_id, device.sdk_int, bundle.total_bytes, options);
        let adb_cmds = vec![create_preview];
        store.create_operation(&op_rec)?;
        let item_id = store.append_operation_item(&NewJournalItem {
            op_id: &op_id,
            seq_no: 0,
            package_id: &item_label,
            action: action_label,
            before_state: "NotInstalled",
            wanted_state: "Installed",
            adb_commands: &adb_cmds,
        })?;

        let stage_id = Uuid::new_v4().simple().to_string();
        let remote_dir = format!("/data/local/tmp/appdock_stage_{}", &stage_id[..12]);
        let mut session_id: Option<String> = None;

        // Helper closure to clean up remote temp dir and abandon uncommitted session.
        let stage_result: CoreResult<String> = async {
            if cancel.is_cancelled() {
                return Err(CoreError::Cancelled);
            }

            // Create staging directory on device.
            let mkdir_out = transport
                .shell(
                    &device.transport_serial,
                    &format!("mkdir -p {remote_dir}"),
                    Some(Duration::from_secs(15)),
                    cancel.clone(),
                )
                .await?;
            if !mkdir_out.is_success() {
                return Err(CoreError::InstallFailed(format!(
                    "Failed to create remote staging directory: {}",
                    mkdir_out.stderr.trim()
                )));
            }

            // Stream each split APK to `/data/local/tmp/appdock_stage_<id>/split_<i>.apk`.
            let mut remote_paths: Vec<(String, u64, String)> =
                Vec::with_capacity(bundle.splits.len());
            for (idx, split) in bundle.splits.iter().enumerate() {
                if cancel.is_cancelled() {
                    return Err(CoreError::Cancelled);
                }
                let safe_remote_name = format!("split_{idx:03}.apk");
                let remote_path = format!("{remote_dir}/{safe_remote_name}");
                transport
                    .sync_send_file(
                        &device.transport_serial,
                        &split.local_path,
                        &remote_path,
                        0o644,
                        cancel.clone(),
                    )
                    .await?;
                remote_paths.push((safe_remote_name, split.size_bytes, remote_path));
            }

            // Create staged PM install session (`pm install-create`).
            let create_cmd =
                build_install_create_cmd(user_id, device.sdk_int, bundle.total_bytes, options);
            let create_out = transport
                .shell(
                    &device.transport_serial,
                    &create_cmd,
                    Some(options.command_timeout),
                    cancel.clone(),
                )
                .await?;
            let sid = parse_install_session_id(&create_out.stdout).ok_or_else(|| {
                CoreError::InstallFailed(format!(
                    "pm install-create failed: {}{}",
                    create_out.stdout.trim(),
                    if create_out.stderr.trim().is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", create_out.stderr.trim())
                    }
                ))
            })?;
            session_id = Some(sid.clone());

            // Write each split into the PM session (`pm install-write`).
            for (split_name, size_bytes, remote_path) in &remote_paths {
                if cancel.is_cancelled() {
                    return Err(CoreError::Cancelled);
                }
                let write_cmd =
                    format!("pm install-write -S {size_bytes} {sid} {split_name} {remote_path}");
                let w_out = transport
                    .shell(
                        &device.transport_serial,
                        &write_cmd,
                        Some(options.command_timeout),
                        cancel.clone(),
                    )
                    .await?;
                if !w_out.is_success() || w_out.stdout.contains("Failure") {
                    return Err(CoreError::InstallFailed(format!(
                        "pm install-write failed for {split_name}: {} {}",
                        w_out.stdout.trim(),
                        w_out.stderr.trim()
                    )));
                }
            }

            Ok(sid)
        }
        .await;

        let sid = match stage_result {
            Ok(sid) => sid,
            Err(err) => {
                // Pre-commit error or cancellation: abandon PM session & wipe `/data/local/tmp`.
                cleanup_remote_install(
                    transport,
                    &device.transport_serial,
                    session_id.as_deref(),
                    &remote_dir,
                )
                .await;
                let detail = err.to_string();
                let (outcome, op_status) = if matches!(err, CoreError::Cancelled) {
                    let _ = store.mark_item_skipped(item_id, &detail);
                    (
                        ApkInstallOutcome::Cancelled,
                        JournalOperationStatus::Cancelled,
                    )
                } else {
                    let _ = store.mark_item_failed(item_id, None, None, &detail);
                    (
                        ApkInstallOutcome::Failed,
                        JournalOperationStatus::PartialFailure,
                    )
                };
                let _ = store.update_operation_status(&op_id, op_status, true);
                return Ok(ApkInstallReport {
                    op_id,
                    physical_serial: device.physical_serial.clone(),
                    user_id,
                    source_label: bundle.source_label.clone(),
                    split_count: bundle.splits.len(),
                    total_bytes: bundle.total_bytes,
                    outcome,
                    session_id,
                    detail,
                });
            }
        };

        // 3. Durable WAL journal mark BEFORE `pm install-commit` (point of no return!).
        let commit_cmd = format!("pm install-commit {sid}");
        store.mark_item_executing(item_id)?;

        // Never cancel an in-flight `pm install-commit` mid-socket; let timeout bound it cleanly.
        let commit_res = transport
            .shell(
                &device.transport_serial,
                &commit_cmd,
                Some(options.command_timeout),
                CancellationToken::new(),
            )
            .await;

        // Always attempt to remove remote staging directory after commit attempt.
        cleanup_remote_install(transport, &device.transport_serial, None, &remote_dir).await;

        match commit_res {
            Ok(out) => {
                let combined = format!("{} {}", out.stdout.trim(), out.stderr.trim());
                if out.is_success()
                    && out.stdout.contains("Success")
                    && !combined.contains("Failure")
                {
                    info!(
                        op_id = %op_id,
                        serial = %device.physical_serial,
                        user_id,
                        splits = bundle.splits.len(),
                        "APK install session committed successfully"
                    );
                    store.mark_item_committed(
                        item_id,
                        "Installed",
                        Some(out.stdout.trim()),
                        None,
                    )?;
                    store.update_operation_status(
                        &op_id,
                        JournalOperationStatus::Completed,
                        true,
                    )?;
                    Ok(ApkInstallReport {
                        op_id,
                        physical_serial: device.physical_serial.clone(),
                        user_id,
                        source_label: bundle.source_label.clone(),
                        split_count: bundle.splits.len(),
                        total_bytes: bundle.total_bytes,
                        outcome: ApkInstallOutcome::Succeeded,
                        session_id: Some(sid),
                        detail: out.stdout.trim().to_string(),
                    })
                } else {
                    let friendly = classify_install_failure(&combined);
                    abandon_session(transport, &device.transport_serial, &sid).await;
                    store.mark_item_failed(
                        item_id,
                        Some("NotInstalled"),
                        Some(out.stdout.trim()),
                        &friendly,
                    )?;
                    store.update_operation_status(
                        &op_id,
                        JournalOperationStatus::PartialFailure,
                        true,
                    )?;
                    Ok(ApkInstallReport {
                        op_id,
                        physical_serial: device.physical_serial.clone(),
                        user_id,
                        source_label: bundle.source_label.clone(),
                        split_count: bundle.splits.len(),
                        total_bytes: bundle.total_bytes,
                        outcome: ApkInstallOutcome::Failed,
                        session_id: Some(sid),
                        detail: friendly,
                    })
                }
            }
            Err(adb_err) => {
                // Disconnect/timeout during `pm install-commit`: outcome is UNKNOWN.
                // NEVER blindly retry! Mark `Uncertain` so user/recovery inspects live device.
                let msg = format!(
                    "Transport lost/timed out during pm install-commit ({adb_err}); outcome is UNCERTAIN - inspect installed apps on device before retrying."
                );
                warn!(op_id = %op_id, error = %adb_err, "APK install commit uncertain");
                store.mark_item_uncertain(item_id, &msg)?;
                store.update_operation_status(&op_id, JournalOperationStatus::Interrupted, true)?;
                Ok(ApkInstallReport {
                    op_id,
                    physical_serial: device.physical_serial.clone(),
                    user_id,
                    source_label: bundle.source_label.clone(),
                    split_count: bundle.splits.len(),
                    total_bytes: bundle.total_bytes,
                    outcome: ApkInstallOutcome::Uncertain,
                    session_id: Some(sid),
                    detail: msg,
                })
            }
        }
    }
}

pub fn build_install_create_cmd(
    user_id: u32,
    sdk_int: u32,
    total_bytes: u64,
    options: ApkInstallOptions,
) -> String {
    use std::fmt::Write as _;
    let mut cmd = String::from("pm install-create");
    if sdk_int == 0 || sdk_int >= 21 {
        let _ = write!(cmd, " --user {user_id}");
    }
    if options.replace_existing {
        cmd.push_str(" -r");
    }
    if options.allow_test_packages {
        cmd.push_str(" -t");
    }
    if options.allow_downgrade {
        cmd.push_str(" -d");
    }
    if options.grant_runtime_permissions && (sdk_int == 0 || sdk_int >= 23) {
        cmd.push_str(" -g");
    }
    let _ = write!(cmd, " -S {total_bytes}");
    cmd
}

/// Extracts the numeric session ID from `Success: created install session [123456789]`.
pub fn parse_install_session_id(stdout: &str) -> Option<String> {
    let start = stdout.find('[')? + 1;
    let rest = &stdout[start..];
    let end = rest.find(']')?;
    let digits = rest[..end].trim();
    if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
        Some(digits.to_string())
    } else {
        None
    }
}

/// Maps common Android/OEM `pm install-commit` failure codes into actionable guidance.
pub fn classify_install_failure(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.contains("INSTALL_FAILED_USER_RESTRICTED") {
        format!(
            "{trimmed} - OEM restricted ADB installation (e.g., Xiaomi/MIUI requires enabling 'Install via USB' in Developer Options)."
        )
    } else if trimmed.contains("INSTALL_FAILED_VERSION_DOWNGRADE") {
        format!(
            "{trimmed} - A newer version of this app is already installed; enable downgrade or uninstall first."
        )
    } else if trimmed.contains("INSTALL_FAILED_UPDATE_INCOMPATIBLE") {
        format!("{trimmed} - APK signature does not match the currently installed package.")
    } else if trimmed.contains("INSTALL_FAILED_NO_MATCHING_ABIS") {
        format!("{trimmed} - APK native libraries (ABI) do not match this device CPU architecture.")
    } else if trimmed.contains("INSTALL_FAILED_INSUFFICIENT_STORAGE") {
        format!("{trimmed} - Device has insufficient free storage to complete installation.")
    } else if trimmed.contains("INSTALL_FAILED_TEST_ONLY") {
        format!("{trimmed} - APK declares android:testOnly=\"true\"; install requires the -t flag.")
    } else if trimmed.contains("INSTALL_FAILED_OLDER_SDK") {
        format!("{trimmed} - APK requires a newer Android SDK version than this device.")
    } else if trimmed.is_empty() {
        "pm install-commit returned a non-zero exit code with empty output.".to_string()
    } else {
        trimmed.to_string()
    }
}

async fn abandon_session<T: AdbTransport + ?Sized>(transport: &T, serial: &str, sid: &str) {
    let _ = transport
        .shell(
            serial,
            &format!("pm install-abandon {sid}"),
            Some(Duration::from_secs(10)),
            CancellationToken::new(),
        )
        .await;
}

async fn cleanup_remote_install<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    session_id: Option<&str>,
    remote_dir: &str,
) {
    if let Some(sid) = session_id {
        abandon_session(transport, serial, sid).await;
    }
    let _ = transport
        .shell(
            serial,
            &format!("rm -rf {remote_dir}"),
            Some(Duration::from_secs(10)),
            CancellationToken::new(),
        )
        .await;
}

fn is_apk_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("apk"))
}

fn is_bundle_archive(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|e| {
        e.eq_ignore_ascii_case("apks")
            || e.eq_ignore_ascii_case("xapk")
            || e.eq_ignore_ascii_case("apkm")
    })
}

/// Validates a ZIP entry path against Zip-Slip / path traversal attacks.
pub fn validate_archive_entry_path(raw_name: &str) -> CoreResult<String> {
    if raw_name.is_empty() || raw_name.contains('\0') {
        return Err(CoreError::ArchiveSecurity(
            "Archive contains empty or NUL-containing entry name.".into(),
        ));
    }
    // Reject Windows drive letters (`C:\...`) or UNC / leading slashes even on Unix.
    if raw_name.starts_with('/')
        || raw_name.starts_with('\\')
        || (raw_name.len() >= 2 && raw_name.as_bytes()[1] == b':')
    {
        return Err(CoreError::ArchiveSecurity(format!(
            "Archive entry '{raw_name}' uses an absolute or drive-prefixed path (Zip-Slip rejected)."
        )));
    }
    // Normalize backslashes for cross-platform safety inspection.
    let normalized = raw_name.replace('\\', "/");
    for comp in Path::new(&normalized).components() {
        match comp {
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(CoreError::ArchiveSecurity(format!(
                    "Archive entry '{raw_name}' attempts path traversal (Zip-Slip rejected)."
                )));
            }
        }
    }
    Ok(normalized)
}

fn extract_and_validate_bundle(bundle_path: &Path) -> CoreResult<StagedInstallBundle> {
    let meta = std::fs::metadata(bundle_path)?;
    if meta.len() == 0 {
        return Err(CoreError::InvalidApk(format!(
            "Bundle '{}' is empty.",
            bundle_path.display()
        )));
    }
    if meta.len() > MAX_INSTALL_TOTAL_BYTES {
        return Err(CoreError::ArchiveSecurity(format!(
            "Bundle '{}' ({} bytes) exceeds maximum allowed size ({MAX_INSTALL_TOTAL_BYTES} bytes).",
            bundle_path.display(),
            meta.len()
        )));
    }

    let file = File::open(bundle_path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| {
        CoreError::InvalidApk(format!(
            "Bundle '{}' is not a valid ZIP archive: {e}",
            bundle_path.display()
        ))
    })?;
    archive.validate_header_consistency().map_err(|e| {
        CoreError::ArchiveSecurity(format!(
            "Bundle '{}' failed ZIP local/central header consistency check: {e}",
            bundle_path.display()
        ))
    })?;

    if archive.len() > MAX_BUNDLE_ENTRIES {
        return Err(CoreError::ArchiveSecurity(format!(
            "Bundle contains {} entries, exceeding safety limit ({MAX_BUNDLE_ENTRIES}).",
            archive.len()
        )));
    }

    let temp_dir = TempDir::new()?;
    let mut splits = Vec::new();
    let mut total_bytes = 0u64;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| {
            CoreError::InvalidApk(format!("Corrupt entry #{i} in bundle archive: {e}"))
        })?;
        let raw_name = entry
            .name()
            .map_err(|e| {
                CoreError::ArchiveSecurity(format!("Invalid entry #{i} filename encoding: {e}"))
            })?
            .into_owned();
        let normalized = validate_archive_entry_path(&raw_name)?;
        if entry.is_dir() {
            continue;
        }
        // Only extract `.apk` entries inside bundle (skip metadata/icons/OBB).
        if !normalized.to_ascii_lowercase().ends_with(".apk") {
            continue;
        }
        if splits.len() >= MAX_SPLIT_COUNT {
            return Err(CoreError::ArchiveSecurity(format!(
                "Bundle contains more than {MAX_SPLIT_COUNT} split APKs."
            )));
        }

        // Declared size & ZIP-bomb ratio check before decompressing.
        let declared_uncompressed = entry.size();
        let declared_compressed = entry.compressed_size();
        if declared_uncompressed > MAX_SINGLE_APK_BYTES {
            return Err(CoreError::ArchiveSecurity(format!(
                "Entry '{raw_name}' declares uncompressed size {declared_uncompressed} > limit {MAX_SINGLE_APK_BYTES}."
            )));
        }
        if declared_uncompressed > ZIP_BOMB_CHECK_THRESHOLD_BYTES {
            let ratio = declared_uncompressed / declared_compressed.max(1);
            if ratio > MAX_ZIP_EXPANSION_RATIO {
                return Err(CoreError::ArchiveSecurity(format!(
                    "Entry '{raw_name}' has suspicious compression ratio ({ratio}x > {MAX_ZIP_EXPANSION_RATIO}x; possible ZIP bomb)."
                )));
            }
        }

        let safe_name = format!("split_{:03}.apk", splits.len());
        let out_path = temp_dir.path().join(&safe_name);
        let mut out_file = File::create(&out_path)?;

        // Stream with hard byte ceiling (defends against forged ZIP headers claiming tiny size!).
        let mut written = 0u64;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = entry.read(&mut buf)?;
            if n == 0 {
                break;
            }
            written = written
                .checked_add(n as u64)
                .ok_or_else(|| CoreError::ArchiveSecurity("Decompressed size overflow".into()))?;
            if written > MAX_SINGLE_APK_BYTES
                || total_bytes.saturating_add(written) > MAX_INSTALL_TOTAL_BYTES
            {
                return Err(CoreError::ArchiveSecurity(format!(
                    "Entry '{raw_name}' exceeded streaming extraction byte limit (possible ZIP bomb)."
                )));
            }
            if written > ZIP_BOMB_CHECK_THRESHOLD_BYTES {
                let actual_ratio = written / declared_compressed.max(1);
                if actual_ratio > MAX_ZIP_EXPANSION_RATIO {
                    return Err(CoreError::ArchiveSecurity(format!(
                        "Entry '{raw_name}' exceeded streaming expansion ratio ({actual_ratio}x > {MAX_ZIP_EXPANSION_RATIO}x; ZIP bomb rejected)."
                    )));
                }
            }
            out_file.write_all(&buf[..n])?;
        }
        out_file.flush()?;
        drop(out_file);

        let validated = validate_single_apk_file(&out_path, splits.len())?;
        total_bytes = total_bytes
            .checked_add(validated.size_bytes)
            .ok_or_else(|| CoreError::ArchiveSecurity("Total bundle size overflow".into()))?;
        splits.push(validated);
    }

    if splits.is_empty() {
        return Err(CoreError::InvalidApk(format!(
            "Bundle '{}' contained no .apk files.",
            bundle_path.display()
        )));
    }

    let source_label = bundle_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("split-bundle.apks")
        .to_string();

    Ok(StagedInstallBundle {
        source_label,
        splits,
        total_bytes,
        _temp_dir: Some(temp_dir),
    })
}

/// Validates that `path` is a non-empty, size-bounded, structurally valid APK ZIP archive
/// containing a binary `AndroidManifest.xml`, and computes its SHA-256 digest.
pub fn validate_single_apk_file(path: &Path, index: usize) -> CoreResult<ValidatedApkSplit> {
    let meta = std::fs::metadata(path)?;
    let size_bytes = meta.len();
    if size_bytes == 0 {
        return Err(CoreError::InvalidApk(format!(
            "APK '{}' is empty (0 bytes).",
            path.display()
        )));
    }
    if size_bytes > MAX_SINGLE_APK_BYTES {
        return Err(CoreError::InvalidApk(format!(
            "APK '{}' ({size_bytes} bytes) exceeds max single APK limit ({MAX_SINGLE_APK_BYTES} bytes).",
            path.display()
        )));
    }

    // 1. Structural ZIP header consistency + binary AndroidManifest.xml verification.
    let f = File::open(path)?;
    let mut archive = zip::ZipArchive::new(f).map_err(|e| {
        CoreError::InvalidApk(format!(
            "APK '{}' is malformed or not a ZIP archive: {e}",
            path.display()
        ))
    })?;
    archive.validate_header_consistency().map_err(|e| {
        CoreError::ArchiveSecurity(format!(
            "APK '{}' failed ZIP local/central header consistency check: {e}",
            path.display()
        ))
    })?;

    let mut manifest_entry = archive.by_name("AndroidManifest.xml").map_err(|_| {
        CoreError::InvalidApk(format!(
            "APK '{}' is missing required AndroidManifest.xml.",
            path.display()
        ))
    })?;
    if manifest_entry.size() < 8 {
        return Err(CoreError::InvalidApk(format!(
            "APK '{}' has truncated AndroidManifest.xml.",
            path.display()
        )));
    }
    let mut magic = [0u8; 4];
    manifest_entry.read_exact(&mut magic).map_err(|e| {
        CoreError::InvalidApk(format!(
            "APK '{}' failed reading AndroidManifest.xml header: {e}",
            path.display()
        ))
    })?;
    if magic != ANDROID_BINARY_XML_MAGIC {
        return Err(CoreError::InvalidApk(format!(
            "APK '{}' has invalid AndroidManifest.xml binary header (expected AXML 0x00080003, got {:02X?}).",
            path.display(),
            magic
        )));
    }
    drop(manifest_entry);
    drop(archive);

    // 2. Compute SHA-256 over the APK file.
    let mut reader = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let sha256 = hex_lower(&hasher.finalize());

    let raw_stem = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("split.apk");
    let safe_split_name = sanitize_split_name(raw_stem, index);

    Ok(ValidatedApkSplit {
        split_name: safe_split_name,
        local_path: path.to_path_buf(),
        size_bytes,
        sha256,
    })
}

fn sanitize_split_name(raw: &str, index: usize) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        .take(64)
        .collect();
    if cleaned.is_empty() || !cleaned.to_ascii_lowercase().ends_with(".apk") {
        format!("split_{index:03}.apk")
    } else {
        cleaned
    }
}

pub(crate) fn hex_lower(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(s, "{b:02x}");
    }
    s
}

fn inspect_single_apk_metadata(
    path: &Path,
    preferred_lang: &str,
) -> CoreResult<Option<(crate::apk_label::ManifestPackageInfo, Option<String>)>> {
    let f = File::open(path)?;
    let mut archive = zip::ZipArchive::new(f).map_err(|e| {
        CoreError::InvalidApk(format!(
            "APK '{}' is malformed or not a ZIP archive: {e}",
            path.display()
        ))
    })?;
    archive.validate_header_consistency().map_err(|e| {
        CoreError::ArchiveSecurity(format!(
            "APK '{}' failed ZIP local/central header consistency check: {e}",
            path.display()
        ))
    })?;
    Ok(crate::apk_label::extract_manifest_package_info_from_archive(&mut archive, preferred_lang))
}

fn inspect_bundle_archive(bundle_path: &Path, preferred_lang: &str) -> CoreResult<ApkInspectInfo> {
    let meta = std::fs::metadata(bundle_path)?;
    if meta.len() == 0 {
        return Err(CoreError::InvalidApk(format!(
            "Bundle '{}' is empty.",
            bundle_path.display()
        )));
    }
    if meta.len() > MAX_INSTALL_TOTAL_BYTES {
        return Err(CoreError::ArchiveSecurity(format!(
            "Bundle '{}' ({} bytes) exceeds maximum allowed size ({MAX_INSTALL_TOTAL_BYTES} bytes).",
            bundle_path.display(),
            meta.len()
        )));
    }

    let file = File::open(bundle_path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| {
        CoreError::InvalidApk(format!(
            "Bundle '{}' is not a valid ZIP archive: {e}",
            bundle_path.display()
        ))
    })?;
    archive.validate_header_consistency().map_err(|e| {
        CoreError::ArchiveSecurity(format!(
            "Bundle '{}' failed ZIP local/central header consistency check: {e}",
            bundle_path.display()
        ))
    })?;
    if archive.len() > MAX_BUNDLE_ENTRIES {
        return Err(CoreError::ArchiveSecurity(format!(
            "Bundle contains {} entries, exceeding safety limit ({MAX_BUNDLE_ENTRIES}).",
            archive.len()
        )));
    }

    let mut split_count = 0usize;
    let mut total_bytes = 0u64;
    let mut manifest_json_index: Option<usize> = None;
    let mut apk_entries: Vec<(i32, usize)> = Vec::new();

    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| {
            CoreError::InvalidApk(format!("Corrupt entry #{i} in bundle archive: {e}"))
        })?;
        let raw_name = entry
            .name()
            .map_err(|e| {
                CoreError::ArchiveSecurity(format!("Invalid entry #{i} filename encoding: {e}"))
            })?
            .into_owned();
        let normalized = validate_archive_entry_path(&raw_name)?;
        if entry.is_dir() {
            continue;
        }
        let lower = normalized.to_ascii_lowercase();
        if lower == "manifest.json" {
            manifest_json_index = Some(i);
            continue;
        }
        if !Path::new(&normalized)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("apk"))
        {
            continue;
        }
        split_count += 1;
        if split_count > MAX_SPLIT_COUNT {
            return Err(CoreError::ArchiveSecurity(format!(
                "Bundle contains more than {MAX_SPLIT_COUNT} split APKs."
            )));
        }
        let declared_uncompressed = entry.size();
        let declared_compressed = entry.compressed_size();
        if declared_uncompressed > MAX_SINGLE_APK_BYTES {
            return Err(CoreError::ArchiveSecurity(format!(
                "Entry '{raw_name}' declares uncompressed size {declared_uncompressed} > limit {MAX_SINGLE_APK_BYTES}."
            )));
        }
        if declared_uncompressed > ZIP_BOMB_CHECK_THRESHOLD_BYTES {
            let ratio = declared_uncompressed / declared_compressed.max(1);
            if ratio > MAX_ZIP_EXPANSION_RATIO {
                return Err(CoreError::ArchiveSecurity(format!(
                    "Entry '{raw_name}' has suspicious compression ratio ({ratio}x > {MAX_ZIP_EXPANSION_RATIO}x; possible ZIP bomb)."
                )));
            }
        }
        total_bytes = total_bytes
            .checked_add(declared_uncompressed)
            .ok_or_else(|| CoreError::ArchiveSecurity("Total bundle size overflow".into()))?;
        if total_bytes > MAX_INSTALL_TOTAL_BYTES {
            return Err(CoreError::ArchiveSecurity(format!(
                "Bundle uncompressed payload ({total_bytes} bytes) exceeds safety limit ({MAX_INSTALL_TOTAL_BYTES} bytes)."
            )));
        }

        let base_name = lower.rsplit('/').next().unwrap_or(&lower);
        let priority = if base_name == "base.apk" || base_name == "base-master.apk" {
            3
        } else if !base_name.starts_with("config.") && !base_name.starts_with("split_config.") {
            2
        } else {
            1
        };
        apk_entries.push((priority, i));
    }

    if split_count == 0 {
        return Err(CoreError::InvalidApk(format!(
            "Bundle '{}' contained no .apk files.",
            bundle_path.display()
        )));
    }

    let source_label = bundle_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("split-bundle.apks")
        .to_string();

    // Fast path for `.xapk`: read `manifest.json` (< 1 MiB) without extracting any nested APK.
    if let Some(json_idx) = manifest_json_index
        && let Ok(entry) = archive.by_index(json_idx)
        && entry.size() <= 1024 * 1024
    {
        let mut raw = Vec::new();
        if entry.take(1024 * 1024 + 1).read_to_end(&mut raw).is_ok()
            && raw.len() <= 1024 * 1024
            && let Some(meta) = parse_xapk_manifest_json(&raw)
        {
            return Ok(ApkInspectInfo {
                source_label,
                split_count,
                total_bytes,
                package_id: Some(meta.package_id),
                app_label: meta.app_label,
                version_code: meta.version_code,
                version_name: meta.version_name,
            });
        }
    }

    // Fallback for `.apks` / `.apkm` or `.xapk` without `manifest.json`: extract ONLY the
    // highest-priority candidate APK entry to a temporary file and parse its `AndroidManifest.xml`.
    apk_entries.sort_by_key(|(prio, _)| std::cmp::Reverse(*prio));
    let temp_dir = TempDir::new()?;
    let mut fallback: Option<(crate::apk_label::ManifestPackageInfo, Option<String>)> = None;

    for (_, idx) in apk_entries.into_iter().take(4) {
        let mut entry = archive.by_index(idx).map_err(|e| {
            CoreError::InvalidApk(format!("Corrupt entry #{idx} in bundle archive: {e}"))
        })?;
        let declared_compressed = entry.compressed_size();
        let out_path = temp_dir.path().join(format!("inspect_{idx}.apk"));
        let mut out_file = File::create(&out_path)?;
        let mut written = 0u64;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = entry.read(&mut buf)?;
            if n == 0 {
                break;
            }
            written = written
                .checked_add(n as u64)
                .ok_or_else(|| CoreError::ArchiveSecurity("Decompressed size overflow".into()))?;
            if written > MAX_SINGLE_APK_BYTES {
                return Err(CoreError::ArchiveSecurity(
                    "Nested APK entry exceeded streaming byte limit.".into(),
                ));
            }
            if written > ZIP_BOMB_CHECK_THRESHOLD_BYTES {
                let actual_ratio = written / declared_compressed.max(1);
                if actual_ratio > MAX_ZIP_EXPANSION_RATIO {
                    return Err(CoreError::ArchiveSecurity(format!(
                        "Nested APK entry exceeded streaming expansion ratio ({actual_ratio}x > {MAX_ZIP_EXPANSION_RATIO}x)."
                    )));
                }
            }
            out_file.write_all(&buf[..n])?;
        }
        out_file.flush()?;
        drop(out_file);

        if let Ok(Some((info, label))) = inspect_single_apk_metadata(&out_path, preferred_lang) {
            if info.split_name.is_none() {
                return Ok(ApkInspectInfo {
                    source_label,
                    split_count,
                    total_bytes,
                    package_id: Some(info.package_id),
                    app_label: label,
                    version_code: info.version_code,
                    version_name: info.version_name,
                });
            }
            if fallback.is_none() {
                fallback = Some((info, label));
            }
        }
    }

    Ok(ApkInspectInfo {
        source_label,
        split_count,
        total_bytes,
        package_id: fallback.as_ref().map(|(i, _)| i.package_id.clone()),
        app_label: fallback.as_ref().and_then(|(_, l)| l.clone()),
        version_code: fallback.as_ref().and_then(|(i, _)| i.version_code),
        version_name: fallback.and_then(|(i, _)| i.version_name),
    })
}

struct XapkManifestMeta {
    package_id: String,
    app_label: Option<String>,
    version_code: Option<u64>,
    version_name: Option<String>,
}

fn parse_xapk_manifest_json(raw: &[u8]) -> Option<XapkManifestMeta> {
    let val: serde_json::Value = serde_json::from_slice(raw).ok()?;
    let pkg_id = val
        .get("package_name")
        .and_then(serde_json::Value::as_str)?
        .trim();
    if pkg_id.is_empty() {
        return None;
    }
    let app_label = val
        .get("name")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    let version_code = val.get("version_code").and_then(|v| {
        v.as_u64()
            .or_else(|| v.as_str().and_then(|s| s.trim().parse::<u64>().ok()))
    });
    let version_name = val
        .get("version_name")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);
    Some(XapkManifestMeta {
        package_id: pkg_id.to_string(),
        app_label,
        version_code,
        version_name,
    })
}

/// Ensures no unused import warnings when compiling without extra helpers.
#[allow(dead_code)]
fn _io_check(_: io::ErrorKind) {}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn parses_xapk_manifest_json_metadata() {
        let json = br#"{
            "package_name": "com.termux",
            "name": "Termux",
            "version_code": "1022",
            "version_name": "0.119.0-beta.1"
        }"#;
        let parsed = parse_xapk_manifest_json(json).expect("valid xapk manifest");
        assert_eq!(parsed.package_id, "com.termux");
        assert_eq!(parsed.app_label.as_deref(), Some("Termux"));
        assert_eq!(parsed.version_code, Some(1022));
        assert_eq!(parsed.version_name.as_deref(), Some("0.119.0-beta.1"));
    }

    #[test]
    fn inspect_inputs_reads_xapk_bundle_without_adb() {
        let dir = TempDir::new().unwrap();
        let xapk_path = dir.path().join("termux.xapk");
        let file = File::create(&xapk_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();

        zip.start_file("manifest.json", opts).unwrap();
        zip.write_all(
            br#"{"package_name":"com.termux","name":"Termux","version_code":118,"version_name":"0.118.1"}"#,
        )
        .unwrap();
        zip.start_file("com.termux.apk", opts).unwrap();
        zip.write_all(&[0u8; 128]).unwrap();
        zip.start_file("config.arm64_v8a.apk", opts).unwrap();
        zip.write_all(&[0u8; 64]).unwrap();
        zip.finish().unwrap();

        let info = ApkInstaller::inspect_inputs(&[xapk_path], "vi").unwrap();
        assert_eq!(info.source_label, "termux.xapk");
        assert_eq!(info.split_count, 2);
        assert_eq!(info.total_bytes, 192);
        assert_eq!(info.package_id.as_deref(), Some("com.termux"));
        assert_eq!(info.app_label.as_deref(), Some("Termux"));
        assert_eq!(info.version_code, Some(118));
        assert_eq!(info.version_name.as_deref(), Some("0.118.1"));
    }
}
