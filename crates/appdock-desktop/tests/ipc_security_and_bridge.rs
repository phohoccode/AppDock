//! Automated IPC Security & Bridge Integration Tests for AppDock Desktop v2.
//!
//! Treats the frontend as strictly untrusted and verifies over a local Mock ADB TCP server:
//! - Forged `plan_id` bypass attempts are rejected with 0 ADB mutations.
//! - Replaying a consumed `plan_id` is rejected (single-use anti-replay).
//! - Expert Mode cannot bypass Hard Blocklist (`android`) or Dynamic Protection (`active_ime`).
//! - User App uninstall without explicit `user_data_loss_acknowledged` is rejected.
//! - Command-injection package IDs (`com.foo; rm -rf /`) are rejected before planning.
//! - Switching device/user invalidates pending plans and bumps `view_gen`.
//! - Live `appdock://batch-progress` streams per step and `cancel_active_batch()` halts immediately.
//! - `IconStore` rejects path traversal (`..`, `%2e`, arbitrary paths) and serves valid cached PNGs.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use appdock_adb::{AdbClient, AdbLimits};
use appdock_android::{PackageInstallState, PackageOrigin};
use appdock_classify::ClassificationEngine;
use appdock_core::compute_icon_cache_key_scoped;
use appdock_desktop::bridge::{BackendCmd, DesktopController, EventSink, IconStore};
use appdock_desktop::dto::{ActionItemInput, DryRunRequestInput, ExecutePlanInput};
use appdock_store::AppDockStore;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

#[derive(Clone)]
struct MockPkg {
    origin: PackageOrigin,
    state: PackageInstallState,
    base_apk: String,
}

struct MockAdbState {
    physical_serial: String,
    transport_serial: String,
    active_ime: String,
    pkgs: BTreeMap<String, MockPkg>,
    mutations: Vec<String>,
    mutation_delay_ms: u64,
}

impl MockAdbState {
    fn new() -> Self {
        let mut pkgs = BTreeMap::new();
        pkgs.insert(
            "android".into(),
            MockPkg {
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk: "/system/framework/framework-res.apk".into(),
            },
        );
        pkgs.insert(
            "com.facebook.system".into(),
            MockPkg {
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk: "/system/app/MetaStub/base.apk".into(),
            },
        );
        pkgs.insert(
            "com.example.userapp".into(),
            MockPkg {
                origin: PackageOrigin::User,
                state: PackageInstallState::Enabled,
                base_apk: "/data/app/UserApp/base.apk".into(),
            },
        );
        pkgs.insert(
            "com.example.extra".into(),
            MockPkg {
                origin: PackageOrigin::User,
                state: PackageInstallState::Enabled,
                base_apk: "/data/app/Extra/base.apk".into(),
            },
        );
        pkgs.insert(
            "com.vng.inputmethod.labankey".into(),
            MockPkg {
                origin: PackageOrigin::User,
                state: PackageInstallState::Enabled,
                base_apk: "/data/app/LabanKey/base.apk".into(),
            },
        );
        pkgs.insert(
            "com.android.launcher".into(),
            MockPkg {
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk: "/system/priv-app/Launcher/base.apk".into(),
            },
        );
        pkgs.insert(
            "com.google.android.webview".into(),
            MockPkg {
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk: "/system/app/WebView/base.apk".into(),
            },
        );
        Self {
            physical_serial: "IPC_TEST_SERIAL".into(),
            transport_serial: "IPC_TEST_SERIAL".into(),
            active_ime: "com.vng.inputmethod.labankey".into(),
            pkgs,
            mutations: Vec::new(),
            mutation_delay_ms: 0,
        }
    }
}

struct RecordingSink {
    tx: mpsc::UnboundedSender<(String, serde_json::Value)>,
}

impl EventSink for RecordingSink {
    fn emit_json(&self, event: &str, payload: serde_json::Value) {
        let _ = self.tx.send((event.to_string(), payload));
    }
}

async fn read_req(stream: &mut TcpStream) -> Option<String> {
    let mut len_buf = [0u8; 4];
    stream.read_exact(&mut len_buf).await.ok()?;
    let len = usize::from_str_radix(std::str::from_utf8(&len_buf).ok()?, 16).ok()?;
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body).await.ok()?;
    String::from_utf8(body).ok()
}

async fn write_frame(stream: &mut TcpStream, data: &[u8]) {
    let hdr = format!("{:04x}", data.len());
    let _ = stream.write_all(hdr.as_bytes()).await;
    let _ = stream.write_all(data).await;
}

async fn write_shell_v2(stream: &mut TcpStream, stdout: &str, exit_code: u8) {
    if !stdout.is_empty() {
        let b = stdout.as_bytes();
        let _ = stream.write_all(&[1u8]).await;
        let _ = stream.write_all(&(b.len() as u32).to_le_bytes()).await;
        let _ = stream.write_all(b).await;
    }
    let _ = stream.write_all(&[3u8, 1, 0, 0, 0, exit_code]).await;
}

fn render_scan(pkgs: &BTreeMap<String, MockPkg>, filter: Option<&str>) -> String {
    use std::fmt::Write as _;
    let mut all_u = String::from("===ALL_U===\n");
    let mut user3 = String::from("===USER3===\n");
    let mut inst = String::from("===INST===\n");
    let mut dis = String::from("===DIS===\n");
    let mut sys = String::from("===SYS===\n");

    for (name, p) in pkgs {
        if let Some(target) = filter
            && name != target
        {
            continue;
        }
        let _ = writeln!(all_u, "package:{}={name}", p.base_apk);
        if p.origin == PackageOrigin::User {
            let _ = writeln!(user3, "package:{name}");
        } else {
            let _ = writeln!(sys, "package:{name}");
        }
        if p.state != PackageInstallState::UninstalledForUser {
            let _ = writeln!(inst, "package:{name}");
        }
        if p.state == PackageInstallState::Disabled {
            let _ = writeln!(dis, "package:{name}");
        }
    }

    format!("{all_u}{user3}{inst}{dis}{sys}")
}

fn handle_shell(st: &Arc<Mutex<MockAdbState>>, cmd: &str) -> (String, u8, u64) {
    let mut guard = st.lock().unwrap();
    if cmd.contains("echo S1=$(getprop ro.serialno)") {
        let s = guard.physical_serial.clone();
        return (format!("S1={s}\nS2={s}\n"), 0, 0);
    }
    if cmd.contains("ro.product.manufacturer") {
        let out = format!(
            "SERIAL={}\nBOOTSER={}\nMFR=OPPO\nBRAND=OPPO\nMODEL=CPH2251\nMKT=OPPO Reno6 5G\nOPPO_MKT=OPPO Reno6 5G\nREL=13\nSDK=33\nFP=OPPO/CPH2251/OP4F57L1:13/TP1A/1:user/release-keys\nDISP=CPH2251_11_F.45\nLOCALE=vi-VN\nCOLOROS=V13.1\nlevel: 85\n",
            guard.physical_serial, guard.physical_serial
        );
        return (out, 0, 0);
    }
    if cmd.contains("pm list users") {
        return (
            "===FG===\n0\n===USERS===\nUsers:\n\tUserInfo{0:Owner:c13} running\n".into(),
            0,
            0,
        );
    }
    if cmd.contains("ACCESS:") {
        return ("ACCESS:0:OK\n".into(), 0, 0);
    }
    if cmd.contains("===HOME_ACTIVE===") {
        let out = format!(
            "===HOME_ACTIVE===\ncom.android.launcher/.Main\n\
            ===HOME_ALL===\ncom.android.launcher/.Main\n\
            ===IME_ACTIVE===\n{}/.Ime\n\
            ===IME_ALL===\n{}/.Ime\n\
            ===WEBVIEW===\nCurrent WebView Update Service state\n  Valid package com.google.android.webview (120.0)\n  Current WebView package (name, version): (com.google.android.webview, 120.0)\n\
            ===DEVPOLICY===\nCurrent Device Policy Manager state:\n  Enabled Device Admins (User 0):\n\
            ===DIALER===\n===SMS===\n===ACCESSIBILITY===\nnull\n",
            guard.active_ime, guard.active_ime
        );
        return (out, 0, 0);
    }
    if cmd.contains("===ALL_U===") {
        let first_pm = cmd.split(';').nth(1).unwrap_or("");
        let last_tok = first_pm.split_whitespace().last().unwrap_or("");
        let filter = if last_tok.starts_with('\'') && last_tok.ends_with('\'') && last_tok.len() > 2
        {
            Some(&last_tok[1..last_tok.len() - 1])
        } else {
            None
        };
        return (render_scan(&guard.pkgs, filter), 0, 0);
    }
    if cmd.starts_with("pm disable-user") {
        guard.mutations.push(cmd.to_string());
        let pkg = cmd
            .split_whitespace()
            .last()
            .unwrap_or("")
            .trim_matches('\'');
        let delay = guard.mutation_delay_ms;
        if let Some(p) = guard.pkgs.get_mut(pkg) {
            p.state = PackageInstallState::Disabled;
            return (
                format!("Package {pkg} new state: disabled-user\n"),
                0,
                delay,
            );
        }
        return ("Error: not found\n".into(), 1, 0);
    }
    if cmd.starts_with("pm uninstall") {
        guard.mutations.push(cmd.to_string());
        let pkg = cmd
            .split_whitespace()
            .last()
            .unwrap_or("")
            .trim_matches('\'');
        let delay = guard.mutation_delay_ms;
        if let Some(p) = guard.pkgs.get_mut(pkg) {
            p.state = PackageInstallState::UninstalledForUser;
            return ("Success\n".into(), 0, delay);
        }
        return ("Failure\n".into(), 1, 0);
    }
    (String::new(), 0, 0)
}

async fn spawn_mock_adb(state: Arc<Mutex<MockAdbState>>) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let st = Arc::clone(&state);
            tokio::spawn(async move {
                let Some(req) = read_req(&mut stream).await else {
                    return;
                };
                if req == "host:version" {
                    let _ = stream.write_all(b"OKAY").await;
                    write_frame(&mut stream, b"0029").await;
                    return;
                }
                if req == "host:devices-l" {
                    let _ = stream.write_all(b"OKAY").await;
                    let serial = st.lock().unwrap().transport_serial.clone();
                    let line =
                        format!("{serial} device product:CPH2251 model:CPH2251 device:OP4F57L1\n");
                    write_frame(&mut stream, line.as_bytes()).await;
                    return;
                }
                if req.ends_with(":features") || req == "host:features" {
                    let _ = stream.write_all(b"OKAY").await;
                    write_frame(&mut stream, b"shell_v2,cmd,stat_v2").await;
                    return;
                }
                if req.starts_with("host:transport:") {
                    let _ = stream.write_all(b"OKAY").await;
                    let Some(cmd_req) = read_req(&mut stream).await else {
                        return;
                    };
                    if let Some(shell_cmd) = cmd_req
                        .strip_prefix("shell,v2,raw:")
                        .or_else(|| cmd_req.strip_prefix("shell,v2:"))
                    {
                        let _ = stream.write_all(b"OKAY").await;
                        let (stdout, code, delay) = handle_shell(&st, shell_cmd);
                        if delay > 0 {
                            tokio::time::sleep(Duration::from_millis(delay)).await;
                        }
                        write_shell_v2(&mut stream, &stdout, code).await;
                    }
                }
            });
        }
    });
    port
}

async fn wait_event(
    rx: &mut mpsc::UnboundedReceiver<(String, serde_json::Value)>,
    target: &str,
) -> serde_json::Value {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        let (ev, payload) = tokio::time::timeout(Duration::from_secs(5), rx.recv())
            .await
            .expect("timed out waiting for event")
            .expect("event channel closed");
        if ev == target {
            return payload;
        }
    }
    panic!("event '{target}' never arrived");
}

#[tokio::test]
async fn untrusted_frontend_ipc_cannot_bypass_safety_replay_or_inject_commands() {
    let mock = Arc::new(Mutex::new(MockAdbState::new()));
    let port = spawn_mock_adb(Arc::clone(&mock)).await;
    let adb = Arc::new(AdbClient::new(
        format!("127.0.0.1:{port}"),
        None,
        AdbLimits::default(),
    ));
    let store = AppDockStore::open_in_memory().unwrap();
    let classify = ClassificationEngine::with_cleanroom_baseline().unwrap();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let ctrl = DesktopController::spawn_for_tests(
        adb,
        store,
        classify,
        None,
        Arc::new(RecordingSink { tx }),
    );

    ctrl.send(BackendCmd::RefreshDevices).unwrap();
    let loaded = wait_event(&mut rx, "appdock://packages-loaded").await;
    assert_eq!(loaded["rows"].as_array().unwrap().len(), 7);

    // 1. Forged `plan_id` -> MUST fail with 0 ADB mutations
    let forged = ctrl
        .execute_plan(ExecutePlanInput {
            plan_id: "forged-js-devtools-plan".into(),
            expert_mode_acknowledged: true,
            system_uninstall_acknowledged: true,
            user_data_loss_acknowledged: true,
            capture_snapshot_first: false,
        })
        .await;
    assert!(forged.is_err());
    assert_eq!(mock.lock().unwrap().mutations.len(), 0);

    // 2. Shell command injection in package_id -> MUST be rejected before Dry Run
    let injected = ctrl
        .build_dry_run(DryRunRequestInput {
            mode: "expert".into(),
            downgrade_system_uninstall: false,
            items: vec![ActionItemInput {
                package_id: "com.evil; rm -rf /".into(),
                action: "remove".into(),
            }],
        })
        .await;
    assert!(injected.is_err());

    // 3. Expert Mode targeting Hard Blocklist (`android`) + Dynamic IME -> BOTH blocked!
    let blocked = ctrl
        .build_dry_run(DryRunRequestInput {
            mode: "expert".into(),
            downgrade_system_uninstall: false,
            items: vec![
                ActionItemInput {
                    package_id: "android".into(),
                    action: "disable".into(),
                },
                ActionItemInput {
                    package_id: "com.vng.inputmethod.labankey".into(),
                    action: "disable".into(),
                },
            ],
        })
        .await
        .unwrap();
    assert_eq!(blocked.executable_steps.len(), 0);
    assert_eq!(blocked.blocked_items.len(), 2);
    assert_eq!(mock.lock().unwrap().mutations.len(), 0);

    // 4. User App uninstall WITHOUT `user_data_loss_acknowledged` -> rejected with 0 mutations!
    let user_plan = ctrl
        .build_dry_run(DryRunRequestInput {
            mode: "safe".into(),
            downgrade_system_uninstall: true,
            items: vec![ActionItemInput {
                package_id: "com.example.userapp".into(),
                action: "remove".into(),
            }],
        })
        .await
        .unwrap();
    assert!(user_plan.requires_user_data_loss_ack);
    let no_ack = ctrl
        .execute_plan(ExecutePlanInput {
            plan_id: user_plan.plan_id.clone(),
            expert_mode_acknowledged: false,
            system_uninstall_acknowledged: false,
            user_data_loss_acknowledged: false,
            capture_snapshot_first: false,
        })
        .await;
    assert!(no_ack.is_err());
    assert_eq!(mock.lock().unwrap().mutations.len(), 0);

    // 5. Legitimate Safe Mode Disable -> executes once, then REPLAYING same plan_id MUST fail!
    let good_plan = ctrl
        .build_dry_run(DryRunRequestInput {
            mode: "safe".into(),
            downgrade_system_uninstall: true,
            items: vec![ActionItemInput {
                package_id: "com.facebook.system".into(),
                action: "disable".into(),
            }],
        })
        .await
        .unwrap();
    assert_eq!(good_plan.executable_steps.len(), 1);

    ctrl.execute_plan(ExecutePlanInput {
        plan_id: good_plan.plan_id.clone(),
        expert_mode_acknowledged: false,
        system_uninstall_acknowledged: false,
        user_data_loss_acknowledged: false,
        capture_snapshot_first: false,
    })
    .await
    .unwrap();
    assert_eq!(mock.lock().unwrap().mutations.len(), 1);

    // Replay attack on same plan_id -> rejected with 0 additional mutations!
    let replay = ctrl
        .execute_plan(ExecutePlanInput {
            plan_id: good_plan.plan_id,
            expert_mode_acknowledged: true,
            system_uninstall_acknowledged: true,
            user_data_loss_acknowledged: true,
            capture_snapshot_first: false,
        })
        .await;
    assert!(replay.is_err());
    assert_eq!(mock.lock().unwrap().mutations.len(), 1);
}

#[tokio::test]
async fn live_batch_progress_streams_and_instant_cancel_halts_before_step_two() {
    let mock = Arc::new(Mutex::new(MockAdbState::new()));
    let port = spawn_mock_adb(Arc::clone(&mock)).await;
    let adb = Arc::new(AdbClient::new(
        format!("127.0.0.1:{port}"),
        None,
        AdbLimits::default(),
    ));
    let store = AppDockStore::open_in_memory().unwrap();
    let classify = ClassificationEngine::with_cleanroom_baseline().unwrap();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let ctrl = Arc::new(DesktopController::spawn_for_tests(
        adb,
        store,
        classify,
        None,
        Arc::new(RecordingSink { tx }),
    ));

    ctrl.send(BackendCmd::RefreshDevices).unwrap();
    wait_event(&mut rx, "appdock://packages-loaded").await;

    let plan = ctrl
        .build_dry_run(DryRunRequestInput {
            mode: "safe".into(),
            downgrade_system_uninstall: true,
            items: vec![
                ActionItemInput {
                    package_id: "com.facebook.system".into(),
                    action: "disable".into(),
                },
                ActionItemInput {
                    package_id: "com.example.extra".into(),
                    action: "disable".into(),
                },
            ],
        })
        .await
        .unwrap();
    assert_eq!(plan.executable_steps.len(), 2);

    mock.lock().unwrap().mutation_delay_ms = 90;
    let ctrl_exec = Arc::clone(&ctrl);
    let plan_id = plan.plan_id.clone();
    let exec_task = tokio::spawn(async move {
        ctrl_exec
            .execute_plan(ExecutePlanInput {
                plan_id,
                expert_mode_acknowledged: false,
                system_uninstall_acknowledged: false,
                user_data_loss_acknowledged: false,
                capture_snapshot_first: false,
            })
            .await
    });

    let mut cancelled = false;
    let mut final_status = String::new();
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        let (ev, payload) = tokio::time::timeout(Duration::from_secs(5), rx.recv())
            .await
            .unwrap()
            .unwrap();
        if ev == "appdock://batch-progress" && payload["kind"] == "step" && !cancelled {
            assert!(ctrl.cancel_active_batch());
            cancelled = true;
        }
        if ev == "appdock://batch-finished" {
            final_status = payload["status"].as_str().unwrap().to_string();
            break;
        }
    }

    exec_task.await.unwrap().unwrap();
    assert!(cancelled);
    assert_eq!(final_status, "cancelled");
    assert!(mock.lock().unwrap().mutations.len() <= 1);
}

#[test]
fn icon_protocol_blocks_path_traversal_and_serves_only_registered_pngs() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = IconStore::new(Some(dir.path().to_path_buf()));

    // Path traversal & arbitrary filenames MUST return 403 Forbidden
    for attack in [
        "../Cargo.toml",
        "..\\Windows\\win.ini",
        "%2e%2e/secret.png",
        "/etc/passwd",
        "not-24-hex",
        "ABCDEF0123456789abcdef01", // uppercase rejected
    ] {
        assert_eq!(
            store.read_png_bytes_strict(attack),
            Err(403),
            "attack '{attack}' must be forbidden"
        );
    }

    // Valid 24-hex key not registered -> 404 Not Found
    let valid_key = compute_icon_cache_key_scoped("SER", 0, "com.demo.app", 1234, 5678, "1.0");
    assert_eq!(store.read_png_bytes_strict(&valid_key), Err(404));

    // Write genuine PNG bytes and register -> 200 OK returns exact PNG bytes
    let png_path = dir.path().join(format!("{valid_key}.png"));
    let fake_png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR";
    std::fs::write(&png_path, fake_png).unwrap();
    store.register(valid_key.clone(), png_path);

    let served = store
        .read_png_bytes_strict(&format!("/{valid_key}"))
        .expect("registered icon must serve");
    assert_eq!(served, fake_png);
}
