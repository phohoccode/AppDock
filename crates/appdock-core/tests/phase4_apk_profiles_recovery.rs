#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::assert_is_empty
)]

//! Phase 4 comprehensive verification suite:
//! - APK & Split APK validation (malformed APK, Zip-Slip path traversal, ZIP bomb ratio defense)
//! - Multi-user Split APK install (`pm install-create/write/commit`), failure abandon/cleanup,
//!   disconnect mid-commit -> Uncertain (zero blind retry), wrong device/user rejection
//! - Single & Split APK Export integrity (SHA-256, `.apks` round-trip, SplitDirectory + manifest,
//!   SELinux Permission denied, explicit `includes_app_data == false`)
//! - Debloat Profile portability warnings (OEM/ROM/SDK mismatch) & mandatory SafetyEngine revalidation
//! - Recovery Center emergency scripts (`.bat`/`.sh`) & live-device reconciliation

use appdock_adb::{
    AdbClient, AdbConnectionKind, AdbLimits,
    protocol::{SHELL_V2_ID_EXIT, SHELL_V2_ID_STDOUT},
};
use appdock_android::{
    DeviceFingerprint, PackageId, PackageInstallState, PackageOrigin, RomFamily, ScannedPackage,
};
use appdock_core::{
    ApkExportFormat, ApkExporter, ApkInstallOptions, ApkInstallOutcome, ApkInstaller, CoreError,
    DebloatProfile, DeviceLockRegistry, DryRunPlanner, ProfileEngine, ProfileEntry, RecoveryEngine,
};
use appdock_safety::{OperationTarget, PackageAction, PlanRequest, SafetyMode};
use appdock_store::{AppDockStore, JournalItemStatus, JournalOperationStatus};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;
use zip::write::SimpleFileOptions;

/// Minimal valid binary AXML header (RES_XML_TYPE=0x0003, headerSize=0x0008, chunkSize=16).
const FAKE_AXML: &[u8] = &[
    0x03, 0x00, 0x08, 0x00, 0x10, 0x00, 0x00, 0x00, 0x01, 0x00, 0x1c, 0x00, 0x00, 0x00, 0x00, 0x00,
];

fn make_valid_apk_bytes(tag: &str) -> Vec<u8> {
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut cursor);
        let opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        w.start_file("AndroidManifest.xml", opts).unwrap();
        w.write_all(FAKE_AXML).unwrap();
        w.start_file("classes.dex", opts).unwrap();
        w.write_all(format!("dex-payload-{tag}").as_bytes())
            .unwrap();
        w.finish().unwrap();
    }
    cursor.into_inner()
}

fn write_valid_apk(path: &Path, tag: &str) -> Vec<u8> {
    let bytes = make_valid_apk_bytes(tag);
    std::fs::write(path, &bytes).unwrap();
    bytes
}

fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    let digest = h.finalize();
    let mut s = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(s, "{b:02x}");
    }
    s
}

fn mock_device(
    mfr: &str,
    rom: RomFamily,
    sdk: u32,
    serial: &str,
    transport: &str,
) -> DeviceFingerprint {
    DeviceFingerprint {
        transport_serial: transport.into(),
        physical_serial: serial.into(),
        display_name: format!("{mfr} Mock"),
        manufacturer: mfr.into(),
        brand: mfr.into(),
        model: "MockModel".into(),
        market_name: None,
        android_release: "13".into(),
        sdk_int: sdk,
        build_fingerprint: format!("{mfr}/mock/mock:13/TP1A/1:user/release-keys"),
        build_display_id: "TP1A.1".into(),
        locale: "en-US".into(),
        rom_family: rom,
        form_factor: appdock_android::DeviceFormFactor::Phone,
        capabilities: appdock_android::DeviceCapabilities::default(),
        battery_percent: Some(90),
        connection: AdbConnectionKind::Usb,
    }
}

#[derive(Clone, Debug)]
enum InstallBehavior {
    Succeed,
    FailUserRestricted,
    DropDuringCommit,
}

struct MockAdbPhase4 {
    physical_serial: String,
    install_behavior: InstallBehavior,
    remote_files: HashMap<String, Vec<u8>>,
    selinux_denied_paths: Vec<String>,
    pm_paths: HashMap<String, Vec<String>>,
    shell_log: Vec<String>,
    sync_send_count: usize,
    commit_count: usize,
    abandon_count: usize,
    rm_tmp_count: usize,
}

impl MockAdbPhase4 {
    fn new(serial: &str) -> Self {
        Self {
            physical_serial: serial.into(),
            install_behavior: InstallBehavior::Succeed,
            remote_files: HashMap::new(),
            selinux_denied_paths: Vec::new(),
            pm_paths: HashMap::new(),
            shell_log: Vec::new(),
            sync_send_count: 0,
            commit_count: 0,
            abandon_count: 0,
            rm_tmp_count: 0,
        }
    }
}

async fn read_adb_req(stream: &mut TcpStream) -> Option<String> {
    let mut lb = [0u8; 4];
    stream.read_exact(&mut lb).await.ok()?;
    let len = usize::from_str_radix(std::str::from_utf8(&lb).ok()?, 16).ok()?;
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body).await.ok()?;
    String::from_utf8(body).ok()
}

async fn write_shell_v2(stream: &mut TcpStream, stdout: &str, exit: u8) {
    if !stdout.is_empty() {
        let mut p = Vec::with_capacity(5 + stdout.len());
        p.push(SHELL_V2_ID_STDOUT);
        p.extend_from_slice(&(stdout.len() as u32).to_le_bytes());
        p.extend_from_slice(stdout.as_bytes());
        let _ = stream.write_all(&p).await;
    }
    let mut e = [0u8; 6];
    e[0] = SHELL_V2_ID_EXIT;
    e[1..5].copy_from_slice(&1u32.to_le_bytes());
    e[5] = exit;
    let _ = stream.write_all(&e).await;
}

async fn handle_sync_session(stream: &mut TcpStream, st: &Arc<Mutex<MockAdbPhase4>>) {
    let mut id = [0u8; 4];
    let mut len_b = [0u8; 4];
    while stream.read_exact(&mut id).await.is_ok() {
        if &id == b"QUIT" {
            let _ = stream.read_exact(&mut len_b).await;
            break;
        }
        if stream.read_exact(&mut len_b).await.is_err() {
            break;
        }
        let arg_len = u32::from_le_bytes(len_b) as usize;
        let mut arg = vec![0u8; arg_len];
        if stream.read_exact(&mut arg).await.is_err() {
            break;
        }
        let arg_str = String::from_utf8_lossy(&arg).to_string();

        if &id == b"SEND" {
            let remote_path = arg_str.split(',').next().unwrap_or("").to_string();
            let mut received = Vec::new();
            loop {
                let mut ch_id = [0u8; 4];
                let mut ch_len = [0u8; 4];
                if stream.read_exact(&mut ch_id).await.is_err()
                    || stream.read_exact(&mut ch_len).await.is_err()
                {
                    return;
                }
                let n = u32::from_le_bytes(ch_len) as usize;
                if &ch_id == b"DATA" {
                    let mut chunk = vec![0u8; n];
                    if stream.read_exact(&mut chunk).await.is_err() {
                        return;
                    }
                    received.extend_from_slice(&chunk);
                } else if &ch_id == b"DONE" {
                    break;
                }
            }
            {
                let mut g = st.lock().unwrap();
                g.sync_send_count += 1;
                g.remote_files.insert(remote_path, received);
            }
            let _ = stream.write_all(b"OKAY\x00\x00\x00\x00").await;
        } else if &id == b"RECV" {
            let (denied, bytes_opt) = {
                let g = st.lock().unwrap();
                (
                    g.selinux_denied_paths.contains(&arg_str),
                    g.remote_files.get(&arg_str).cloned(),
                )
            };
            if denied {
                let msg = b"Permission denied";
                let mut fail = Vec::with_capacity(8 + msg.len());
                fail.extend_from_slice(b"FAIL");
                fail.extend_from_slice(&(msg.len() as u32).to_le_bytes());
                fail.extend_from_slice(msg);
                let _ = stream.write_all(&fail).await;
                continue;
            }
            let Some(data) = bytes_opt else {
                let msg = b"No such file";
                let mut fail = Vec::with_capacity(8 + msg.len());
                fail.extend_from_slice(b"FAIL");
                fail.extend_from_slice(&(msg.len() as u32).to_le_bytes());
                fail.extend_from_slice(msg);
                let _ = stream.write_all(&fail).await;
                continue;
            };
            for chunk in data.chunks(16 * 1024) {
                let _ = stream.write_all(b"DATA").await;
                let _ = stream.write_all(&(chunk.len() as u32).to_le_bytes()).await;
                let _ = stream.write_all(chunk).await;
            }
            let _ = stream.write_all(b"DONE\x00\x00\x00\x00").await;
        }
    }
}

async fn spawn_mock_adb(state: Arc<Mutex<MockAdbPhase4>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let st = Arc::clone(&state);
            tokio::spawn(async move {
                let Some(req) = read_adb_req(&mut sock).await else {
                    return;
                };
                if req == "host:version" {
                    let _ = sock.write_all(b"OKAY00040029").await;
                    return;
                }
                if !req.starts_with("host:transport:") {
                    return;
                }
                let _ = sock.write_all(b"OKAY").await;
                let Some(sub) = read_adb_req(&mut sock).await else {
                    return;
                };
                if sub == "sync:" {
                    let _ = sock.write_all(b"OKAY").await;
                    handle_sync_session(&mut sock, &st).await;
                    return;
                }
                if let Some(shell_cmd) = sub
                    .strip_prefix("shell,v2,raw:")
                    .or_else(|| sub.strip_prefix("shell,v2:"))
                {
                    let _ = sock.write_all(b"OKAY").await;
                    let reply: Option<(String, u8)> = {
                        let mut g = st.lock().unwrap();
                        g.shell_log.push(shell_cmd.to_string());

                        if shell_cmd.contains("echo S1=$(getprop ro.serialno)") {
                            let s = g.physical_serial.clone();
                            Some((format!("S1={s}\nS2={s}\n"), 0))
                        } else if shell_cmd.contains("pm list users") {
                            Some((
                                "===FG===\n0\n===USERS===\nUsers:\n\tUserInfo{0:Owner:c13} running\n\tUserInfo{10:Work:30} running\n\tUserInfo{95:Protected:2000010} running\n"
                                    .into(),
                                0,
                            ))
                        } else if shell_cmd.contains("ACCESS:") {
                            Some(("ACCESS:0:OK\nACCESS:10:OK\nACCESS:95:DENIED\n".into(), 0))
                        } else if shell_cmd.starts_with("mkdir -p") {
                            Some((String::new(), 0))
                        } else if shell_cmd.starts_with("rm -rf /data/local/tmp/appdock_stage_") {
                            g.rm_tmp_count += 1;
                            Some((String::new(), 0))
                        } else if shell_cmd.starts_with("pm install-create") {
                            Some(("Success: created install session [424242]\n".into(), 0))
                        } else if shell_cmd.starts_with("pm install-write") {
                            Some(("Success: streamed bytes\n".into(), 0))
                        } else if shell_cmd.starts_with("pm install-abandon") {
                            g.abandon_count += 1;
                            Some(("Success\n".into(), 0))
                        } else if shell_cmd.starts_with("pm install-commit") {
                            g.commit_count += 1;
                            match g.install_behavior {
                                InstallBehavior::Succeed => Some(("Success\n".into(), 0)),
                                InstallBehavior::FailUserRestricted => Some((
                                    "Failure [INSTALL_FAILED_USER_RESTRICTED: Install canceled by user]\n"
                                        .into(),
                                    1,
                                )),
                                InstallBehavior::DropDuringCommit => None,
                            }
                        } else if shell_cmd.starts_with("pm path") {
                            let pkg = shell_cmd.split_whitespace().last().unwrap_or("");
                            if let Some(paths) = g.pm_paths.get(pkg) {
                                let mut out = String::new();
                                for p in paths {
                                    use std::fmt::Write as _;
                                    let _ = writeln!(out, "package:{p}");
                                }
                                Some((out, 0))
                            } else {
                                Some((String::new(), 1))
                            }
                        } else if shell_cmd.contains("===HOME_ACTIVE===") {
                            Some((
                                "===HOME_ACTIVE===\ncom.oem.launcher/.Home\n\
                                 ===HOME_ALL===\ncom.oem.launcher/.Home\n\
                                 ===IME_ACTIVE===\ncom.google.ime/.Ime\n\
                                 ===IME_ALL===\ncom.google.ime/.Ime\n\
                                 ===WEBVIEW===\nCurrent WebView Update Service state\n  Valid package com.google.android.webview (130)\n  Current WebView package (name, version): (com.google.android.webview, 130)\n\
                                 ===DEVPOLICY===\nCurrent Device Policy Manager state:\n  Enabled Device Admins (User 0):\n\
                                 ===DIALER===\n===SMS===\n===ACCESSIBILITY===\nnull\n"
                                    .into(),
                                0,
                            ))
                        } else if shell_cmd.contains("===ALL_U===") {
                            Some((
                                "===ALL_U===\n\
                                 package:/system/priv-app/SystemUI/SystemUI.apk=com.android.systemui\n\
                                 package:/system/app/Gboard/Gboard.apk=com.google.ime\n\
                                 package:/system/app/Bloat/Bloat.apk=com.oem.bloat\n\
                                 ===USER3===\n\
                                 ===INST===\n\
                                 package:com.android.systemui\n\
                                 package:com.google.ime\n\
                                 package:com.oem.bloat\n\
                                 ===DIS===\n\
                                 ===SYS===\n\
                                 package:com.android.systemui\n\
                                 package:com.google.ime\n\
                                 package:com.oem.bloat\n"
                                    .into(),
                                0,
                            ))
                        } else {
                            Some((String::new(), 0))
                        }
                    };
                    if let Some((stdout, exit_code)) = reply {
                        write_shell_v2(&mut sock, &stdout, exit_code).await;
                    } else {
                        let _ = sock.shutdown().await;
                    }
                }
            });
        }
    });
    addr
}

#[test]
fn apk_and_split_apk_validation_rejects_malformed_zipslip_and_zipbomb() {
    let dir = TempDir::new().unwrap();

    // 1. Valid single APK + valid multi-split APKs pass.
    let base = dir.path().join("base.apk");
    let split = dir.path().join("split_config.arm64_v8a.apk");
    let b1 = write_valid_apk(&base, "base");
    let b2 = write_valid_apk(&split, "arm64");

    let single = ApkInstaller::prepare_and_validate(std::slice::from_ref(&base)).unwrap();
    assert_eq!(single.splits.len(), 1);
    assert_eq!(single.splits[0].sha256, sha256_hex(&b1));

    let multi = ApkInstaller::prepare_and_validate(&[base.clone(), split.clone()]).unwrap();
    assert_eq!(multi.splits.len(), 2);
    assert_eq!(multi.total_bytes, (b1.len() + b2.len()) as u64);

    // 2. Malformed APKs rejected: empty, plain text, missing AndroidManifest.xml, non-AXML manifest.
    let empty_apk = dir.path().join("empty.apk");
    std::fs::write(&empty_apk, b"").unwrap();
    assert!(matches!(
        ApkInstaller::prepare_and_validate(&[empty_apk]),
        Err(CoreError::InvalidApk(_))
    ));

    let fake_apk = dir.path().join("not_a_zip.apk");
    std::fs::write(&fake_apk, b"hello world not a zip").unwrap();
    assert!(matches!(
        ApkInstaller::prepare_and_validate(&[fake_apk]),
        Err(CoreError::InvalidApk(_))
    ));

    let no_manifest = dir.path().join("no_manifest.apk");
    {
        let mut w = zip::ZipWriter::new(File::create(&no_manifest).unwrap());
        w.start_file("classes.dex", SimpleFileOptions::default())
            .unwrap();
        w.write_all(b"dex").unwrap();
        w.finish().unwrap();
    }
    assert!(matches!(
        ApkInstaller::prepare_and_validate(&[no_manifest]),
        Err(CoreError::InvalidApk(_))
    ));

    let text_manifest = dir.path().join("text_manifest.apk");
    {
        let mut w = zip::ZipWriter::new(File::create(&text_manifest).unwrap());
        w.start_file("AndroidManifest.xml", SimpleFileOptions::default())
            .unwrap();
        w.write_all(b"<manifest package=\"com.bad\"/>").unwrap();
        w.finish().unwrap();
    }
    assert!(matches!(
        ApkInstaller::prepare_and_validate(&[text_manifest]),
        Err(CoreError::InvalidApk(_))
    ));

    // 3. Zip-Slip / Path traversal inside `.apks` bundle rejected cleanly!
    let zipslip = dir.path().join("evil_slip.apks");
    {
        let mut w = zip::ZipWriter::new(File::create(&zipslip).unwrap());
        w.start_file("../../escape.apk", SimpleFileOptions::default())
            .unwrap();
        w.write_all(&b1).unwrap();
        w.finish().unwrap();
    }
    assert!(matches!(
        ApkInstaller::prepare_and_validate(&[zipslip]),
        Err(CoreError::ArchiveSecurity(_))
    ));

    // 4. ZIP bomb (> 100x expansion ratio above 1 MiB) inside `.xapk` rejected cleanly!
    let zipbomb = dir.path().join("bomb.xapk");
    {
        let mut w = zip::ZipWriter::new(File::create(&zipbomb).unwrap());
        let opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        w.start_file("base.apk", opts).unwrap();
        // 3 MiB of zeros compresses to ~3 KiB (~1000x ratio >> 100x limit!).
        let zeros = vec![0u8; 3 * 1024 * 1024];
        w.write_all(&zeros).unwrap();
        w.finish().unwrap();
    }
    assert!(matches!(
        ApkInstaller::prepare_and_validate(&[zipbomb]),
        Err(CoreError::ArchiveSecurity(_))
    ));
}

#[tokio::test]
async fn split_apk_install_multi_user_failure_abandon_and_uncertain_commit() {
    let dir = TempDir::new().unwrap();
    let base = dir.path().join("base.apk");
    let split = dir.path().join("split_arm64.apk");
    write_valid_apk(&base, "base");
    write_valid_apk(&split, "arm64");
    let bundle = ApkInstaller::prepare_and_validate(&[base, split]).unwrap();

    // Case 1: Happy path multi-user (`--user 10`) Split APK install + journal + cleanup.
    let st = Arc::new(Mutex::new(MockAdbPhase4::new("HW_P4_01")));
    let addr = spawn_mock_adb(Arc::clone(&st)).await;
    let client = AdbClient::new(addr, None, AdbLimits::default());
    let mut store = AppDockStore::open_in_memory().unwrap();
    let locks = DeviceLockRegistry::default();
    let dev = mock_device("OPPO", RomFamily::ColorOs, 33, "HW_P4_01", "MOCK_USB");

    let rep = ApkInstaller::install(
        &client,
        &mut store,
        &locks,
        &dev,
        10,
        &bundle,
        ApkInstallOptions::default(),
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(rep.outcome, ApkInstallOutcome::Succeeded);
    assert_eq!(rep.user_id, 10);
    assert_eq!(rep.split_count, 2);
    {
        let g = st.lock().unwrap();
        assert_eq!(g.sync_send_count, 2);
        assert_eq!(g.commit_count, 1);
        assert_eq!(g.rm_tmp_count, 1);
        assert!(
            g.shell_log
                .iter()
                .any(|c| c.starts_with("pm install-create --user 10 -r -t -S"))
        );
    }
    let op = store.get_operation(&rep.op_id).unwrap().unwrap();
    assert_eq!(op.status, JournalOperationStatus::Completed);
    assert_eq!(op.user_id, 10);

    // Case 2: Wrong physical serial rejected BEFORE sending any APK bytes.
    let wrong_dev = mock_device("OPPO", RomFamily::ColorOs, 33, "WRONG_SERIAL", "MOCK_USB");
    let err = ApkInstaller::install(
        &client,
        &mut store,
        &locks,
        &wrong_dev,
        10,
        &bundle,
        ApkInstallOptions::default(),
        CancellationToken::new(),
    )
    .await
    .unwrap_err();
    assert!(matches!(err, CoreError::DeviceIdentityMismatch { .. }));
    assert_eq!(st.lock().unwrap().sync_send_count, 2);

    // Case 3: Inaccessible protected Android user (95) rejected BEFORE sending any APK bytes.
    let u_err = ApkInstaller::install(
        &client,
        &mut store,
        &locks,
        &dev,
        95,
        &bundle,
        ApkInstallOptions::default(),
        CancellationToken::new(),
    )
    .await
    .unwrap_err();
    assert!(matches!(u_err, CoreError::UserUnavailable { .. }));
    assert_eq!(st.lock().unwrap().sync_send_count, 2);

    // Case 4: OEM `INSTALL_FAILED_USER_RESTRICTED` -> abandons session, cleans tmp, marks Failed.
    st.lock().unwrap().install_behavior = InstallBehavior::FailUserRestricted;
    let fail_rep = ApkInstaller::install(
        &client,
        &mut store,
        &locks,
        &dev,
        0,
        &bundle,
        ApkInstallOptions::default(),
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(fail_rep.outcome, ApkInstallOutcome::Failed);
    assert!(fail_rep.detail.contains("INSTALL_FAILED_USER_RESTRICTED"));
    assert!(fail_rep.detail.contains("Install via USB"));
    assert_eq!(st.lock().unwrap().abandon_count, 1);
    assert_eq!(st.lock().unwrap().rm_tmp_count, 2);
    let fail_items = store.list_operation_items(&fail_rep.op_id).unwrap();
    assert_eq!(fail_items[0].status, JournalItemStatus::Failed);

    // Case 5: Disconnect during `pm install-commit` -> Uncertain, ZERO blind retries!
    st.lock().unwrap().install_behavior = InstallBehavior::DropDuringCommit;
    let commits_before = st.lock().unwrap().commit_count;
    let unc_rep = ApkInstaller::install(
        &client,
        &mut store,
        &locks,
        &dev,
        0,
        &bundle,
        ApkInstallOptions::default(),
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(unc_rep.outcome, ApkInstallOutcome::Uncertain);
    assert_eq!(
        st.lock().unwrap().commit_count,
        commits_before + 1,
        "MUST NEVER retry pm install-commit after transport drop"
    );
    let unc_items = store.list_operation_items(&unc_rep.op_id).unwrap();
    assert_eq!(unc_items[0].status, JournalItemStatus::Uncertain);
    let unc_op = store.get_operation(&unc_rep.op_id).unwrap().unwrap();
    assert_eq!(unc_op.status, JournalOperationStatus::Interrupted);
}

#[tokio::test]
async fn apk_and_split_apk_export_integrity_roundtrip_and_selinux_denial() {
    let dir = TempDir::new().unwrap();
    let base_bytes = make_valid_apk_bytes("exported_base");
    let split_bytes = make_valid_apk_bytes("exported_arm64");

    let st = Arc::new(Mutex::new(MockAdbPhase4::new("HW_EXP_01")));
    {
        let mut g = st.lock().unwrap();
        g.pm_paths.insert(
            "com.example.single".into(),
            vec!["/data/app/~~AfxXoUBtFZHJjQs2HGJW2A==/com.example.single-PyAgOh_DKnyaCYWr1qG1FQ==/base.apk".into()],
        );
        g.remote_files.insert(
            "/data/app/~~AfxXoUBtFZHJjQs2HGJW2A==/com.example.single-PyAgOh_DKnyaCYWr1qG1FQ==/base.apk".into(),
            base_bytes.clone(),
        );

        g.pm_paths.insert(
            "com.example.split".into(),
            vec![
                "/data/app/split/base.apk".into(),
                "/data/app/split/split_config.arm64_v8a.apk".into(),
            ],
        );
        g.remote_files
            .insert("/data/app/split/base.apk".into(), base_bytes.clone());
        g.remote_files.insert(
            "/data/app/split/split_config.arm64_v8a.apk".into(),
            split_bytes.clone(),
        );

        g.pm_paths.insert(
            "com.oem.protected.overlay".into(),
            vec!["/system_ext/overlay/Protected.apk".into()],
        );
        g.selinux_denied_paths
            .push("/system_ext/overlay/Protected.apk".into());
    }

    let addr = spawn_mock_adb(Arc::clone(&st)).await;
    let client = AdbClient::new(addr, None, AdbLimits::default());
    let dev = mock_device("OPPO", RomFamily::ColorOs, 33, "HW_EXP_01", "MOCK_USB");

    // 1. Single APK export + SHA-256 bit-for-bit integrity + includes_app_data == false.
    let single_rep = ApkExporter::export_package(
        &client,
        &dev,
        0,
        &PackageId::parse("com.example.single").unwrap(),
        dir.path(),
        ApkExportFormat::AutoSingleOrApks,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert!(!single_rep.is_split_apk);
    assert!(!single_rep.includes_app_data);
    assert_eq!(single_rep.files.len(), 1);
    assert_eq!(single_rep.files[0].sha256, sha256_hex(&base_bytes));
    assert_eq!(std::fs::read(&single_rep.output_path).unwrap(), base_bytes);

    // 2. Split APK `.apks` bundle export -> round-trips cleanly back through `ApkInstaller::prepare_and_validate`!
    let split_apks_rep = ApkExporter::export_package(
        &client,
        &dev,
        0,
        &PackageId::parse("com.example.split").unwrap(),
        dir.path(),
        ApkExportFormat::AutoSingleOrApks,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert!(split_apks_rep.is_split_apk);
    assert!(!split_apks_rep.includes_app_data);
    assert_eq!(split_apks_rep.files.len(), 2);
    assert_eq!(split_apks_rep.files[0].sha256, sha256_hex(&base_bytes));
    assert_eq!(split_apks_rep.files[1].sha256, sha256_hex(&split_bytes));
    let roundtrip =
        ApkInstaller::prepare_and_validate(std::slice::from_ref(&split_apks_rep.output_path))
            .unwrap();
    assert_eq!(roundtrip.splits.len(), 2);

    // 3. SplitDirectory export writes every split + manifest.json (`includes_app_data: false`).
    let split_dir_rep = ApkExporter::export_package(
        &client,
        &dev,
        0,
        &PackageId::parse("com.example.split").unwrap(),
        dir.path(),
        ApkExportFormat::SplitDirectory,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    let manifest_raw =
        std::fs::read_to_string(split_dir_rep.output_path.join("manifest.json")).unwrap();
    assert!(manifest_raw.contains("\"includes_app_data\": false"));
    assert_eq!(
        std::fs::read(split_dir_rep.output_path.join("split_config.arm64_v8a.apk")).unwrap(),
        split_bytes
    );

    // 4. SELinux Permission Denied returns actionable non-root error without panicking.
    let denied_err = ApkExporter::export_package(
        &client,
        &dev,
        0,
        &PackageId::parse("com.oem.protected.overlay").unwrap(),
        dir.path(),
        ApkExportFormat::AutoSingleOrApks,
        CancellationToken::new(),
    )
    .await
    .unwrap_err();
    assert!(matches!(denied_err, CoreError::ExportFailed(ref m) if m.contains("SELinux")));
}

#[tokio::test]
async fn debloat_profile_portability_warnings_and_mandatory_safety_revalidation() {
    let dir = TempDir::new().unwrap();
    let oppo_dev = mock_device("OPPO", RomFamily::ColorOs, 33, "OPPO_SRC", "USB1");
    let samsung_dev = mock_device("samsung", RomFamily::OneUi, 34, "SAM_DST", "USB2");

    // Build profile on OPPO that includes a safe bloatware package, a hard-blocked package,
    // an active IME on the target device, and a missing OPPO-only package.
    let profile = ProfileEngine::build_profile(
        "Cross-OEM Test Profile",
        "Tests strict revalidation on target device",
        &oppo_dev,
        vec![
            ProfileEntry {
                package_id: "com.oem.bloat".into(),
                action: PackageAction::Disable,
                note: "Bloat".into(),
            },
            ProfileEntry {
                package_id: "com.android.systemui".into(),
                action: PackageAction::Disable,
                note: "Must be blocked by Hard Blocklist".into(),
            },
            ProfileEntry {
                package_id: "com.google.ime".into(),
                action: PackageAction::Disable,
                note: "Must be blocked by Dynamic Protection".into(),
            },
            ProfileEntry {
                package_id: "com.heytap.only.on.oppo".into(),
                action: PackageAction::Disable,
                note: "Not present on Samsung".into(),
            },
        ],
    )
    .unwrap();

    let path = dir.path().join("test.appdock-profile.json");
    ProfileEngine::save_to_file(&path, &profile).unwrap();
    let loaded = ProfileEngine::load_from_file(&path).unwrap();
    assert_eq!(loaded.entries.len(), 4);

    // Live packages on Samsung target device.
    let live_pkgs = vec![
        ScannedPackage {
            package_id: PackageId::parse("com.oem.bloat").unwrap(),
            origin: PackageOrigin::System,
            state: PackageInstallState::Enabled,
            base_apk_path: "/system/app/Bloat/Bloat.apk".into(),
            apk_size_bytes: None,
            has_launcher: false,
            has_leanback_launcher: false,
        },
        ScannedPackage {
            package_id: PackageId::parse("com.android.systemui").unwrap(),
            origin: PackageOrigin::System,
            state: PackageInstallState::Enabled,
            base_apk_path: "/system/priv-app/SystemUI/SystemUI.apk".into(),
            apk_size_bytes: None,
            has_launcher: false,
            has_leanback_launcher: false,
        },
        ScannedPackage {
            package_id: PackageId::parse("com.google.ime").unwrap(),
            origin: PackageOrigin::System,
            state: PackageInstallState::Enabled,
            base_apk_path: "/system/app/Gboard/Gboard.apk".into(),
            apk_size_bytes: None,
            has_launcher: false,
            has_leanback_launcher: false,
        },
    ];

    let eval = ProfileEngine::evaluate_for_device(&loaded, &samsung_dev, &live_pkgs).unwrap();
    let codes: Vec<&str> = eval
        .portability_warnings
        .iter()
        .map(|w| w.code.as_str())
        .collect();
    assert!(codes.contains(&"OEM_MISMATCH"));
    assert!(codes.contains(&"ROM_FAMILY_MISMATCH"));
    assert!(codes.contains(&"SDK_MISMATCH"));
    assert_eq!(
        eval.not_installed_on_target,
        vec!["com.heytap.only.on.oppo"]
    );
    assert_eq!(eval.plan_requests.len(), 3);

    // Feed profile requests into DryRunPlanner in EXPERT MODE -> SafetyEngine MUST STILL BLOCK
    // `com.android.systemui` (Hard Blocklist) AND `com.google.ime` (Active IME)!
    let st = Arc::new(Mutex::new(MockAdbPhase4::new("SAM_DST")));
    let addr = spawn_mock_adb(Arc::clone(&st)).await;
    let client = AdbClient::new(addr, None, AdbLimits::default());

    let dry = DryRunPlanner::build_plan(
        &client,
        &samsung_dev,
        &PlanRequest {
            target: OperationTarget {
                physical_serial: "SAM_DST".into(),
                transport_serial: "USB2".into(),
                session_generation: 1,
                user_id: 0,
            },
            mode: SafetyMode::Expert,
            downgrade_system_uninstall_to_disable: false,
            max_plan_age_secs: Some(300),
            items: eval.plan_requests,
        },
        CancellationToken::new(),
    )
    .await
    .unwrap();

    assert_eq!(dry.report.executable_steps.len(), 1);
    assert_eq!(
        dry.report.executable_steps[0].step.package_id.as_str(),
        "com.oem.bloat"
    );
    assert_eq!(dry.report.blocked_items.len(), 2);

    // Reject malformed profile (command injection in package_id).
    let bad_profile = DebloatProfile {
        schema_version: 1,
        profile_id: "bad".into(),
        name: "Evil".into(),
        description: String::new(),
        created_at: "2026-01-01T00:00:00Z".into(),
        source_oem: "OPPO".into(),
        source_rom_family: RomFamily::ColorOs,
        source_sdk_int: 33,
        source_device_model: "X".into(),
        entries: vec![ProfileEntry {
            package_id: "com.evil;rm -rf /".into(),
            action: PackageAction::Disable,
            note: String::new(),
        }],
    };
    assert!(matches!(
        ProfileEngine::validate_profile(&bad_profile),
        Err(CoreError::ProfileError(_))
    ));
}

#[test]
fn emergency_recovery_scripts_scope_user_and_exclude_user_apps() {
    let dir = TempDir::new().unwrap();
    let dev = mock_device(
        "OPPO",
        RomFamily::ColorOs,
        33,
        "MZ4D8TSG",
        "192.168.2.194:5555",
    );
    let pkgs = vec![
        ScannedPackage {
            package_id: PackageId::parse("com.heytap.market").unwrap(),
            origin: PackageOrigin::System,
            state: PackageInstallState::Disabled,
            base_apk_path: "/system/app/Market/base.apk".into(),
            apk_size_bytes: None,
            has_launcher: false,
            has_leanback_launcher: false,
        },
        ScannedPackage {
            package_id: PackageId::parse("com.facebook.system").unwrap(),
            origin: PackageOrigin::System,
            state: PackageInstallState::UninstalledForUser,
            base_apk_path: "/system/app/Fb/base.apk".into(),
            apk_size_bytes: None,
            has_launcher: false,
            has_leanback_launcher: false,
        },
        ScannedPackage {
            package_id: PackageId::parse("com.user.game").unwrap(),
            origin: PackageOrigin::User,
            state: PackageInstallState::UninstalledForUser,
            base_apk_path: "/data/app/Game/base.apk".into(),
            apk_size_bytes: None,
            has_launcher: false,
            has_leanback_launcher: false,
        },
    ];

    let written = RecoveryEngine::write_recovery_scripts(dir.path(), &dev, 10, &pkgs).unwrap();
    assert_eq!(written.restorable_package_count, 2);

    let bat = std::fs::read_to_string(&written.bat_path).unwrap();
    let sh = std::fs::read_to_string(&written.sh_path).unwrap();
    assert!(bat.contains("EXPECTED_PHYSICAL=MZ4D8TSG"));
    assert!(bat.contains("Android\\Sdk\\platform-tools"));
    assert!(bat.contains("getprop ro.serialno"));
    assert!(bat.contains("UserInfo{%TARGET_USER%:"));
    assert!(bat.contains("pm enable --user 10 com.heytap.market"));
    assert!(bat.contains("cmd package install-existing --user 10 com.facebook.system"));
    assert!(!bat.contains("com.user.game"));
    assert!(bat.contains("/data/data"));
    assert!(sh.contains("EXPECTED_PHYSICAL='MZ4D8TSG'"));
    assert!(sh.contains("Android/Sdk/platform-tools"));
    assert!(sh.contains("getprop ro.serialno"));
    assert!(sh.contains("UserInfo{$TARGET_USER:"));
    assert!(
        sh.contains("adb -s \"$TARGET_TRANSPORT\" shell pm enable --user 10 com.heytap.market")
    );

    // SDK 24 (Android 7.0) uses `pm install-existing`; SDK 22 uses `pm unhide`
    let dev_sdk24 = mock_device("AOSP", RomFamily::GenericAosp, 24, "SER24", "USB24");
    let scripts_24 = RecoveryEngine::generate_recovery_scripts(&dev_sdk24, 0, &pkgs);
    assert!(
        scripts_24
            .windows_bat
            .contains("pm install-existing --user 0 com.facebook.system")
    );

    let dev_sdk22 = mock_device("AOSP", RomFamily::GenericAosp, 22, "SER22", "USB22");
    let scripts_22 = RecoveryEngine::generate_recovery_scripts(&dev_sdk22, 0, &pkgs);
    assert!(
        scripts_22
            .windows_bat
            .contains("pm unhide --user 0 com.facebook.system")
    );

    // Silence unused BTreeMap import if not needed directly
    let _ = BTreeMap::<u32, u32>::new();
}

#[test]
fn split_apk_consistency_rejects_duplicate_identical_splits() {
    let dir = TempDir::new().unwrap();
    let a = dir.path().join("base.apk");
    let b = dir.path().join("copy_of_base.apk");
    let bytes = make_valid_apk_bytes("identical");
    std::fs::write(&a, &bytes).unwrap();
    std::fs::write(&b, &bytes).unwrap();

    assert!(matches!(
        ApkInstaller::prepare_and_validate(&[a, b]),
        Err(CoreError::InvalidApk(ref m)) if m.contains("Duplicate APK split")
    ));
}
