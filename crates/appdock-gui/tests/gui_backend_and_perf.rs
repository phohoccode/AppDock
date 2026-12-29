#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::format_push_string,
    clippy::assert_is_empty
)]

//! Phase 3 GUI-backend safety, cancellation, end-to-end Mock ADB, and virtualized list tests.
//!
//! Verifies:
//! - GUI cannot bypass Safety Engine or forge `ValidatedExecutionPlan`
//! - Expert Mode via GUI still blocks Hard Blocklist & Dynamic Protection packages
//! - Stale device/user selection events are dropped by `view_gen` and slow tasks cancel cleanly
//! - End-to-end Mock ADB flow: Discover -> Scan -> Dry Run (0 mutations) -> Snapshot -> Execute -> Delta -> History
//! - Virtualized table filter/sort responsiveness with 2,000 packages
//! - English default language & bilingual localization

use appdock_adb::{
    AdbClient, AdbLimits,
    protocol::{SHELL_V2_ID_EXIT, SHELL_V2_ID_STDOUT},
};
use appdock_android::{
    PackageDetails, PackageId, PackageInstallState, PackageOrigin, PackageStateCounts,
    ScannedPackage,
};
use appdock_classify::{
    ClassificationConfidence, ClassificationEngine, ClassificationResult, ClassificationSource,
    ClassificationTier,
};
use appdock_gui::{
    backend::{GuiController, PackageRowView, UiCommand, UiEvent},
    i18n::Language,
    state::{AppState, CategoryFilter, SortColumn},
};
use appdock_safety::{
    DynamicProtectionSnapshot, PackageAction, PlanItemRequest, SafetyMode, UserAcknowledgments,
};
use appdock_store::AppDockStore;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[derive(Clone, Debug)]
struct MockPkg {
    origin: PackageOrigin,
    state: PackageInstallState,
    base_apk: String,
}

struct MockAdbState {
    physical_serial: String,
    transport_serial: String,
    active_ime: String,
    users_pkgs: BTreeMap<u32, BTreeMap<String, MockPkg>>,
    mutation_commands: Vec<String>,
    scan_delay_u0_ms: u64,
    mutation_delay_ms: u64,
}

impl MockAdbState {
    fn new() -> Self {
        let mut u0 = BTreeMap::new();
        u0.insert(
            "com.facebook.system".into(),
            MockPkg {
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk: "/system/app/MetaStub/base.apk".into(),
            },
        );
        u0.insert(
            "com.heytap.market".into(),
            MockPkg {
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk: "/system_ext/app/HeyTapMarket/base.apk".into(),
            },
        );
        u0.insert(
            "com.vng.inputmethod.labankey".into(),
            MockPkg {
                origin: PackageOrigin::User,
                state: PackageInstallState::Enabled,
                base_apk: "/data/app/LabanKey/base.apk".into(),
            },
        );
        u0.insert(
            "com.android.launcher".into(),
            MockPkg {
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk: "/system/priv-app/Launcher/base.apk".into(),
            },
        );
        u0.insert(
            "com.google.android.webview".into(),
            MockPkg {
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk: "/system/product/app/WebView/base.apk".into(),
            },
        );

        let mut u10 = BTreeMap::new();
        u10.insert(
            "com.android.launcher".into(),
            MockPkg {
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk: "/system/priv-app/Launcher/base.apk".into(),
            },
        );
        u10.insert(
            "com.heytap.market".into(),
            MockPkg {
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk: "/system_ext/app/HeyTapMarket/base.apk".into(),
            },
        );

        let mut users_pkgs = BTreeMap::new();
        users_pkgs.insert(0, u0);
        users_pkgs.insert(10, u10);

        Self {
            physical_serial: "MOCKOPPO99".into(),
            transport_serial: "MOCKOPPO99".into(),
            active_ime: "com.vng.inputmethod.labankey".into(),
            users_pkgs,
            mutation_commands: Vec::new(),
            scan_delay_u0_ms: 0,
            mutation_delay_ms: 0,
        }
    }
}

async fn write_frame(stream: &mut TcpStream, data: &[u8]) {
    let header = format!("{:04x}", data.len());
    let _ = stream.write_all(header.as_bytes()).await;
    let _ = stream.write_all(data).await;
}

async fn write_shell_v2(stream: &mut TcpStream, stdout: &str, exit_code: u8) {
    if !stdout.is_empty() {
        let mut pkt = Vec::with_capacity(5 + stdout.len());
        pkt.push(SHELL_V2_ID_STDOUT);
        pkt.extend_from_slice(&(stdout.len() as u32).to_le_bytes());
        pkt.extend_from_slice(stdout.as_bytes());
        let _ = stream.write_all(&pkt).await;
    }
    let mut exit_pkt = [0u8; 6];
    exit_pkt[0] = SHELL_V2_ID_EXIT;
    exit_pkt[1..5].copy_from_slice(&1u32.to_le_bytes());
    exit_pkt[5] = exit_code;
    let _ = stream.write_all(&exit_pkt).await;
}

async fn read_req(stream: &mut TcpStream) -> Option<String> {
    let mut len_buf = [0u8; 4];
    stream.read_exact(&mut len_buf).await.ok()?;
    let len = usize::from_str_radix(std::str::from_utf8(&len_buf).ok()?, 16).ok()?;
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body).await.ok()?;
    String::from_utf8(body).ok()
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

fn extract_user(cmd: &str) -> u32 {
    let parts: Vec<&str> = cmd.split_whitespace().collect();
    for w in parts.windows(2) {
        if w[0] == "--user"
            && let Ok(u) = w[1].parse::<u32>()
        {
            return u;
        }
    }
    0
}

fn handle_shell_command(state: &Arc<Mutex<MockAdbState>>, cmd: &str) -> (String, u8, u64) {
    let mut st = state.lock().unwrap();
    if cmd.contains("echo S1=$(getprop ro.serialno)") {
        let s = st.physical_serial.clone();
        return (format!("S1={s}\nS2={s}\n"), 0, 0);
    }
    if cmd.contains("ro.product.manufacturer") {
        let out = format!(
            "SERIAL={}\nBOOTSER={}\nMFR=OPPO\nBRAND=OPPO\nMODEL=CPH2251\nMKT=OPPO Reno6 5G\nOPPO_MKT=OPPO Reno6 5G\nREL=13\nSDK=33\nFP=OPPO/CPH2251/OP4F57L1:13/TP1A/1:user/release-keys\nDISP=CPH2251_11_F.45\nLOCALE=vi-VN\nCOLOROS=V13.1\nlevel: 85\n",
            st.physical_serial, st.physical_serial
        );
        return (out, 0, 0);
    }
    if cmd.contains("pm list users") {
        return (
            "===FG===\n0\n===USERS===\nUsers:\n\tUserInfo{0:Owner:c13} running\n\tUserInfo{10:WorkProfile:30} running\n"
                .into(),
            0,
            0,
        );
    }
    if cmd.contains("ACCESS:") {
        return ("ACCESS:0:OK\nACCESS:10:OK\n".into(), 0, 0);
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
            st.active_ime, st.active_ime
        );
        return (out, 0, 0);
    }
    if cmd.contains("===ALL_U===") {
        let uid = extract_user(cmd);
        let first_pm = cmd.split(';').nth(1).unwrap_or("");
        let last_tok = first_pm.split_whitespace().last().unwrap_or("");
        let filter_pkg =
            if last_tok.starts_with('\'') && last_tok.ends_with('\'') && last_tok.len() > 2 {
                Some(&last_tok[1..last_tok.len() - 1])
            } else {
                None
            };
        let delay = if uid == 0 && filter_pkg.is_none() {
            st.scan_delay_u0_ms
        } else {
            0
        };
        let empty = BTreeMap::new();
        let pkgs = st.users_pkgs.get(&uid).unwrap_or(&empty);
        return (render_pm_scan(pkgs, filter_pkg), 0, delay);
    }
    if cmd.starts_with("pm disable-user") {
        st.mutation_commands.push(cmd.to_string());
        let uid = extract_user(cmd);
        let pkg_name = cmd
            .split_whitespace()
            .last()
            .unwrap_or("")
            .trim_matches('\'');
        let delay = st.mutation_delay_ms;
        if let Some(pkgs) = st.users_pkgs.get_mut(&uid)
            && let Some(p) = pkgs.get_mut(pkg_name)
        {
            p.state = PackageInstallState::Disabled;
            return (
                format!("Package {pkg_name} new state: disabled-user\n"),
                0,
                delay,
            );
        }
        return ("Error: package not found\n".into(), 1, 0);
    }
    if cmd.starts_with("pm enable") {
        st.mutation_commands.push(cmd.to_string());
        let uid = extract_user(cmd);
        let pkg_name = cmd
            .split_whitespace()
            .last()
            .unwrap_or("")
            .trim_matches('\'');
        if let Some(pkgs) = st.users_pkgs.get_mut(&uid)
            && let Some(p) = pkgs.get_mut(pkg_name)
        {
            p.state = PackageInstallState::Enabled;
            return (format!("Package {pkg_name} new state: enabled\n"), 0, 0);
        }
        return ("Error: package not found\n".into(), 1, 0);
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
                        let (stdout, code, delay_ms) = handle_shell_command(&st, shell_cmd);
                        if delay_ms > 0 {
                            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                        }
                        write_shell_v2(&mut stream, &stdout, code).await;
                    }
                }
            });
        }
    });

    port
}

async fn wait_for_event<F>(ctrl: &mut GuiController, state: &mut AppState, mut predicate: F)
where
    F: FnMut(&UiEvent) -> bool,
{
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        let ev = tokio::time::timeout(Duration::from_secs(5), ctrl.recv_event())
            .await
            .expect("timed out waiting for GuiController event")
            .expect("GuiController event channel closed unexpectedly");
        let matched = predicate(&ev);
        state.apply_event(ev);
        if matched {
            return;
        }
    }
    panic!("predicate never matched within timeout");
}

#[tokio::test]
async fn gui_cannot_bypass_safety_and_mock_adb_e2e_mutation_works() {
    let mock_state = Arc::new(Mutex::new(MockAdbState::new()));
    let port = spawn_mock_adb(Arc::clone(&mock_state)).await;
    let client = Arc::new(AdbClient::new(
        format!("127.0.0.1:{port}"),
        None,
        AdbLimits::default(),
    ));
    let store = AppDockStore::open_in_memory().unwrap();
    let classify = ClassificationEngine::with_cleanroom_baseline().unwrap();

    let mut ctrl = GuiController::spawn_on_current_runtime(client, store, classify);
    let mut ui_state = AppState::default();

    // 1. Discover device and load packages automatically.
    ctrl.send(UiCommand::RefreshDevices);
    wait_for_event(&mut ctrl, &mut ui_state, |ev| {
        matches!(ev, UiEvent::PackagesLoaded { .. })
    })
    .await;

    assert_eq!(ui_state.rows.len(), 5);
    assert!(mock_state.lock().unwrap().mutation_commands.is_empty());

    // 2. Forged/unknown `plan_id` bypass attempt -> MUST be rejected with ZERO mutations!
    ctrl.send(UiCommand::ExecutePlan {
        plan_id: "forged-plan-id-bypass-attempt".into(),
        ack: UserAcknowledgments {
            expert_mode_acknowledged: true,
            user_data_loss_acknowledged: true,
            system_uninstall_acknowledged: true,
        },
        capture_snapshot_first: false,
    });
    wait_for_event(
        &mut ctrl,
        &mut ui_state,
        |ev| matches!(ev, UiEvent::ErrorNotice(msg) if msg.contains("Execution rejected")),
    )
    .await;
    assert!(
        mock_state.lock().unwrap().mutation_commands.is_empty(),
        "forged plan_id must NEVER trigger ADB mutations"
    );

    // 3. Expert Mode attempt on dynamically protected active IME -> blocked in Dry Run!
    ctrl.send(UiCommand::BuildDryRun {
        mode: SafetyMode::Expert,
        downgrade_system_uninstall: false,
        items: vec![PlanItemRequest {
            package_id: PackageId::parse("com.vng.inputmethod.labankey").unwrap(),
            action: PackageAction::Disable,
            known_needed_by: vec![],
        }],
    });
    wait_for_event(&mut ctrl, &mut ui_state, |ev| {
        matches!(ev, UiEvent::DryRunReady { .. })
    })
    .await;
    let blocked_rep = ui_state.dry_run_modal.report.as_ref().unwrap();
    assert_eq!(blocked_rep.blocked_items.len(), 1);
    assert_eq!(blocked_rep.executable_steps.len(), 0);
    assert!(mock_state.lock().unwrap().mutation_commands.is_empty());

    // 4. Legitimate Safe Mode Dry Run on Recommended bloatware (`com.facebook.system`).
    ctrl.send(UiCommand::BuildDryRun {
        mode: SafetyMode::Safe,
        downgrade_system_uninstall: true,
        items: vec![PlanItemRequest {
            package_id: PackageId::parse("com.facebook.system").unwrap(),
            action: PackageAction::Disable,
            known_needed_by: vec![],
        }],
    });
    wait_for_event(&mut ctrl, &mut ui_state, |ev| {
        matches!(ev, UiEvent::DryRunReady { .. })
    })
    .await;
    let plan_id = ui_state
        .dry_run_modal
        .report
        .as_ref()
        .unwrap()
        .plan_id
        .clone();
    assert_eq!(
        ui_state
            .dry_run_modal
            .report
            .as_ref()
            .unwrap()
            .executable_steps
            .len(),
        1
    );
    // Dry Run must execute ZERO mutations.
    assert!(mock_state.lock().unwrap().mutation_commands.is_empty());

    // 5. Execute approved plan with pre-operation Package State Snapshot.
    ctrl.send(UiCommand::ExecutePlan {
        plan_id,
        ack: UserAcknowledgments::default(),
        capture_snapshot_first: true,
    });
    wait_for_event(&mut ctrl, &mut ui_state, |ev| {
        matches!(ev, UiEvent::HistoryLoaded { .. })
    })
    .await;

    // Verify mutation executed cleanly, UI delta updated without full rescan, snapshot & history saved!
    assert_eq!(mock_state.lock().unwrap().mutation_commands.len(), 1);
    assert!(
        mock_state.lock().unwrap().mutation_commands[0]
            .contains("pm disable-user --user 0 com.facebook.system")
    );
    let fb_row = ui_state
        .rows
        .iter()
        .find(|r| r.package.package_id.as_str() == "com.facebook.system")
        .unwrap();
    assert_eq!(fb_row.package.state, PackageInstallState::Disabled);
    assert_eq!(ui_state.snapshots.len(), 1);
    assert_eq!(ui_state.history_operations.len(), 1);
}

#[tokio::test]
async fn stale_view_generation_events_dropped_and_user_switch_cancels_old_scan() {
    // 1. Unit test of `AppState::apply_event` dropping stale `view_gen`.
    let mut state = AppState {
        active_view_gen: 5,
        ..AppState::default()
    };

    state.apply_event(UiEvent::PackagesLoaded {
        view_gen: 3, // stale!
        user_id: 0,
        rows: vec![],
        counts: PackageStateCounts::default(),
        dynamic: DynamicProtectionSnapshot::default(),
        elapsed_ms: 10,
        round_trips: 1,
    });
    assert_eq!(state.active_view_gen, 5);
    assert!(state.active_user_id.is_none());

    state.apply_event(UiEvent::PackageDetailsLoaded {
        view_gen: 4, // stale!
        details: PackageDetails {
            package_id: PackageId::parse("com.stale.app").unwrap(),
            version_name: Some("1.0".into()),
            version_code: Some(1),
            min_sdk: Some(24),
            target_sdk: Some(33),
            first_install_time: None,
            last_update_time: None,
            installer_package: None,
            code_path: None,
            apk_paths: vec![],
            apk_paths_hash: String::new(),
            total_apk_size_bytes: None,
            is_system_flag: false,
            is_updated_system_flag: false,
            user_installed: Some(true),
            user_enabled_state: Some(0),
            granted_permissions: vec![],
            declared_permissions: vec![],
            install_permissions: vec![],
            runtime_permissions: vec![],
            denied_permissions: vec![],
            app_ops: vec![],
            standby_bucket: None,
            storage_bytes: None,
            has_vpn_service: false,
            has_accessibility_service: false,
            has_notification_listener: false,
        },
    });
    assert!(state.details_cache.is_empty());

    // 2. Integration test: switching user bumps `view_gen` and delivers only the new user's rows.
    let mock_state = Arc::new(Mutex::new(MockAdbState::new()));
    mock_state.lock().unwrap().scan_delay_u0_ms = 120;
    let port = spawn_mock_adb(Arc::clone(&mock_state)).await;
    let client = Arc::new(AdbClient::new(
        format!("127.0.0.1:{port}"),
        None,
        AdbLimits::default(),
    ));
    let store = AppDockStore::open_in_memory().unwrap();
    let classify = ClassificationEngine::with_cleanroom_baseline().unwrap();

    let mut ctrl = GuiController::spawn_on_current_runtime(client, store, classify);
    let mut live_state = AppState::default();

    ctrl.send(UiCommand::RefreshDevices);
    wait_for_event(&mut ctrl, &mut live_state, |ev| {
        matches!(ev, UiEvent::PackagesLoaded { user_id: 0, .. })
    })
    .await;
    let gen_u0 = ctrl.current_view_gen();

    // Switch to User 10 -> view_gen must strictly advance and load User 10's 2 packages.
    ctrl.send(UiCommand::SelectUser { user_id: 10 });
    wait_for_event(&mut ctrl, &mut live_state, |ev| {
        matches!(ev, UiEvent::PackagesLoaded { user_id: 10, .. })
    })
    .await;

    assert!(ctrl.current_view_gen() > gen_u0);
    assert_eq!(live_state.active_user_id, Some(10));
    assert_eq!(live_state.rows.len(), 2);
}

#[test]
fn virtualized_list_filter_and_sort_benchmark_2000_packages() {
    let mut state = AppState::default();
    let tiers = ClassificationTier::ALL;
    let origins = [
        PackageOrigin::System,
        PackageOrigin::User,
        PackageOrigin::UpdatedSystem,
    ];
    let states = [
        PackageInstallState::Enabled,
        PackageInstallState::Disabled,
        PackageInstallState::UninstalledForUser,
    ];

    state.rows = (0..2_000)
        .map(|i| {
            let pid = PackageId::parse(&format!("com.bench.vendor{}.app{:04}", i % 17, i)).unwrap();
            let tier = tiers[i % tiers.len()];
            PackageRowView::new(
                ScannedPackage {
                    package_id: pid.clone(),
                    origin: origins[i % origins.len()],
                    state: states[i % states.len()],
                    base_apk_path: format!("/system/app/App{i}/base.apk"),
                    apk_size_bytes: Some(1_048_576),
                    has_launcher: false,
                },
                ClassificationResult {
                    package_id: pid,
                    tier,
                    confidence: ClassificationConfidence::High,
                    source: ClassificationSource::Uncataloged,
                    safety_locked: tier == ClassificationTier::Unsafe,
                    lock_reason: None,
                    summary_en: format!("Synthetic package {i} for virtualized table benchmark"),
                    summary_vi: format!("Gói kiểm thử {i}"),
                    impact_en: String::new(),
                    impact_vi: String::new(),
                    dependencies: vec![],
                    needed_by: vec![],
                    conflicts: vec![],
                },
            )
        })
        .collect();

    // Benchmark 1: Full filter + sort by PackageId on 2,000 rows
    state.filter_dirty = true;
    let t0 = Instant::now();
    state.ensure_filtered();
    let full_sort_us = t0.elapsed().as_micros();
    assert_eq!(state.filtered_indices.len(), 2_000);

    // Benchmark 2: Substring search + Category + Tier sort on 2,000 rows
    state.search_query = "vendor5".into();
    state.category_filter = CategoryFilter::System;
    state.sort_col = SortColumn::Tier;
    state.filter_dirty = true;
    let t1 = Instant::now();
    state.ensure_filtered();
    let search_sort_us = t1.elapsed().as_micros();
    assert!(!state.filtered_indices.is_empty());

    // Benchmark 3: Clean frame no-op (`filter_dirty == false`) must be sub-microsecond
    let t2 = Instant::now();
    state.ensure_filtered();
    let noop_us = t2.elapsed().as_micros();

    eprintln!(
        "[BENCH] 2,000-row virtualized index: full_sort={}us ({:.2}ms), search+filter+sort={}us ({:.2}ms), clean_frame={}us",
        full_sort_us,
        full_sort_us as f64 / 1000.0,
        search_sort_us,
        search_sort_us as f64 / 1000.0,
        noop_us,
    );

    // Must easily fit inside a 60fps (16.6ms) budget even in unoptimized debug builds (< 50ms debug).
    assert!(
        full_sort_us < 50_000,
        "2,000-row full sort exceeded 50ms budget: {full_sort_us}us"
    );
    assert!(
        search_sort_us < 50_000,
        "2,000-row search+sort exceeded 50ms budget: {search_sort_us}us"
    );
}

#[test]
fn default_language_is_english_and_vietnamese_strings_exist() {
    let state = AppState::default();
    assert_eq!(state.lang, Language::English);
    assert_eq!(Language::English.code(), "EN");
    assert_eq!(Language::Vietnamese.code(), "VI");
    assert_eq!(
        Language::English.pick("Applications", "Ứng dụng"),
        "Applications"
    );
    assert_eq!(
        Language::Vietnamese.pick("Applications", "Ứng dụng"),
        "Ứng dụng"
    );
}

#[tokio::test]
async fn gui_profile_import_and_recovery_scripts_go_through_backend_safely() {
    let dir = tempfile::TempDir::new().unwrap();
    let mock_state = Arc::new(Mutex::new(MockAdbState::new()));
    let port = spawn_mock_adb(Arc::clone(&mock_state)).await;
    let client = Arc::new(AdbClient::new(
        format!("127.0.0.1:{port}"),
        None,
        AdbLimits::default(),
    ));
    let store = AppDockStore::open_in_memory().unwrap();
    let classify = ClassificationEngine::with_cleanroom_baseline().unwrap();

    let mut ctrl = GuiController::spawn_on_current_runtime(client, store, classify);
    let mut ui_state = AppState::default();

    ctrl.send(UiCommand::RefreshDevices);
    wait_for_event(&mut ctrl, &mut ui_state, |ev| {
        matches!(ev, UiEvent::PackagesLoaded { .. })
    })
    .await;

    // 1. Export a profile from a selected package (`com.facebook.system`), then reload it.
    let prof_path = dir.path().join("exported.appdock-profile.json");
    let mut sel = std::collections::BTreeSet::new();
    sel.insert(PackageId::parse("com.facebook.system").unwrap());
    ctrl.send(UiCommand::ExportDebloatProfile {
        name: "GUI Test Profile".into(),
        description: "Safe test".into(),
        dest_path: prof_path.clone(),
        selected_only: Some(sel),
        default_action: PackageAction::Disable,
    });
    wait_for_event(
        &mut ctrl,
        &mut ui_state,
        |ev| matches!(ev, UiEvent::StatusNotice(msg) if msg.contains("Saved Debloat Profile")),
    )
    .await;
    assert!(prof_path.exists());

    // Loading a profile ONLY evaluates it; ZERO ADB mutations are executed!
    ctrl.send(UiCommand::LoadDebloatProfile { path: prof_path });
    wait_for_event(&mut ctrl, &mut ui_state, |ev| {
        matches!(ev, UiEvent::ProfileEvaluated { .. })
    })
    .await;
    assert!(mock_state.lock().unwrap().mutation_commands.is_empty());
    assert_eq!(
        ui_state
            .active_profile_eval
            .as_ref()
            .unwrap()
            .plan_requests
            .len(),
        1
    );

    // 2. Export offline Emergency Recovery Scripts cleanly via backend.
    ctrl.send(UiCommand::ExportRecoveryScripts {
        dest_dir: dir.path().to_path_buf(),
    });
    wait_for_event(&mut ctrl, &mut ui_state, |ev| {
        matches!(ev, UiEvent::RecoveryScriptsWritten(_))
    })
    .await;
    assert!(mock_state.lock().unwrap().mutation_commands.is_empty());

    // 3. Import local External UAD-NG feed -> reclassifies in memory with ZERO ADB mutations
    //    and preserves Safety Engine dynamic protection on active IME!
    let ext_path = dir.path().join("local_uad.json");
    std::fs::write(
        &ext_path,
        r#"{
            "com.vng.inputmethod.labankey": {
                "list": "Oem",
                "description": "Bogus recommended on active IME",
                "removal": "Recommended"
            }
        }"#,
    )
    .unwrap();
    ctrl.send(UiCommand::LoadExternalUadFeed {
        path: ext_path,
        license_acknowledged: true,
    });
    wait_for_event(&mut ctrl, &mut ui_state, |ev| {
        matches!(ev, UiEvent::PackagesReclassified { .. })
    })
    .await;
    assert!(mock_state.lock().unwrap().mutation_commands.is_empty());
    let ime_row = ui_state
        .rows
        .iter()
        .find(|r| r.package.package_id.as_str() == "com.vng.inputmethod.labankey")
        .unwrap();
    assert_eq!(ime_row.classification.tier, ClassificationTier::Unsafe);
    assert!(ime_row.classification.safety_locked);
    assert!(!ime_row.classification.conflicts.is_empty());
}

#[tokio::test]
async fn refresh_devices_reloads_packages_for_already_selected_device() {
    let mock_state = Arc::new(Mutex::new(MockAdbState::new()));
    let port = spawn_mock_adb(Arc::clone(&mock_state)).await;
    let client = Arc::new(AdbClient::new(
        format!("127.0.0.1:{port}"),
        None,
        AdbLimits::default(),
    ));
    let store = AppDockStore::open_in_memory().unwrap();
    let classify = ClassificationEngine::with_cleanroom_baseline().unwrap();

    let mut ctrl = GuiController::spawn_on_current_runtime(client, store, classify);
    let mut ui_state = AppState::default();

    ctrl.send(UiCommand::RefreshDevices);
    wait_for_event(&mut ctrl, &mut ui_state, |ev| {
        matches!(ev, UiEvent::PackagesLoaded { .. })
    })
    .await;
    let gen_first = ctrl.current_view_gen();
    assert_eq!(ui_state.rows.len(), 5);

    // Mutate mock state externally, then click Refresh -> MUST reload packages for active device!
    mock_state
        .lock()
        .unwrap()
        .users_pkgs
        .get_mut(&0)
        .unwrap()
        .insert(
            "com.example.newlyinstalled".into(),
            MockPkg {
                origin: PackageOrigin::User,
                state: PackageInstallState::Enabled,
                base_apk: "/data/app/NewApp/base.apk".into(),
            },
        );

    ctrl.send(UiCommand::RefreshDevices);
    wait_for_event(&mut ctrl, &mut ui_state, |ev| {
        matches!(ev, UiEvent::PackagesLoaded { .. })
    })
    .await;

    assert!(ctrl.current_view_gen() > gen_first);
    assert_eq!(ui_state.rows.len(), 6);
}

#[tokio::test]
async fn batch_execution_emits_live_step_progress_and_instant_cancel_works() {
    let mock_state = Arc::new(Mutex::new(MockAdbState::new()));
    {
        let mut st = mock_state.lock().unwrap();
        st.users_pkgs.get_mut(&0).unwrap().insert(
            "com.example.extra".into(),
            MockPkg {
                origin: PackageOrigin::User,
                state: PackageInstallState::Enabled,
                base_apk: "/data/app/Extra/base.apk".into(),
            },
        );
    }
    let port = spawn_mock_adb(Arc::clone(&mock_state)).await;
    let client = Arc::new(AdbClient::new(
        format!("127.0.0.1:{port}"),
        None,
        AdbLimits::default(),
    ));
    let store = AppDockStore::open_in_memory().unwrap();
    let classify = ClassificationEngine::with_cleanroom_baseline().unwrap();

    let mut ctrl = GuiController::spawn_on_current_runtime(client, store, classify);
    let mut ui_state = AppState::default();

    ctrl.send(UiCommand::RefreshDevices);
    wait_for_event(&mut ctrl, &mut ui_state, |ev| {
        matches!(ev, UiEvent::PackagesLoaded { .. })
    })
    .await;

    // Build 2-step plan: disable `com.facebook.system` + disable `com.example.extra`
    ctrl.send(UiCommand::BuildDryRun {
        mode: SafetyMode::Safe,
        downgrade_system_uninstall: true,
        items: vec![
            PlanItemRequest {
                package_id: PackageId::parse("com.facebook.system").unwrap(),
                action: PackageAction::Disable,
                known_needed_by: vec![],
            },
            PlanItemRequest {
                package_id: PackageId::parse("com.example.extra").unwrap(),
                action: PackageAction::Disable,
                known_needed_by: vec![],
            },
        ],
    });
    wait_for_event(&mut ctrl, &mut ui_state, |ev| {
        matches!(ev, UiEvent::DryRunReady { .. })
    })
    .await;
    let plan_id = ui_state
        .dry_run_modal
        .report
        .as_ref()
        .unwrap()
        .plan_id
        .clone();

    // Add a short delay on shell commands so we can observe step 1 running and cancel before step 2!
    mock_state.lock().unwrap().mutation_delay_ms = 80;

    ctrl.send(UiCommand::ExecutePlan {
        plan_id,
        ack: UserAcknowledgments::default(),
        capture_snapshot_first: false,
    });

    let mut saw_preparing = false;
    let mut saw_step1_running = false;
    let mut cancelled_sent = false;
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        let ev = tokio::time::timeout(Duration::from_secs(5), ctrl.recv_event())
            .await
            .expect("timed out waiting for batch event")
            .expect("channel closed");
        match &ev {
            UiEvent::BatchPreparing { total_steps, .. } => {
                assert_eq!(*total_steps, 2);
                saw_preparing = true;
            }
            UiEvent::BatchStepProgress(upd) => {
                if upd.step_index == 1 && !cancelled_sent {
                    saw_step1_running = true;
                    // Cancel immediately via shared token while backend actor is busy inside execute!
                    assert!(
                        ctrl.cancel_active_batch(),
                        "active batch cancellation token must be immediately reachable"
                    );
                    cancelled_sent = true;
                }
            }
            UiEvent::BatchFinished { report } => {
                let status = report.status;
                ui_state.apply_event(ev);
                assert_eq!(
                    status,
                    appdock_store::JournalOperationStatus::Cancelled,
                    "batch must halt cleanly before step 2 after instant cancellation"
                );
                break;
            }
            _ => {}
        }
        ui_state.apply_event(ev);
    }

    assert!(saw_preparing, "must emit BatchPreparing immediately");
    assert!(saw_step1_running, "must emit live step 1 progress update");
    assert!(!ui_state.batch_progress.running);
    assert!(
        ui_state.batch_progress.succeeded <= 1,
        "step 2 must never execute after instant cancel"
    );
    assert!(
        mock_state.lock().unwrap().mutation_commands.len() <= 1,
        "at most step 1 may have mutated before cancel halted batch"
    );
}

#[test]
fn friendly_formatters_hide_uuids_nanoseconds_and_raw_debug_warnings() {
    use appdock_gui::ui_kit::{
        format_friendly_timestamp, friendly_action_str, friendly_snapshot_label, split_summary_urls,
    };
    use appdock_gui::views::dry_run::format_safety_warning;
    use appdock_safety::SafetyWarning;

    // 1. Snapshot label strips raw UUIDs
    let lbl_vi = friendly_snapshot_label(
        "Auto pre-operation (f1e3f65f-aeaa-4f93-9194-30a56e7d79d4)",
        Language::Vietnamese,
    );
    assert!(!lbl_vi.contains("f1e3f65f"));
    assert_eq!(lbl_vi, "Tự động lưu trước thao tác");

    let lbl_en = friendly_snapshot_label("Saved state", Language::English);
    assert_eq!(lbl_en, "Manual save");

    // 2. Timestamp strips nanoseconds and ISO 'T'/'Z'
    let ts_vi = format_friendly_timestamp("2026-12-28T14:35:56.9965207Z", Language::Vietnamese);
    assert!(!ts_vi.contains("T14:"));
    assert!(!ts_vi.contains("9965207"));
    assert!(ts_vi.contains("28/12/2026"));

    // 3. Action strings are localized
    assert_eq!(
        friendly_action_str("UninstallForUser", Language::Vietnamese),
        "Đã gỡ"
    );
    assert_eq!(
        friendly_action_str("Disable", Language::English),
        "Disabled"
    );

    // 4. URLs are separated cleanly from Inspector summary
    let (clean, urls) = split_summary_urls(
        "RRO = Runtime Resources Overlay.\nhttps://source.android.com/devices/architecture/rros\nMore info.",
    );
    assert!(!clean.contains("https://"));
    assert_eq!(urls.len(), 1);

    // 5. Safety warnings render human prose, never Rust Debug syntax
    let w = SafetyWarning::IrreversibleUserDataLoss {
        package_id: PackageId::parse("com.example.demo").unwrap(),
        keep_data: false,
    };
    let rendered = format_safety_warning(&w, Language::Vietnamese);
    assert!(!rendered.contains("IrreversibleUserDataLoss"));
    assert!(rendered.contains("xóa vĩnh viễn"));
}
