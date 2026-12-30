#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::similar_names,
    clippy::format_push_string
)]

//! Exhaustive Phase 2 integration test suite over a stateful Mock ADB TCP server.
//!
//! Verifies:
//! - Dry-Run zero-mutation invariant
//! - End-to-end Disable -> Enable -> UninstallForUser -> RestoreExisting with post-condition verification
//! - Wrong device serial & mid-batch device swap abort
//! - Wrong / inaccessible Android user rejection & multi-user non-0 scoping (`--user 10`)
//! - Session generation bump (device reconnect mid-batch) immediate halt
//! - Stale execution plan rejection
//! - Pre-execution TOCTOU safety degradation & pre-step TOCTOU package state drift
//! - ADB disconnect / timeout mid-mutation: ZERO retries, `Uncertain` journal state, live-device reconciliation
//! - Hard crash before & after mutation + restart AppDock (reopen on-disk SQLite WAL) + live recovery & undo
//! - Duplicate operation rejection
//! - Batch cancellation mid-execution
//! - Snapshot consistency (Package State Snapshot vs User App Data honesty) + safe restore

use appdock_adb::{
    AdbClient, AdbConnectionKind, AdbLimits,
    protocol::{SHELL_V2_ID_EXIT, SHELL_V2_ID_STDOUT},
};
use appdock_android::{
    DeviceFingerprint, PackageId, PackageInstallState, PackageOrigin, RomFamily,
};
use appdock_core::{
    BatchExecutor, CoreError, DeviceLockRegistry, DryRunPlanner, ExecutionOptions,
    ReconciledItemOutcome, RecoveryEngine, SnapshotEngine, StepExecutionOutcome,
};
use appdock_safety::{
    OperationTarget, PackageAction, PlanItemRequest, PlanRequest, SafetyError, SafetyMode,
    UserAcknowledgments,
};
use appdock_store::{
    AppDockStore, JournalItemStatus, JournalOperationRecord, JournalOperationStatus, NewJournalItem,
};
use jiff::Timestamp;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug)]
struct MockPkg {
    origin: PackageOrigin,
    state: PackageInstallState,
    base_apk: String,
}

#[derive(Clone, Debug)]
enum FaultInjection {
    None,
    /// Drops the TCP connection AFTER applying mutation on the simulated device (worst-case unknown outcome!).
    DropAfterMutating(String),
    /// Drops the TCP connection WITHOUT applying mutation on the simulated device.
    DropBeforeMutating(String),
    /// Sleeps past client timeout without replying.
    TimeoutOnMutating(String),
    /// Returns a different `ro.serialno` once `mutation_count >= trigger_after`.
    SwapPhysicalSerialAfter {
        trigger_after_mutations: usize,
        new_serial: String,
    },
    /// Simulates user switching active IME to `pkg` after Dry Run completes.
    BecomeActiveImeOnSecondProbe(String),
}

struct MockDeviceState {
    physical_serial: String,
    transport_serial: String,
    active_ime: String,
    probe_count: usize,
    // user_id -> (package_id -> MockPkg)
    users_pkgs: BTreeMap<u32, BTreeMap<String, MockPkg>>,
    inaccessible_users: Vec<u32>,
    command_log: Vec<String>,
    mutation_commands: Vec<String>,
    fault: FaultInjection,
    /// Optional hook triggered right after N-th mutation finishes (e.g. to cancel token or bump session gen).
    on_after_mutation: Option<Arc<dyn Fn(usize) + Send + Sync>>,
}

impl MockDeviceState {
    fn default_state() -> Self {
        let mut u0 = BTreeMap::new();
        u0.insert(
            "com.oem.bloat1".into(),
            MockPkg {
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk: "/system/app/Bloat1/base.apk".into(),
            },
        );
        u0.insert(
            "com.oem.bloat2".into(),
            MockPkg {
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk: "/system/app/Bloat2/base.apk".into(),
            },
        );
        u0.insert(
            "com.oem.bloat3".into(),
            MockPkg {
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk: "/system/app/Bloat3/base.apk".into(),
            },
        );
        u0.insert(
            "com.example.userapp".into(),
            MockPkg {
                origin: PackageOrigin::User,
                state: PackageInstallState::Enabled,
                base_apk: "/data/app/UserApp/base.apk".into(),
            },
        );
        u0.insert(
            "com.oem.launcher".into(),
            MockPkg {
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk: "/system/priv-app/Launcher/base.apk".into(),
            },
        );
        u0.insert(
            "com.google.ime".into(),
            MockPkg {
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk: "/system/app/Gboard/base.apk".into(),
            },
        );
        u0.insert(
            "com.google.android.webview".into(),
            MockPkg {
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk: "/product/app/WebView/base.apk".into(),
            },
        );

        let mut u10 = BTreeMap::new();
        u10.insert(
            "com.work.bloat".into(),
            MockPkg {
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk: "/system/app/WorkBloat/base.apk".into(),
            },
        );

        let mut users_pkgs = BTreeMap::new();
        users_pkgs.insert(0, u0);
        users_pkgs.insert(10, u10);

        Self {
            physical_serial: "HW_MOCK_001".into(),
            transport_serial: "MOCK_USB_1".into(),
            active_ime: "com.google.ime".into(),
            probe_count: 0,
            users_pkgs,
            inaccessible_users: vec![95],
            command_log: Vec::new(),
            mutation_commands: Vec::new(),
            fault: FaultInjection::None,
            on_after_mutation: None,
        }
    }

    fn device_fingerprint(&self) -> DeviceFingerprint {
        DeviceFingerprint {
            transport_serial: self.transport_serial.clone(),
            physical_serial: self.physical_serial.clone(),
            display_name: "Mock Pixel 9".into(),
            manufacturer: "Google".into(),
            brand: "google".into(),
            model: "Pixel 9".into(),
            market_name: None,
            android_release: "15".into(),
            sdk_int: 35,
            build_fingerprint: "google/mock/mock:15".into(),
            build_display_id: "AP3A".into(),
            locale: "vi-VN".into(),
            rom_family: RomFamily::Pixel,
            form_factor: appdock_android::DeviceFormFactor::Phone,
            capabilities: appdock_android::DeviceCapabilities::default(),
            battery_percent: Some(95),
            connection: AdbConnectionKind::Usb,
        }
    }
}

async fn read_cmd(sock: &mut TcpStream) -> Option<String> {
    let mut len_buf = [0u8; 4];
    sock.read_exact(&mut len_buf).await.ok()?;
    let len = usize::from_str_radix(std::str::from_utf8(&len_buf).ok()?, 16).ok()?;
    let mut buf = vec![0u8; len];
    sock.read_exact(&mut buf).await.ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

async fn write_v2(sock: &mut TcpStream, stdout: &str, exit_code: u8) {
    let mut hdr = [0u8; 5];
    hdr[0] = SHELL_V2_ID_STDOUT;
    hdr[1..5].copy_from_slice(&(stdout.len() as u32).to_le_bytes());
    let _ = sock.write_all(&hdr).await;
    let _ = sock.write_all(stdout.as_bytes()).await;

    let exit_hdr = [SHELL_V2_ID_EXIT, 1, 0, 0, 0];
    let _ = sock.write_all(&exit_hdr).await;
    let _ = sock.write_all(&[exit_code]).await;
}

fn parse_user_arg(cmd: &str) -> u32 {
    let toks: Vec<&str> = cmd.split_whitespace().collect();
    for pair in toks.windows(2) {
        if pair[0] == "--user"
            && let Ok(u) = pair[1].parse::<u32>()
        {
            return u;
        }
    }
    0
}

fn render_pm_scan(pkgs: &BTreeMap<String, MockPkg>, filter_pkg: Option<&str>) -> String {
    let mut all_u = String::from("===ALL_U===\n");
    let mut user3 = String::from("===USER3===\n");
    let mut inst = String::from("===INST===\n");
    let mut dis = String::from("===DIS===\n");
    let mut sys = String::from("===SYS===\n");

    for (name, p) in pkgs {
        if let Some(f) = filter_pkg
            && !name.contains(f)
        {
            continue;
        }
        all_u.push_str(&format!("package:{}={name}\n", p.base_apk));
        if p.origin == PackageOrigin::User {
            user3.push_str(&format!("package:{name}\n"));
        } else {
            sys.push_str(&format!("package:{name}\n"));
        }
        if p.state != PackageInstallState::UninstalledForUser {
            inst.push_str(&format!("package:{name}\n"));
        }
        if p.state == PackageInstallState::Disabled {
            dis.push_str(&format!("package:{name}\n"));
        }
    }

    format!("{all_u}{user3}{inst}{dis}{sys}")
}

enum ActionResult {
    Reply(String, u8),
    DropSocket,
    SleepForever,
}

async fn start_mock_adb(state: Arc<Mutex<MockDeviceState>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();

    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let st = Arc::clone(&state);
            tokio::spawn(async move {
                let Some(cmd) = read_cmd(&mut sock).await else {
                    return;
                };
                if cmd == "host:version" {
                    let _ = sock.write_all(b"OKAY00040029").await;
                    return;
                }
                if !cmd.starts_with("host:transport:") {
                    return;
                }
                let _ = sock.write_all(b"OKAY").await;
                let Some(shell_cmd_raw) = read_cmd(&mut sock).await else {
                    return;
                };
                let shell_cmd = shell_cmd_raw
                    .strip_prefix("shell,v2,raw:")
                    .unwrap_or(&shell_cmd_raw)
                    .to_string();
                let _ = sock.write_all(b"OKAY").await;

                let action = {
                    let mut guard = st.lock().unwrap();
                    guard.command_log.push(shell_cmd.clone());

                    if shell_cmd.contains("echo S1=$(getprop ro.serialno)") {
                        let serial = match &guard.fault {
                            FaultInjection::SwapPhysicalSerialAfter {
                                trigger_after_mutations,
                                new_serial,
                            } if guard.mutation_commands.len() >= *trigger_after_mutations => {
                                new_serial.clone()
                            }
                            _ => guard.physical_serial.clone(),
                        };
                        ActionResult::Reply(format!("S1={serial}\nS2={serial}\n"), 0)
                    } else if shell_cmd.contains("pm list users") {
                        ActionResult::Reply(
                            "===FG===\n0\n===USERS===\nUsers:\n\
                             \tUserInfo{0:Owner:c13} running\n\
                             \tUserInfo{10:Work:1030} running\n\
                             \tUserInfo{95:DualApp:2000010} running\n"
                                .into(),
                            0,
                        )
                    } else if shell_cmd.contains("ACCESS:") {
                        let mut out = String::new();
                        for uid in [0u32, 10, 95] {
                            if guard.inaccessible_users.contains(&uid) {
                                out.push_str(&format!("ACCESS:{uid}:DENIED\n"));
                            } else {
                                out.push_str(&format!("ACCESS:{uid}:OK\n"));
                            }
                        }
                        ActionResult::Reply(out, 0)
                    } else if shell_cmd.contains("===HOME_ACTIVE===") {
                        guard.probe_count += 1;
                        let new_ime = match &guard.fault {
                            FaultInjection::BecomeActiveImeOnSecondProbe(pkg)
                                if guard.probe_count >= 2 =>
                            {
                                Some(pkg.clone())
                            }
                            _ => None,
                        };
                        if let Some(ime) = new_ime {
                            guard.active_ime = ime;
                        }
                        let ime = guard.active_ime.clone();
                        ActionResult::Reply(
                            format!(
                                "===HOME_ACTIVE===\ncom.oem.launcher/.Home\n\
                                 ===HOME_ALL===\ncom.oem.launcher/.Home\n\
                                 ===IME_ACTIVE===\n{ime}/.Ime\n\
                                 ===IME_ALL===\n{ime}/.Ime\n\
                                 ===WEBVIEW===\nCurrent WebView Update Service state\n\
                                 Valid package com.google.android.webview (130.0)\n\
                                 Current WebView package (name, version): (com.google.android.webview, 130.0)\n\
                                 ===DEVPOLICY===\nCurrent Device Policy Manager state:\n\
                                 Enabled Device Admins (User 0):\n\
                                 ===DIALER===\n===SMS===\n===ACCESSIBILITY===\nnull\n"
                            ),
                            0,
                        )
                    } else if shell_cmd.contains("===ALL_U===") {
                        let uid = parse_user_arg(&shell_cmd);
                        // Segment 0 is `echo ===ALL_U===`; segment 1 is `pm list packages -f -u --user <U> [<pkg>]`.
                        let pm_seg = shell_cmd.split(';').nth(1).unwrap_or("");
                        let toks: Vec<&str> = pm_seg.split_whitespace().collect();
                        let filter_pkg = toks.last().copied().filter(|t| {
                            !t.starts_with('-')
                                && t.parse::<u32>().is_err()
                                && *t != "packages"
                                && *t != "list"
                                && *t != "pm"
                        });
                        let pkgs = guard.users_pkgs.get(&uid).cloned().unwrap_or_default();
                        ActionResult::Reply(render_pm_scan(&pkgs, filter_pkg), 0)
                    } else if shell_cmd.starts_with("pm disable-user")
                        || shell_cmd.starts_with("pm enable")
                        || shell_cmd.starts_with("pm uninstall")
                        || shell_cmd.starts_with("cmd package install-existing")
                    {
                        guard.mutation_commands.push(shell_cmd.clone());
                        let mut_count = guard.mutation_commands.len();
                        let uid = parse_user_arg(&shell_cmd);
                        let pkg_name = shell_cmd
                            .split_whitespace()
                            .last()
                            .unwrap_or("")
                            .to_string();

                        match &guard.fault {
                            FaultInjection::DropBeforeMutating(target) if target == &pkg_name => {
                                ActionResult::DropSocket
                            }
                            FaultInjection::TimeoutOnMutating(target) if target == &pkg_name => {
                                ActionResult::SleepForever
                            }
                            _ => {
                                // Apply state change on simulated device
                                if let Some(user_map) = guard.users_pkgs.get_mut(&uid) {
                                    if shell_cmd.starts_with("pm disable-user") {
                                        if let Some(p) = user_map.get_mut(&pkg_name) {
                                            p.state = PackageInstallState::Disabled;
                                        }
                                    } else if shell_cmd.starts_with("pm enable")
                                        || shell_cmd.starts_with("cmd package install-existing")
                                    {
                                        if let Some(p) = user_map.get_mut(&pkg_name) {
                                            p.state = PackageInstallState::Enabled;
                                        }
                                    } else if shell_cmd.starts_with("pm uninstall")
                                        && let Some(p) = user_map.get(&pkg_name).cloned()
                                    {
                                        if p.origin == PackageOrigin::User {
                                            user_map.remove(&pkg_name);
                                        } else if let Some(m) = user_map.get_mut(&pkg_name) {
                                            m.state = PackageInstallState::UninstalledForUser;
                                        }
                                    }
                                }

                                let hook = guard.on_after_mutation.clone();
                                let drop_after = matches!(
                                    &guard.fault,
                                    FaultInjection::DropAfterMutating(t) if t == &pkg_name
                                );
                                drop(guard);
                                if let Some(cb) = hook {
                                    cb(mut_count);
                                }
                                if drop_after {
                                    ActionResult::DropSocket
                                } else {
                                    ActionResult::Reply("Success\n".into(), 0)
                                }
                            }
                        }
                    } else {
                        ActionResult::Reply(String::new(), 0)
                    }
                };

                match action {
                    ActionResult::Reply(out, code) => write_v2(&mut sock, &out, code).await,
                    ActionResult::DropSocket => {
                        drop(sock);
                    }
                    ActionResult::SleepForever => {
                        tokio::time::sleep(Duration::from_secs(10)).await;
                    }
                }
            });
        }
    });

    addr
}

fn target_for(fp: &DeviceFingerprint, session_gen: u64, user_id: u32) -> OperationTarget {
    OperationTarget {
        physical_serial: fp.physical_serial.clone(),
        transport_serial: fp.transport_serial.clone(),
        session_generation: session_gen,
        user_id,
    }
}

#[tokio::test]
async fn dry_run_performs_zero_mutations_and_multi_user_disable_enable_uninstall_restore_work() {
    let state = Arc::new(Mutex::new(MockDeviceState::default_state()));
    let fp = state.lock().unwrap().device_fingerprint();
    let addr = start_mock_adb(Arc::clone(&state)).await;
    let client = AdbClient::new(addr, None, AdbLimits::default());
    let mut store = AppDockStore::open_in_memory().unwrap();
    let locks = DeviceLockRegistry::default();

    // 1. Dry Run on User 10 (non-0 user!)
    let req = PlanRequest {
        target: target_for(&fp, 1, 10),
        mode: SafetyMode::Safe,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: Some(300),
        items: vec![PlanItemRequest {
            package_id: PackageId::parse("com.work.bloat").unwrap(),
            action: PackageAction::Disable,
            known_needed_by: Vec::new(),
        }],
    };
    let dry = DryRunPlanner::build_plan(&client, &fp, &req, CancellationToken::new())
        .await
        .unwrap();
    // INVARIANT: Dry Run MUST send ZERO mutation commands!
    assert_eq!(state.lock().unwrap().mutation_commands.len(), 0);
    assert_eq!(dry.report.executable_steps.len(), 1);
    assert!(dry.report.executable_steps[0].adb_commands[0].contains("--user 10 com.work.bloat"));

    // 2. Execute Disable on User 10
    let exec = BatchExecutor::execute(
        &client,
        &mut store,
        &locks,
        &dry.plan,
        UserAcknowledgments::default(),
        ExecutionOptions::default(),
        || 1,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(exec.status, JournalOperationStatus::Completed);
    assert_eq!(exec.records[0].outcome, StepExecutionOutcome::Committed);
    assert_eq!(
        exec.records[0].observed_after_state.as_deref(),
        Some("Disabled")
    );

    // 3. Duplicate execution of exact same plan MUST be rejected!
    let dup = BatchExecutor::execute(
        &client,
        &mut store,
        &locks,
        &dry.plan,
        UserAcknowledgments::default(),
        ExecutionOptions::default(),
        || 1,
        CancellationToken::new(),
    )
    .await;
    assert!(matches!(dup, Err(CoreError::DuplicateOperation { .. })));

    // 4. Expert Mode UninstallForUser + RestoreExisting on User 0
    let uninstall_req = PlanRequest {
        target: target_for(&fp, 1, 0),
        mode: SafetyMode::Expert,
        downgrade_system_uninstall_to_disable: false,
        max_plan_age_secs: Some(300),
        items: vec![PlanItemRequest {
            package_id: PackageId::parse("com.oem.bloat1").unwrap(),
            action: PackageAction::UninstallForUser { keep_data: false },
            known_needed_by: Vec::new(),
        }],
    };
    let u_dry = DryRunPlanner::build_plan(&client, &fp, &uninstall_req, CancellationToken::new())
        .await
        .unwrap();
    // Missing Expert/SystemUninstall ack must fail before touching device
    let no_ack = BatchExecutor::execute(
        &client,
        &mut store,
        &locks,
        &u_dry.plan,
        UserAcknowledgments::default(),
        ExecutionOptions::default(),
        || 1,
        CancellationToken::new(),
    )
    .await;
    assert!(matches!(
        no_ack,
        Err(CoreError::Safety(SafetyError::MissingAcknowledgment { .. }))
    ));

    let u_exec = BatchExecutor::execute(
        &client,
        &mut store,
        &locks,
        &u_dry.plan,
        UserAcknowledgments {
            expert_mode_acknowledged: true,
            system_uninstall_acknowledged: true,
            user_data_loss_acknowledged: false,
        },
        ExecutionOptions::default(),
        || 1,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(u_exec.status, JournalOperationStatus::Completed);
    assert_eq!(
        u_exec.records[0].observed_after_state.as_deref(),
        Some("UninstalledForUser")
    );

    // Restore via install-existing
    let restore_req = PlanRequest {
        target: target_for(&fp, 1, 0),
        mode: SafetyMode::Safe,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: Some(300),
        items: vec![PlanItemRequest {
            package_id: PackageId::parse("com.oem.bloat1").unwrap(),
            action: PackageAction::RestoreExisting,
            known_needed_by: Vec::new(),
        }],
    };
    let r_dry = DryRunPlanner::build_plan(&client, &fp, &restore_req, CancellationToken::new())
        .await
        .unwrap();
    let r_exec = BatchExecutor::execute(
        &client,
        &mut store,
        &locks,
        &r_dry.plan,
        UserAcknowledgments::default(),
        ExecutionOptions::default(),
        || 1,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(r_exec.status, JournalOperationStatus::Completed);
    assert_eq!(
        r_exec.records[0].observed_after_state.as_deref(),
        Some("Enabled")
    );
}

#[tokio::test]
async fn rejects_wrong_user_wrong_serial_session_reconnect_and_mid_batch_device_swap() {
    let state = Arc::new(Mutex::new(MockDeviceState::default_state()));
    let fp = state.lock().unwrap().device_fingerprint();
    let addr = start_mock_adb(Arc::clone(&state)).await;
    let client = AdbClient::new(addr, None, AdbLimits::default());
    let mut store = AppDockStore::open_in_memory().unwrap();
    let locks = DeviceLockRegistry::default();

    // 1. Inaccessible user 95 rejected at Dry Run
    let bad_user_req = PlanRequest {
        target: target_for(&fp, 1, 95),
        mode: SafetyMode::Safe,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: None,
        items: Vec::new(),
    };
    assert!(matches!(
        DryRunPlanner::build_plan(&client, &fp, &bad_user_req, CancellationToken::new()).await,
        Err(CoreError::UserUnavailable { user_id: 95, .. })
    ));

    // 2. Non-existent user 777 rejected at Dry Run
    let missing_user_req = PlanRequest {
        target: target_for(&fp, 1, 777),
        mode: SafetyMode::Safe,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: None,
        items: Vec::new(),
    };
    assert!(matches!(
        DryRunPlanner::build_plan(&client, &fp, &missing_user_req, CancellationToken::new()).await,
        Err(CoreError::UserUnavailable { user_id: 777, .. })
    ));

    // 3. Session generation changed (device reconnected) mid-batch -> halts immediately!
    let session_gen = Arc::new(AtomicU64::new(5));
    let gen_hook = Arc::clone(&session_gen);
    state.lock().unwrap().on_after_mutation = Some(Arc::new(move |n| {
        if n == 1 {
            gen_hook.store(6, Ordering::SeqCst);
        }
    }));

    let batch_req = PlanRequest {
        target: target_for(&fp, 5, 0),
        mode: SafetyMode::Safe,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: None,
        items: vec![
            PlanItemRequest {
                package_id: PackageId::parse("com.oem.bloat1").unwrap(),
                action: PackageAction::Disable,
                known_needed_by: Vec::new(),
            },
            PlanItemRequest {
                package_id: PackageId::parse("com.oem.bloat2").unwrap(),
                action: PackageAction::Disable,
                known_needed_by: Vec::new(),
            },
        ],
    };
    let dry = DryRunPlanner::build_plan(&client, &fp, &batch_req, CancellationToken::new())
        .await
        .unwrap();
    let gen_reader = Arc::clone(&session_gen);
    let rep = BatchExecutor::execute(
        &client,
        &mut store,
        &locks,
        &dry.plan,
        UserAcknowledgments::default(),
        ExecutionOptions::default(),
        move || gen_reader.load(Ordering::SeqCst),
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(rep.status, JournalOperationStatus::Interrupted);
    assert_eq!(rep.records[0].outcome, StepExecutionOutcome::Committed);
    assert_eq!(rep.records[1].outcome, StepExecutionOutcome::Interrupted);
    assert_eq!(state.lock().unwrap().mutation_commands.len(), 1);

    // 4. Mid-batch physical serial swap -> halts immediately!
    state.lock().unwrap().on_after_mutation = None;
    state.lock().unwrap().fault = FaultInjection::SwapPhysicalSerialAfter {
        trigger_after_mutations: 2,
        new_serial: "DIFFERENT_PHONE_999".into(),
    };
    let swap_req = PlanRequest {
        target: target_for(&fp, 6, 0),
        mode: SafetyMode::Safe,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: None,
        items: vec![
            PlanItemRequest {
                package_id: PackageId::parse("com.oem.bloat2").unwrap(),
                action: PackageAction::Disable,
                known_needed_by: Vec::new(),
            },
            PlanItemRequest {
                package_id: PackageId::parse("com.oem.bloat3").unwrap(),
                action: PackageAction::Disable,
                known_needed_by: Vec::new(),
            },
        ],
    };
    let swap_dry = DryRunPlanner::build_plan(&client, &fp, &swap_req, CancellationToken::new())
        .await
        .unwrap();
    let swap_rep = BatchExecutor::execute(
        &client,
        &mut store,
        &locks,
        &swap_dry.plan,
        UserAcknowledgments::default(),
        ExecutionOptions::default(),
        || 6,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(swap_rep.status, JournalOperationStatus::Interrupted);
    assert_eq!(swap_rep.records[0].outcome, StepExecutionOutcome::Committed);
    assert_eq!(
        swap_rep.records[1].outcome,
        StepExecutionOutcome::Interrupted
    );
}

#[tokio::test]
async fn toctou_pre_execution_safety_degradation_aborts_before_any_mutation() {
    let state = Arc::new(Mutex::new(MockDeviceState::default_state()));
    // User switches default IME to `com.oem.bloat1` between Dry Run and Execute!
    state.lock().unwrap().fault =
        FaultInjection::BecomeActiveImeOnSecondProbe("com.oem.bloat1".into());
    let fp = state.lock().unwrap().device_fingerprint();
    let addr = start_mock_adb(Arc::clone(&state)).await;
    let client = AdbClient::new(addr, None, AdbLimits::default());
    let mut store = AppDockStore::open_in_memory().unwrap();
    let locks = DeviceLockRegistry::default();

    let req = PlanRequest {
        target: target_for(&fp, 1, 0),
        mode: SafetyMode::Safe,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: None,
        items: vec![PlanItemRequest {
            package_id: PackageId::parse("com.oem.bloat1").unwrap(),
            action: PackageAction::Disable,
            known_needed_by: Vec::new(),
        }],
    };
    let dry = DryRunPlanner::build_plan(&client, &fp, &req, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(dry.plan.steps().len(), 1);

    let res = BatchExecutor::execute(
        &client,
        &mut store,
        &locks,
        &dry.plan,
        UserAcknowledgments::default(),
        ExecutionOptions::default(),
        || 1,
        CancellationToken::new(),
    )
    .await;
    assert!(matches!(
        res,
        Err(CoreError::PreExecutionSafetyDegraded { .. })
    ));
    assert_eq!(state.lock().unwrap().mutation_commands.len(), 0);
}

#[tokio::test]
async fn disconnect_and_timeout_mid_mutation_never_retry_and_reconcile_against_live_device() {
    // Case A: Drop socket AFTER device already applied mutation -> Uncertain, NO retry, live recovery = AppliedOnDevice!
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("appdock.db");

    let state = Arc::new(Mutex::new(MockDeviceState::default_state()));
    state.lock().unwrap().fault = FaultInjection::DropAfterMutating("com.oem.bloat1".into());
    let fp = state.lock().unwrap().device_fingerprint();
    let addr = start_mock_adb(Arc::clone(&state)).await;
    let client = AdbClient::new(addr, None, AdbLimits::default());
    let locks = DeviceLockRegistry::default();

    let op_id = {
        let mut store = AppDockStore::open(&db_path).unwrap();
        let req = PlanRequest {
            target: target_for(&fp, 1, 0),
            mode: SafetyMode::Safe,
            downgrade_system_uninstall_to_disable: true,
            max_plan_age_secs: None,
            items: vec![
                PlanItemRequest {
                    package_id: PackageId::parse("com.oem.bloat1").unwrap(),
                    action: PackageAction::Disable,
                    known_needed_by: Vec::new(),
                },
                PlanItemRequest {
                    package_id: PackageId::parse("com.oem.bloat2").unwrap(),
                    action: PackageAction::Disable,
                    known_needed_by: Vec::new(),
                },
            ],
        };
        let dry = DryRunPlanner::build_plan(&client, &fp, &req, CancellationToken::new())
            .await
            .unwrap();
        let rep = BatchExecutor::execute(
            &client,
            &mut store,
            &locks,
            &dry.plan,
            UserAcknowledgments::default(),
            ExecutionOptions::default(),
            || 1,
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(rep.status, JournalOperationStatus::Interrupted);
        assert_eq!(rep.records[0].outcome, StepExecutionOutcome::Uncertain);
        assert_eq!(rep.records[1].outcome, StepExecutionOutcome::Interrupted);
        // INVARIANT: Exactly ONE mutation command sent — ZERO automatic retries!
        assert_eq!(state.lock().unwrap().mutation_commands.len(), 1);
        rep.op_id
    };

    // Simulate AppDock restart + reconnect (fault cleared): reopen on-disk SQLite WAL!
    state.lock().unwrap().fault = FaultInjection::None;
    let mut reopened = AppDockStore::open(&db_path).unwrap();
    let rec = RecoveryEngine::reconcile_device_journal(
        &client,
        &mut reopened,
        &fp,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(rec.reconciled_items.len(), 2);
    assert_eq!(
        rec.reconciled_items[0].outcome,
        ReconciledItemOutcome::AppliedOnDevice
    );
    assert_eq!(
        rec.reconciled_items[1].outcome,
        ReconciledItemOutcome::NotAppliedOnDevice
    );

    // Undo proposal MUST include ONLY bloat1 (applied on device), NOT bloat2!
    let undo = RecoveryEngine::build_undo_proposal(&reopened, &op_id).unwrap();
    assert_eq!(undo.reversible_requests.len(), 1);
    assert_eq!(
        undo.reversible_requests[0].package_id.as_str(),
        "com.oem.bloat1"
    );
    assert_eq!(undo.reversible_requests[0].action, PackageAction::Enable);

    // Case B: Timeout during mutation -> Uncertain, NO retry, live recovery = NotAppliedOnDevice!
    state.lock().unwrap().mutation_commands.clear();
    state.lock().unwrap().fault = FaultInjection::TimeoutOnMutating("com.oem.bloat2".into());
    let t_req = PlanRequest {
        target: target_for(&fp, 2, 0),
        mode: SafetyMode::Safe,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: None,
        items: vec![PlanItemRequest {
            package_id: PackageId::parse("com.oem.bloat2").unwrap(),
            action: PackageAction::Disable,
            known_needed_by: Vec::new(),
        }],
    };
    let t_dry = DryRunPlanner::build_plan(&client, &fp, &t_req, CancellationToken::new())
        .await
        .unwrap();
    let t_rep = BatchExecutor::execute(
        &client,
        &mut reopened,
        &locks,
        &t_dry.plan,
        UserAcknowledgments::default(),
        ExecutionOptions {
            per_command_timeout: Duration::from_millis(120),
            ..ExecutionOptions::default()
        },
        || 2,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(t_rep.status, JournalOperationStatus::Interrupted);
    assert_eq!(t_rep.records[0].outcome, StepExecutionOutcome::Uncertain);
    assert_eq!(state.lock().unwrap().mutation_commands.len(), 1);

    state.lock().unwrap().fault = FaultInjection::None;
    let rec2 = RecoveryEngine::reconcile_device_journal(
        &client,
        &mut reopened,
        &fp,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(rec2.reconciled_items.len(), 1);
    assert_eq!(
        rec2.reconciled_items[0].outcome,
        ReconciledItemOutcome::NotAppliedOnDevice
    );
}

#[tokio::test]
async fn hard_crash_simulation_before_and_after_mutation_recovers_accurately_after_restart() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("crash_recovery.db");

    let state = Arc::new(Mutex::new(MockDeviceState::default_state()));
    // Simulate: bloat1 WAS disabled on device before crash; bloat2 was NOT yet disabled before crash.
    state
        .lock()
        .unwrap()
        .users_pkgs
        .get_mut(&0)
        .unwrap()
        .get_mut("com.oem.bloat1")
        .unwrap()
        .state = PackageInstallState::Disabled;
    let fp = state.lock().unwrap().device_fingerprint();
    let addr = start_mock_adb(Arc::clone(&state)).await;
    let client = AdbClient::new(addr, None, AdbLimits::default());

    // Process 1 writes Executing to SQLite WAL and "crashes" (drops store without finishing)!
    {
        let mut store = AppDockStore::open(&db_path).unwrap();
        store
            .create_operation(&JournalOperationRecord {
                op_id: "crashed-op-1".into(),
                physical_serial: fp.physical_serial.clone(),
                transport_serial: fp.transport_serial.clone(),
                user_id: 0,
                device_model: fp.display_name.clone(),
                snapshot_id: None,
                status: JournalOperationStatus::Running,
                created_at: Timestamp::now().to_string(),
                finished_at: None,
            })
            .unwrap();
        let i1 = store
            .append_operation_item(&NewJournalItem {
                op_id: "crashed-op-1",
                seq_no: 1,
                package_id: "com.oem.bloat1",
                action: "Disable",
                before_state: "Enabled",
                wanted_state: "Disabled",
                adb_commands: &["pm disable-user --user 0 com.oem.bloat1".into()],
            })
            .unwrap();
        let i2 = store
            .append_operation_item(&NewJournalItem {
                op_id: "crashed-op-1",
                seq_no: 2,
                package_id: "com.oem.bloat2",
                action: "Disable",
                before_state: "Enabled",
                wanted_state: "Disabled",
                adb_commands: &["pm disable-user --user 0 com.oem.bloat2".into()],
            })
            .unwrap();
        // Both left as Executing in WAL (simulating abrupt process kill!)
        store.mark_item_executing(i1).unwrap();
        store.mark_item_executing(i2).unwrap();
    }

    // Process 2 restarts AppDock, reopens DB, and reconciles against live device!
    let mut restarted = AppDockStore::open(&db_path).unwrap();
    let pending_before = restarted
        .find_items_requiring_reconciliation(&fp.physical_serial)
        .unwrap();
    assert_eq!(pending_before.len(), 2);
    assert_eq!(pending_before[0].status, JournalItemStatus::Executing);

    let report = RecoveryEngine::reconcile_device_journal(
        &client,
        &mut restarted,
        &fp,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(report.reconciled_items.len(), 2);
    assert_eq!(
        report.reconciled_items[0].outcome,
        ReconciledItemOutcome::AppliedOnDevice
    );
    assert_eq!(
        report.reconciled_items[1].outcome,
        ReconciledItemOutcome::NotAppliedOnDevice
    );
    assert_eq!(
        restarted
            .find_items_requiring_reconciliation(&fp.physical_serial)
            .unwrap()
            .len(),
        0
    );
}

#[tokio::test]
async fn batch_cancellation_stops_remaining_steps_and_snapshot_diff_separates_user_apps() {
    let state = Arc::new(Mutex::new(MockDeviceState::default_state()));
    let fp = state.lock().unwrap().device_fingerprint();
    let addr = start_mock_adb(Arc::clone(&state)).await;
    let client = AdbClient::new(addr, None, AdbLimits::default());
    let mut store = AppDockStore::open_in_memory().unwrap();
    let locks = DeviceLockRegistry::default();

    // 1. Capture pre-operation Package State Snapshot
    let snap = SnapshotEngine::capture_snapshot(
        &client,
        &mut store,
        &fp,
        0,
        "Pre-batch snapshot",
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(snap.packages.len(), 7);

    // 2. Cancel batch right after step 1 commits
    let cancel = CancellationToken::new();
    let cancel_hook = cancel.clone();
    state.lock().unwrap().on_after_mutation = Some(Arc::new(move |n| {
        if n == 1 {
            cancel_hook.cancel();
        }
    }));

    let req = PlanRequest {
        target: target_for(&fp, 1, 0),
        mode: SafetyMode::Safe,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: None,
        items: vec![
            PlanItemRequest {
                package_id: PackageId::parse("com.oem.bloat1").unwrap(),
                action: PackageAction::Disable,
                known_needed_by: Vec::new(),
            },
            PlanItemRequest {
                package_id: PackageId::parse("com.oem.bloat2").unwrap(),
                action: PackageAction::Disable,
                known_needed_by: Vec::new(),
            },
            PlanItemRequest {
                package_id: PackageId::parse("com.oem.bloat3").unwrap(),
                action: PackageAction::Disable,
                known_needed_by: Vec::new(),
            },
        ],
    };
    let dry = DryRunPlanner::build_plan(&client, &fp, &req, CancellationToken::new())
        .await
        .unwrap();
    let rep = BatchExecutor::execute(
        &client,
        &mut store,
        &locks,
        &dry.plan,
        UserAcknowledgments::default(),
        ExecutionOptions {
            snapshot_id: Some(snap.snapshot_id.clone()),
            ..ExecutionOptions::default()
        },
        || 1,
        cancel,
    )
    .await
    .unwrap();
    assert_eq!(rep.status, JournalOperationStatus::Cancelled);
    assert_eq!(rep.records[0].outcome, StepExecutionOutcome::Committed);
    assert_eq!(rep.records[1].outcome, StepExecutionOutcome::Skipped);
    assert_eq!(rep.records[2].outcome, StepExecutionOutcome::Skipped);
    assert_eq!(state.lock().unwrap().mutation_commands.len(), 1);

    // 3. Also uninstall a User app (with explicit user_data_loss_acknowledged = true)
    state.lock().unwrap().on_after_mutation = None;
    let u_req = PlanRequest {
        target: target_for(&fp, 1, 0),
        mode: SafetyMode::Safe,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: None,
        items: vec![PlanItemRequest {
            package_id: PackageId::parse("com.example.userapp").unwrap(),
            action: PackageAction::UninstallForUser { keep_data: false },
            known_needed_by: Vec::new(),
        }],
    };
    let u_dry = DryRunPlanner::build_plan(&client, &fp, &u_req, CancellationToken::new())
        .await
        .unwrap();
    let u_rep = BatchExecutor::execute(
        &client,
        &mut store,
        &locks,
        &u_dry.plan,
        UserAcknowledgments {
            user_data_loss_acknowledged: true,
            ..UserAcknowledgments::default()
        },
        ExecutionOptions::default(),
        || 1,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(u_rep.status, JournalOperationStatus::Completed);
    assert_eq!(
        u_rep.records[0].observed_after_state.as_deref(),
        Some("Absent")
    );

    // 4. Diff snapshot against live device: MUST distinguish reversible system app vs unrestorable user app!
    let live_scan = appdock_android::scan_packages_for_user(
        &client,
        &fp.transport_serial,
        0,
        fp.sdk_int,
        false,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    let diff = SnapshotEngine::diff_snapshot(&snap, &live_scan.packages);
    assert!(!diff.includes_app_data);
    assert_eq!(diff.state_changes.len(), 1);
    assert_eq!(diff.state_changes[0].package_id, "com.oem.bloat1");
    assert_eq!(diff.unrestorable_user_apps.len(), 1);
    assert_eq!(
        diff.unrestorable_user_apps[0].package_id,
        "com.example.userapp"
    );

    // Build restore requests -> ONLY restores com.oem.bloat1, never tries install-existing on User app!
    let restore_reqs = SnapshotEngine::build_restore_requests(&diff);
    assert_eq!(restore_reqs.len(), 1);
    assert_eq!(restore_reqs[0].package_id.as_str(), "com.oem.bloat1");
    assert_eq!(restore_reqs[0].action, PackageAction::Enable);
}

#[tokio::test]
async fn stale_plan_and_toctou_package_state_drift_are_handled_safely() {
    let state = Arc::new(Mutex::new(MockDeviceState::default_state()));
    let fp = state.lock().unwrap().device_fingerprint();
    let addr = start_mock_adb(Arc::clone(&state)).await;
    let client = AdbClient::new(addr, None, AdbLimits::default());
    let mut store = AppDockStore::open_in_memory().unwrap();
    let locks = DeviceLockRegistry::default();

    // 1. Stale plan (max_age = 1s, sleep 1.1s) -> rejected before touching device!
    let stale_req = PlanRequest {
        target: target_for(&fp, 1, 0),
        mode: SafetyMode::Safe,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: Some(1),
        items: vec![PlanItemRequest {
            package_id: PackageId::parse("com.oem.bloat1").unwrap(),
            action: PackageAction::Disable,
            known_needed_by: Vec::new(),
        }],
    };
    let stale_dry = DryRunPlanner::build_plan(&client, &fp, &stale_req, CancellationToken::new())
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let stale_res = BatchExecutor::execute(
        &client,
        &mut store,
        &locks,
        &stale_dry.plan,
        UserAcknowledgments::default(),
        ExecutionOptions::default(),
        || 1,
        CancellationToken::new(),
    )
    .await;
    assert!(matches!(
        stale_res,
        Err(CoreError::Safety(SafetyError::StalePlan { .. }))
    ));
    assert_eq!(state.lock().unwrap().mutation_commands.len(), 0);

    // 2. TOCTOU state drift: package already disabled externally after Dry Run -> Skipped, 0 mutations!
    let drift_req = PlanRequest {
        target: target_for(&fp, 1, 0),
        mode: SafetyMode::Safe,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: Some(300),
        items: vec![PlanItemRequest {
            package_id: PackageId::parse("com.oem.bloat2").unwrap(),
            action: PackageAction::Disable,
            known_needed_by: Vec::new(),
        }],
    };
    let drift_dry = DryRunPlanner::build_plan(&client, &fp, &drift_req, CancellationToken::new())
        .await
        .unwrap();
    // External change disables bloat2 before BatchExecutor runs:
    state
        .lock()
        .unwrap()
        .users_pkgs
        .get_mut(&0)
        .unwrap()
        .get_mut("com.oem.bloat2")
        .unwrap()
        .state = PackageInstallState::Disabled;

    let drift_rep = BatchExecutor::execute(
        &client,
        &mut store,
        &locks,
        &drift_dry.plan,
        UserAcknowledgments::default(),
        ExecutionOptions::default(),
        || 1,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(drift_rep.status, JournalOperationStatus::PartialFailure);
    assert_eq!(drift_rep.records[0].outcome, StepExecutionOutcome::Skipped);
    assert_eq!(state.lock().unwrap().mutation_commands.len(), 0);
}

#[tokio::test]
async fn command_injection_malformed_metadata_and_drop_before_mutating_are_safe() {
    // 1. Command injection payloads are impossible to turn into PackageId / PlanItemRequest.
    for payload in [
        "com.oem.bloat; reboot",
        "com.oem.bloat && pm uninstall android",
        "com.oem.bloat$(whoami)",
        "com.oem.bloat | sh",
        "../system/bin/sh",
    ] {
        assert!(PackageId::parse(payload).is_err());
    }

    // 2. Malformed/corrupt dynamic probe & package scan outputs fail-closed without panicking.
    let garbage = "\u{FFFD}\0\r\r\n===ALL_U===\npackage:broken_no_equals\npackage:/bad=bad pkg!\n";
    let (pkgs, warnings) = appdock_android::scanner::parse_package_scan_output(garbage);
    assert_eq!(pkgs.len(), 0);
    assert_eq!(warnings.len(), 1);
    let broken_dyn = appdock_safety::parse_dynamic_protection_probe(0, garbage);
    assert!(!broken_dyn.health.all_mandatory_verified());

    // 3. Socket drop BEFORE mutation executes on device -> Uncertain, NO retry, live recovery = NotAppliedOnDevice.
    let state = Arc::new(Mutex::new(MockDeviceState::default_state()));
    state.lock().unwrap().fault = FaultInjection::DropBeforeMutating("com.oem.bloat3".into());
    let fp = state.lock().unwrap().device_fingerprint();
    let addr = start_mock_adb(Arc::clone(&state)).await;
    let client = AdbClient::new(addr, None, AdbLimits::default());
    let mut store = AppDockStore::open_in_memory().unwrap();
    let locks = DeviceLockRegistry::default();

    let req = PlanRequest {
        target: target_for(&fp, 1, 0),
        mode: SafetyMode::Safe,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: None,
        items: vec![PlanItemRequest {
            package_id: PackageId::parse("com.oem.bloat3").unwrap(),
            action: PackageAction::Disable,
            known_needed_by: Vec::new(),
        }],
    };
    let dry = DryRunPlanner::build_plan(&client, &fp, &req, CancellationToken::new())
        .await
        .unwrap();
    let rep = BatchExecutor::execute(
        &client,
        &mut store,
        &locks,
        &dry.plan,
        UserAcknowledgments::default(),
        ExecutionOptions::default(),
        || 1,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(rep.status, JournalOperationStatus::Interrupted);
    assert_eq!(rep.records[0].outcome, StepExecutionOutcome::Uncertain);
    assert_eq!(state.lock().unwrap().mutation_commands.len(), 1);

    // Reconcile once connection returns: must detect NotAppliedOnDevice!
    state.lock().unwrap().fault = FaultInjection::None;
    let rec = RecoveryEngine::reconcile_device_journal(
        &client,
        &mut store,
        &fp,
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert_eq!(rec.reconciled_items.len(), 1);
    assert_eq!(
        rec.reconciled_items[0].outcome,
        ReconciledItemOutcome::NotAppliedOnDevice
    );
}
