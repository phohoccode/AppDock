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
use appdock_desktop::dto::{
    ActionItemInput, DryRunRequestInput, ExecutePlanInput, ExportProfileInput,
};
use appdock_store::AppDockStore;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, mpsc};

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
    fail_inspect: bool,
    drop_on_pkg: Option<String>,
    device_online: bool,
    transport_id: Option<String>,
    probe_calls: usize,
    tcpip_ports: Vec<u16>,
    track_tx: broadcast::Sender<String>,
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
            "com.google.android.youtube".into(),
            MockPkg {
                origin: PackageOrigin::UpdatedSystem,
                state: PackageInstallState::Enabled,
                base_apk: "/data/app/YouTube/base.apk".into(),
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
        let (track_tx, _) = broadcast::channel(16);
        Self {
            physical_serial: "IPC_TEST_SERIAL".into(),
            transport_serial: "IPC_TEST_SERIAL".into(),
            active_ime: "com.vng.inputmethod.labankey".into(),
            pkgs,
            mutations: Vec::new(),
            mutation_delay_ms: 0,
            fail_inspect: false,
            drop_on_pkg: None,
            device_online: true,
            transport_id: None,
            probe_calls: 0,
            tcpip_ports: Vec::new(),
            track_tx,
        }
    }

    fn devices_l_payload(&self) -> String {
        if !self.device_online {
            return String::new();
        }
        if let Some(ref tid) = self.transport_id {
            format!(
                "{} device product:CPH2251 model:CPH2251 device:OP4F57L1 transport_id:{tid}\n",
                self.transport_serial
            )
        } else {
            format!(
                "{} device product:CPH2251 model:CPH2251 device:OP4F57L1\n",
                self.transport_serial
            )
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
        if p.origin == PackageOrigin::UpdatedSystem {
            let _ = writeln!(user3, "package:{name}");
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

fn handle_shell(st: &Arc<Mutex<MockAdbState>>, cmd: &str) -> Option<(String, u8, u64)> {
    let mut guard = st.lock().unwrap();
    if cmd.contains("dumpsys package") {
        if guard.fail_inspect {
            return None;
        }
        return Some(("versionName=1.0\nversionCode=1\n".into(), 0, 0));
    }
    if cmd.contains("echo S1=$(getprop ro.serialno)") {
        let s = guard.physical_serial.clone();
        return Some((format!("S1={s}\nS2={s}\n"), 0, 0));
    }
    if cmd.contains("ro.product.manufacturer") {
        guard.probe_calls += 1;
        let out = format!(
            "SERIAL={}\nBOOTSER={}\nMFR=OPPO\nBRAND=OPPO\nMODEL=CPH2251\nMKT=OPPO Reno6 5G\nOPPO_MKT=OPPO Reno6 5G\nREL=13\nSDK=33\nFP=OPPO/CPH2251/OP4F57L1:13/TP1A/1:user/release-keys\nDISP=CPH2251_11_F.45\nLOCALE=vi-VN\nCOLOROS=V13.1\nlevel: 85\n",
            guard.physical_serial, guard.physical_serial
        );
        return Some((out, 0, 0));
    }
    if cmd.contains("pm list users") {
        return Some((
            "===FG===\n0\n===USERS===\nUsers:\n\tUserInfo{0:Owner:c13} running\n".into(),
            0,
            0,
        ));
    }
    if cmd.contains("ACCESS:") {
        return Some(("ACCESS:0:OK\n".into(), 0, 0));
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
        return Some((out, 0, 0));
    }
    if cmd.contains("===ALL_U===") {
        let first_pm = cmd.split(';').nth(1).unwrap_or("");
        let last_tok = first_pm
            .split_whitespace()
            .last()
            .unwrap_or("")
            .trim_matches('\'');
        let filter = if last_tok.contains('.') || last_tok == "android" {
            Some(last_tok)
        } else {
            None
        };
        if let Some(target) = filter
            && guard.drop_on_pkg.as_deref() == Some(target)
            && guard.mutations.iter().any(|m| m.contains(target))
        {
            return None;
        }
        return Some((render_scan(&guard.pkgs, filter), 0, 0));
    }
    if cmd.starts_with("pm disable-user") {
        guard.mutations.push(cmd.to_string());
        let pkg = cmd
            .split_whitespace()
            .last()
            .unwrap_or("")
            .trim_matches('\'');
        if guard.drop_on_pkg.as_deref() == Some(pkg) {
            return None;
        }
        let delay = guard.mutation_delay_ms;
        if let Some(p) = guard.pkgs.get_mut(pkg) {
            p.state = PackageInstallState::Disabled;
            return Some((
                format!("Package {pkg} new state: disabled-user\n"),
                0,
                delay,
            ));
        }
        return Some(("Error: not found\n".into(), 1, 0));
    }
    if cmd.starts_with("pm uninstall") {
        guard.mutations.push(cmd.to_string());
        let pkg = cmd
            .split_whitespace()
            .last()
            .unwrap_or("")
            .trim_matches('\'');
        if guard.drop_on_pkg.as_deref() == Some(pkg) {
            return None;
        }
        let delay = guard.mutation_delay_ms;
        if let Some(p) = guard.pkgs.get_mut(pkg) {
            if p.origin == PackageOrigin::UpdatedSystem {
                p.origin = PackageOrigin::System;
                p.base_apk = "/system/app/YouTube/base.apk".into();
                p.state = PackageInstallState::Enabled;
            } else {
                p.state = PackageInstallState::UninstalledForUser;
            }
            return Some(("Success\n".into(), 0, delay));
        }
        return Some(("Failure\n".into(), 1, 0));
    }
    if cmd.contains("===BAT===") && cmd.contains("===MEM===") {
        return Some((
            "===BAT===\n  level: 85\n===MEM===\nMemTotal: 8000000 kB\nMemAvailable: 2400000 kB\n===DF===\n===PROP===\n===WM===\n===SET===\n".into(),
            0,
            0,
        ));
    }
    if cmd.contains("dumpsys meminfo") {
        return Some((
            "\
Total PSS by process:
    310,000K: android (pid 1000)
    180,000K: com.google.android.inputmethod.latin (pid 1500)
     95,000K: com.facebook.system (pid 2200)
     88,000K: com.example.userapp (pid 2300)
Total PSS by OOM adjustment:
     95,000K: Services
         95,000K: com.facebook.system (pid 2200)
     88,000K: Services
         88,000K: com.example.userapp (pid 2300)
Total RAM: 8,000,000K
"
            .into(),
            0,
            0,
        ));
    }
    if cmd.contains("dumpsys activity services") {
        return Some((
            "\
  * ServiceRecord{a1 u0 com.facebook.system/.SyncService}
  * ServiceRecord{a2 u0 com.example.userapp/.BgWorker}
"
            .into(),
            0,
            0,
        ));
    }
    if cmd.contains("===ACT===") && cmd.contains("===WIN===") {
        return Some((
            "\
===ACT===
  topResumedActivity=ActivityRecord{a1 u0 com.example.userapp/.PopupAdActivity t12}
===WIN===
  Window #1 Window{222 u0 com.example.userapp/.AdOverlay}:
    ty=APPLICATION_OVERLAY
    mHasSurface=true isOnScreen=true
"
            .into(),
            0,
            0,
        ));
    }
    Some((String::new(), 0, 0))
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
                    let line = st.lock().unwrap().devices_l_payload();
                    write_frame(&mut stream, line.as_bytes()).await;
                    return;
                }
                if req == "host:track-devices-l" {
                    let _ = stream.write_all(b"OKAY").await;
                    let (initial, mut rx) = {
                        let g = st.lock().unwrap();
                        (g.devices_l_payload(), g.track_tx.subscribe())
                    };
                    write_frame(&mut stream, initial.as_bytes()).await;
                    while let Ok(frame) = rx.recv().await {
                        write_frame(&mut stream, frame.as_bytes()).await;
                    }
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
                    if let Some(port_str) = cmd_req.strip_prefix("tcpip:") {
                        let _ = stream.write_all(b"OKAY").await;
                        if let Ok(p) = port_str.parse::<u16>() {
                            st.lock().unwrap().tcpip_ports.push(p);
                            let msg = format!("restarting in TCP mode port: {p}\n");
                            let _ = stream.write_all(msg.as_bytes()).await;
                        }
                        let _ = stream.shutdown().await;
                        return;
                    }
                    if let Some(shell_cmd) = cmd_req
                        .strip_prefix("shell,v2,raw:")
                        .or_else(|| cmd_req.strip_prefix("shell,v2:"))
                    {
                        let _ = stream.write_all(b"OKAY").await;
                        if let Some((stdout, code, delay)) = handle_shell(&st, shell_cmd) {
                            if delay > 0 {
                                tokio::time::sleep(Duration::from_millis(delay)).await;
                            }
                            write_shell_v2(&mut stream, &stdout, code).await;
                        } else {
                            let _ = stream.shutdown().await;
                        }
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
    assert_eq!(loaded["rows"].as_array().unwrap().len(), 8);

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

#[tokio::test]
async fn authoritative_last_packages_syncs_all_consumers_immediately_after_batch_without_refresh() {
    let dir = tempfile::TempDir::new().unwrap();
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
    wait_event(&mut rx, "appdock://packages-loaded").await;

    // 1. Capture baseline snapshot BEFORE mutation
    ctrl.send(BackendCmd::CaptureSnapshot {
        label: "Before batch".into(),
    })
    .unwrap();
    let hist = wait_event(&mut rx, "appdock://history-loaded").await;
    let snap_id = hist["snapshots"][0]["snapshotId"]
        .as_str()
        .unwrap()
        .to_string();

    // 2. Disable com.facebook.system — do NOT call RefreshDevices afterwards!
    let plan = ctrl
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
    ctrl.execute_plan(ExecutePlanInput {
        plan_id: plan.plan_id,
        expert_mode_acknowledged: false,
        system_uninstall_acknowledged: false,
        user_data_loss_acknowledged: false,
        capture_snapshot_first: false,
    })
    .await
    .unwrap();

    let delta = wait_event(&mut rx, "appdock://package-delta").await;
    assert_eq!(delta["packageId"], "com.facebook.system");
    assert_eq!(delta["state"], "disabled");

    // Consumer A: Snapshot Diff MUST immediately detect com.facebook.system changed!
    let diff = ctrl.diff_snapshot(snap_id).await.unwrap();
    assert_eq!(diff.state_changes.len(), 1);
    assert_eq!(diff.state_changes[0].package_id, "com.facebook.system");
    assert_eq!(diff.state_changes[0].live_state, "Disabled");
    assert_eq!(diff.state_changes[0].snapshot_state, "Enabled");

    // Consumer B: Emergency Recovery Scripts MUST include newly disabled app!
    let scripts_dir = dir.path().join("recovery");
    ctrl.send(BackendCmd::ExportRecoveryScripts {
        dest_dir: scripts_dir.clone(),
    })
    .unwrap();
    let script_notice = wait_event(&mut rx, "appdock://notice").await;
    assert_eq!(script_notice["level"], "success");
    let bat = std::fs::read_to_string(scripts_dir.join("appdock_recovery_IPC_TEST_SERIAL_u0.bat"))
        .unwrap();
    assert!(bat.contains("pm enable --user 0 com.facebook.system"));

    // Consumer C: Export Profile (current setup) MUST capture newly disabled app!
    let prof_path = dir.path().join("cleanup.appdock-profile.json");
    ctrl.send(BackendCmd::ExportProfile {
        input: ExportProfileInput {
            name: "Post-Batch".into(),
            description: "Authoritative test".into(),
            dest_path: prof_path.to_string_lossy().to_string(),
            selected_only: None,
        },
    })
    .unwrap();
    let prof_notice = wait_event(&mut rx, "appdock://notice").await;
    assert_eq!(prof_notice["level"], "success");
    let prof_raw = std::fs::read_to_string(&prof_path).unwrap();
    assert!(prof_raw.contains("com.facebook.system"));

    // Consumer D: Profile Evaluation MUST recognize com.facebook.system is already satisfied!
    let eval = ctrl.load_profile(prof_path).await.unwrap();
    assert_eq!(eval.already_satisfied_count, 1);
    assert_eq!(eval.ready_count, 0);

    // Consumer E: Reclassification MUST preserve post-batch disabled state (never revert rows)!
    ctrl.send(BackendCmd::SetExternalCatalogEnabled { enabled: false })
        .unwrap();
    let recls = wait_event(&mut rx, "appdock://packages-reclassified").await;
    let fb_row = recls["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["packageId"] == "com.facebook.system")
        .unwrap();
    assert_eq!(fb_row["state"], "disabled");
}

#[tokio::test]
async fn disconnect_mid_batch_never_fabricates_state_and_reconcile_syncs_authoritatively() {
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
    wait_event(&mut rx, "appdock://packages-loaded").await;

    // Step 1 succeeds (`com.facebook.system`), Step 2 drops socket mid-command (`com.example.extra`)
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

    mock.lock().unwrap().drop_on_pkg = Some("com.example.extra".into());
    ctrl.execute_plan(ExecutePlanInput {
        plan_id: plan.plan_id,
        expert_mode_acknowledged: false,
        system_uninstall_acknowledged: false,
        user_data_loss_acknowledged: false,
        capture_snapshot_first: false,
    })
    .await
    .unwrap();

    let fin = wait_event(&mut rx, "appdock://batch-finished").await;
    assert_eq!(fin["status"], "interrupted");
    assert_eq!(fin["succeeded"], 1);
    assert!(fin["unresolvedJournalCount"].as_u64().unwrap() >= 1);

    // Reclassify: com.facebook.system MUST be disabled, com.example.extra MUST still be enabled
    // (never fabricated as disabled while unverified!).
    ctrl.send(BackendCmd::SetExternalCatalogEnabled { enabled: false })
        .unwrap();
    let recls = wait_event(&mut rx, "appdock://packages-reclassified").await;
    let rows = recls["rows"].as_array().unwrap();
    assert_eq!(
        rows.iter()
            .find(|r| r["packageId"] == "com.facebook.system")
            .unwrap()["state"],
        "disabled"
    );
    assert_eq!(
        rows.iter()
            .find(|r| r["packageId"] == "com.example.extra")
            .unwrap()["state"],
        "enabled"
    );

    // Simulate reconnect + reconcile: device still had com.example.extra enabled -> reconciled cleanly
    mock.lock().unwrap().drop_on_pkg = None;
    ctrl.send(BackendCmd::ReconcileJournal).unwrap();
    let rec_ev = wait_event(&mut rx, "appdock://journal-reconciled").await;
    assert_eq!(rec_ev["unresolvedCount"], 0);
}

#[tokio::test]
async fn inspect_error_emits_error_event_and_hotplug_tracks_disconnect_and_reconnect() {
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
    let ctrl = DesktopController::spawn_for_tests_with_adb(
        adb,
        store,
        classify,
        None,
        Arc::new(RecordingSink { tx }),
        true,
    );

    ctrl.send(BackendCmd::RefreshDevices).unwrap();
    wait_event(&mut rx, "appdock://packages-loaded").await;

    // 1. Inspect failure MUST emit `appdock://package-details-error` (no stuck spinner)
    mock.lock().unwrap().fail_inspect = true;
    ctrl.send(BackendCmd::InspectPackage {
        package_id: appdock_android::PackageId::parse("com.facebook.system").unwrap(),
    })
    .unwrap();
    let err_ev = wait_event(&mut rx, "appdock://package-details-error").await;
    assert_eq!(err_ev["packageId"], "com.facebook.system");

    // 2. Push hotplug disconnect over `host:track-devices-l` -> auto device-disconnected!
    tokio::time::sleep(Duration::from_millis(80)).await;
    {
        let mut g = mock.lock().unwrap();
        g.device_online = false;
        let _ = g.track_tx.send(String::new());
    }
    wait_event(&mut rx, "appdock://device-disconnected").await;

    // 3. Push hotplug reconnect over `host:track-devices-l` -> auto packages-loaded!
    {
        let mut g = mock.lock().unwrap();
        g.device_online = true;
        let payload = g.devices_l_payload();
        let _ = g.track_tx.send(payload);
    }
    let reloaded = wait_event(&mut rx, "appdock://packages-loaded").await;
    assert_eq!(reloaded["rows"].as_array().unwrap().len(), 8);
}

#[tokio::test]
async fn enable_usb_tcpip_enforces_confirmation_and_reset_updates_and_keep_data_validate_safely() {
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
    let ctrl = DesktopController::spawn_for_tests_with_adb(
        adb,
        store,
        classify,
        None,
        Arc::new(RecordingSink { tx }),
        false,
    );

    ctrl.send(BackendCmd::RefreshDevices).unwrap();
    wait_event(&mut rx, "appdock://packages-loaded").await;

    // 1. Enable TCP/IP without confirmation MUST fail
    assert!(ctrl.enable_usb_tcpip(5555, false).await.is_err());
    assert_eq!(mock.lock().unwrap().tcpip_ports.len(), 0);

    // 2. Confirmed Enable TCP/IP on USB device succeeds
    let msg = ctrl.enable_usb_tcpip(5555, true).await.unwrap();
    assert!(msg.contains("5555"));
    assert_eq!(mock.lock().unwrap().tcpip_ports, vec![5555]);

    // 3. Reset Updates on UpdatedSystem (`com.google.android.youtube`) passes SafetyEngine cleanly
    let reset_plan = ctrl
        .build_dry_run(DryRunRequestInput {
            mode: "safe".into(),
            downgrade_system_uninstall: true,
            items: vec![ActionItemInput {
                package_id: "com.google.android.youtube".into(),
                action: "resetUpdates".into(),
            }],
        })
        .await
        .unwrap();
    assert_eq!(reset_plan.executable_steps.len(), 1);
    assert_eq!(
        reset_plan.executable_steps[0].effective_action,
        "resetUpdates"
    );

    // 4. Uninstall with keep_data (`removeKeepData`) produces `-k` command & keeps user data-loss ack
    let keep_plan = ctrl
        .build_dry_run(DryRunRequestInput {
            mode: "safe".into(),
            downgrade_system_uninstall: true,
            items: vec![ActionItemInput {
                package_id: "com.example.userapp".into(),
                action: "removeKeepData".into(),
            }],
        })
        .await
        .unwrap();
    assert_eq!(keep_plan.executable_steps.len(), 1);
    assert_eq!(
        keep_plan.executable_steps[0].effective_action,
        "removeKeepData"
    );
    assert!(
        keep_plan.executable_steps[0]
            .adb_commands
            .iter()
            .any(|c| c.contains("pm uninstall -k --user 0 com.example.userapp"))
    );
    assert!(keep_plan.requires_user_data_loss_ack);

    // 5. RefreshDevices reloads packages cleanly for an already-selected device (ported legacy regression)
    ctrl.send(BackendCmd::RefreshDevices).unwrap();
    let refreshed = wait_event(&mut rx, "appdock://packages-loaded").await;
    assert_eq!(refreshed["rows"].as_array().unwrap().len(), 8);
}

#[tokio::test]
async fn device_swap_aborts_with_zero_mutations_and_dtos_hide_raw_uuids_and_debug_strings() {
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
    wait_event(&mut rx, "appdock://packages-loaded").await;

    // Safe Mode remove on system app downgrades to disable -> friendly bilingual warning (no Rust Debug!)
    let plan = ctrl
        .build_dry_run(DryRunRequestInput {
            mode: "safe".into(),
            downgrade_system_uninstall: true,
            items: vec![ActionItemInput {
                package_id: "com.facebook.system".into(),
                action: "remove".into(),
            }],
        })
        .await
        .unwrap();
    assert_eq!(plan.executable_steps.len(), 1);
    assert_eq!(plan.executable_steps[0].effective_action, "disable");
    assert!(!plan.warnings.is_empty());
    assert!(!plan.warnings[0].en.contains("DowngradedToDisable"));
    assert!(!plan.warnings[0].vi.contains("DowngradedToDisable"));

    // Snapshot DTO label hides internal auto-op UUIDs
    ctrl.send(BackendCmd::CaptureSnapshot {
        label: "Auto pre-operation (12345678-1234-1234-1234-123456789abc)".into(),
    })
    .unwrap();
    let hist = wait_event(&mut rx, "appdock://history-loaded").await;
    let label_en = hist["snapshots"][0]["labelEn"].as_str().unwrap();
    assert_eq!(label_en, "Auto-saved before changes");
    assert!(!label_en.contains("12345678"));

    // Device swap attack BEFORE execute_plan: physical serial changes on live device!
    mock.lock().unwrap().physical_serial = "SWAPPED_OTHER_PHONE".into();
    let swap_res = ctrl
        .execute_plan(ExecutePlanInput {
            plan_id: plan.plan_id,
            expert_mode_acknowledged: false,
            system_uninstall_acknowledged: false,
            user_data_loss_acknowledged: false,
            capture_snapshot_first: false,
        })
        .await;
    assert!(swap_res.is_err());
    assert_eq!(mock.lock().unwrap().mutations.len(), 0);
}

fn write_minimal_valid_apk(path: &std::path::Path) {
    // Minimal stored (method 0) ZIP containing a binary AndroidManifest.xml (0x00080003 magic).
    const NAME: &[u8] = b"AndroidManifest.xml";
    const DATA: &[u8] = &[0x03, 0x00, 0x08, 0x00, 0x10, 0x00, 0x00, 0x00];
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in DATA {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if (crc & 1) != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    crc = !crc;

    let mut buf = Vec::new();
    // Local file header
    buf.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
    buf.extend_from_slice(&20u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&crc.to_le_bytes());
    buf.extend_from_slice(&(DATA.len() as u32).to_le_bytes());
    buf.extend_from_slice(&(DATA.len() as u32).to_le_bytes());
    buf.extend_from_slice(&(NAME.len() as u16).to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(NAME);
    buf.extend_from_slice(DATA);

    let cd_offset = buf.len() as u32;
    // Central directory header
    buf.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
    buf.extend_from_slice(&20u16.to_le_bytes());
    buf.extend_from_slice(&20u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&crc.to_le_bytes());
    buf.extend_from_slice(&(DATA.len() as u32).to_le_bytes());
    buf.extend_from_slice(&(DATA.len() as u32).to_le_bytes());
    buf.extend_from_slice(&(NAME.len() as u16).to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(NAME);
    let cd_size = (buf.len() as u32) - cd_offset;

    // End of central directory
    buf.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&cd_size.to_le_bytes());
    buf.extend_from_slice(&cd_offset.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());

    std::fs::write(path, buf).unwrap();
}

#[tokio::test]
async fn apk_install_error_emits_single_status_event_without_duplicate_notice() {
    let dir = tempfile::TempDir::new().unwrap();
    let apk_path = dir.path().join("demo.apk");
    write_minimal_valid_apk(&apk_path);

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
    wait_event(&mut rx, "appdock://packages-loaded").await;

    // Trigger device identity mismatch during install -> Err(CoreError::DeviceIdentityMismatch)
    mock.lock().unwrap().physical_serial = "WRONG_INSTALL_TARGET".into();
    ctrl.send(BackendCmd::InstallApks {
        paths: vec![apk_path],
        allow_downgrade: false,
        grant_runtime_permissions: false,
    })
    .unwrap();

    let mut failed_events = 0;
    let mut error_notices = 0;
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        match tokio::time::timeout(Duration::from_millis(250), rx.recv()).await {
            Ok(Some((ev, payload))) => {
                if ev == "appdock://apk-install" && payload["running"] == false {
                    assert_eq!(payload["outcome"], "failed");
                    failed_events += 1;
                } else if ev == "appdock://notice" && payload["level"] == "error" {
                    error_notices += 1;
                }
            }
            _ => {
                if failed_events > 0 {
                    break;
                }
            }
        }
    }
    assert_eq!(failed_events, 1);
    assert_eq!(error_notices, 0);
}

#[tokio::test]
async fn system_tweaks_and_batch_restrict_enforce_safety_bounds_and_no_replay() {
    use appdock_desktop::dto::BatchRestrictInput;
    use appdock_safety::{PrivateDnsMode, SystemTweakAction};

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
    wait_event(&mut rx, "appdock://packages-loaded").await;

    // 1. Forged tweak plan ID MUST fail
    assert!(
        ctrl.execute_tweak_plan("forged-tweak-id".into())
            .await
            .is_err()
    );

    // 2. Out-of-bounds DPI and DNS command injection MUST be rejected at validation time
    assert!(
        ctrl.build_tweak_plan(SystemTweakAction::SetDisplayDensity { dpi: 999 })
            .await
            .is_err()
    );
    assert!(
        ctrl.build_tweak_plan(SystemTweakAction::SetPrivateDns {
            mode: PrivateDnsMode::Hostname,
            hostname: Some("dns.adguard.com; rm -rf /".into()),
        })
        .await
        .is_err()
    );

    // 3. Valid Private DNS tweak succeeds ONCE, then replay MUST fail
    let preview = ctrl
        .build_tweak_plan(SystemTweakAction::SetPrivateDns {
            mode: PrivateDnsMode::Hostname,
            hostname: Some("dns.adguard-dns.com".into()),
        })
        .await
        .expect("valid DNS tweak should plan");
    assert!(
        preview
            .adb_commands
            .iter()
            .any(|c| c.contains("dns.adguard-dns.com"))
    );
    ctrl.execute_tweak_plan(preview.plan_id.clone())
        .await
        .expect("sealed tweak plan should execute once");
    assert!(
        ctrl.execute_tweak_plan(preview.plan_id).await.is_err(),
        "replaying executed tweak plan must fail"
    );

    // 4. Batch Restrict Background MUST block hard-blocklisted `android` while allowing user app
    let report = ctrl
        .batch_restrict_background(BatchRestrictInput {
            package_ids: vec!["android".into(), "com.example.userapp".into()],
            mode: "safe".into(),
        })
        .await
        .expect("batch restrict should return report");
    assert!(
        report.blocked.iter().any(|b| b.package_id == "android"),
        "hard-blocklisted `android` must be blocked by Safety Engine"
    );
    assert!(
        report
            .succeeded
            .contains(&"com.example.userapp".to_string()),
        "user app should be restricted cleanly"
    );
}

#[tokio::test]
async fn smart_lag_doctor_excludes_locked_apps_live_ad_trap_emits_and_stops_and_ota_drift_fires_on_reenable()
 {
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
    wait_event(&mut rx, "appdock://packages-loaded").await;

    // 1. Smart Lag Doctor correlates RAM + services and NEVER suggests safety-locked packages
    let audit = ctrl
        .run_device_audit()
        .await
        .expect("device audit should succeed");
    assert_eq!(audit.mem_available_kb, Some(2_400_000));
    assert!(audit.active_services_count >= 2);
    assert!(
        audit
            .bloat_ram_hogs
            .iter()
            .any(|i| i.package_id == "com.facebook.system"),
        "recommended bloatware consuming RAM should be listed in bloat_ram_hogs"
    );
    let all_audit_pkgs: Vec<&str> = audit
        .bloat_ram_hogs
        .iter()
        .chain(audit.adware_suspects.iter())
        .chain(audit.background_drainers.iter())
        .map(|i| i.package_id.as_str())
        .collect();
    assert!(
        !all_audit_pkgs.contains(&"android"),
        "hard-blocklisted `android` must NEVER appear in Smart Lag Doctor recommendations"
    );
    assert!(
        !all_audit_pkgs.contains(&"com.google.android.inputmethod.latin"),
        "active IME must NEVER appear in Smart Lag Doctor recommendations"
    );

    // 2. Live Ad Trap emits real-time hit and stops cleanly on cancel
    ctrl.start_live_ad_trap(8).await.unwrap();
    let mut saw_hit = false;
    let trap_deadline = Instant::now() + Duration::from_secs(4);
    while Instant::now() < trap_deadline {
        if let Ok(Some((ev, payload))) =
            tokio::time::timeout(Duration::from_millis(500), rx.recv()).await
            && ev == "appdock://ad-trap-event"
            && payload["hit"].is_object()
        {
            assert_eq!(payload["hit"]["packageId"], "com.example.userapp");
            saw_hit = true;
            break;
        }
    }
    assert!(
        saw_hit,
        "Live Ad Trap must emit hit for active overlay/foreground culprit"
    );

    ctrl.stop_live_ad_trap().unwrap();
    let mut saw_stopped = false;
    let stop_deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < stop_deadline {
        if let Ok(Some((ev, payload))) =
            tokio::time::timeout(Duration::from_millis(400), rx.recv()).await
            && ev == "appdock://ad-trap-event"
            && payload["running"] == false
        {
            saw_stopped = true;
            break;
        }
    }
    assert!(saw_stopped, "StopLiveAdTrap must emit running=false");

    // 3. OTA Bloatware Guard: disable com.facebook.system via Safety Engine, simulate OTA re-enabling it,
    //    then RefreshDevices -> `appdock://ota-drift` MUST detect it automatically!
    let plan = ctrl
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
    ctrl.execute_plan(ExecutePlanInput {
        plan_id: plan.plan_id,
        expert_mode_acknowledged: false,
        system_uninstall_acknowledged: false,
        user_data_loss_acknowledged: false,
        capture_snapshot_first: false,
    })
    .await
    .unwrap();
    let fin = wait_event(&mut rx, "appdock://batch-finished").await;
    assert_eq!(fin["succeeded"], 1);
    let completed = fin["completedItems"].as_array().unwrap();
    assert_eq!(completed.len(), 1);
    assert_eq!(completed[0]["packageId"], "com.facebook.system");
    assert_eq!(completed[0]["action"], "disable");

    // 3b. ForceStop emits `appdock://package-stopped` so Running Processes updates immediately
    ctrl.send(BackendCmd::ForceStopPackage {
        package_id: appdock_android::PackageId::parse("com.example.userapp").unwrap(),
    })
    .unwrap();
    let stopped = wait_event(&mut rx, "appdock://package-stopped").await;
    assert_eq!(stopped["packageId"], "com.example.userapp");

    // Simulate OEM OTA update flipping com.facebook.system back to Enabled behind AppDock's back
    mock.lock()
        .unwrap()
        .pkgs
        .get_mut("com.facebook.system")
        .unwrap()
        .state = PackageInstallState::Enabled;

    ctrl.send(BackendCmd::RefreshDevices).unwrap();
    let drift_ev = wait_event(&mut rx, "appdock://ota-drift").await;
    let items = drift_ev["items"].as_array().unwrap();
    assert!(
        items
            .iter()
            .any(|i| i["packageId"] == "com.facebook.system"),
        "OTA Bloatware Guard must detect com.facebook.system returning to Enabled"
    );
}

#[tokio::test]
async fn device_fingerprint_cache_reuses_within_session_and_invalidates_on_reconnect() {
    let mock = Arc::new(Mutex::new(MockAdbState::new()));
    mock.lock().unwrap().transport_id = Some("10".into());

    let port = spawn_mock_adb(Arc::clone(&mock)).await;
    let client = Arc::new(AdbClient::new(
        format!("127.0.0.1:{port}"),
        None,
        AdbLimits::default(),
    ));
    let dir = tempfile::tempdir().unwrap();
    let store = AppDockStore::open(&dir.path().join("cache.db")).unwrap();
    let classify = ClassificationEngine::with_cleanroom_baseline().unwrap();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let sink: Arc<dyn EventSink> = Arc::new(RecordingSink { tx });

    let ctrl = DesktopController::spawn_for_tests(client, store, classify, None, sink);

    // 1. Initial refresh probes device fingerprint once (transport_id = 10)
    ctrl.send(BackendCmd::RefreshDevices).unwrap();
    let _ = wait_event(&mut rx, "appdock://packages-loaded").await;
    assert_eq!(mock.lock().unwrap().probe_calls, 1);

    // 2. Repeated refresh within same uninterrupted session reuses cached fingerprint (0 extra probe!)
    ctrl.send(BackendCmd::RefreshDevices).unwrap();
    let _ = wait_event(&mut rx, "appdock://packages-loaded").await;
    assert_eq!(mock.lock().unwrap().probe_calls, 1);

    // 3. Reconnect assigns new ADB transport_id = 11 -> cache MUST invalidate and re-probe!
    mock.lock().unwrap().transport_id = Some("11".into());
    ctrl.send(BackendCmd::RefreshDevices).unwrap();
    let _ = wait_event(&mut rx, "appdock://packages-loaded").await;
    assert_eq!(mock.lock().unwrap().probe_calls, 2);
}
