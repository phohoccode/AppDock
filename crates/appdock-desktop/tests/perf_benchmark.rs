//! Reproducible Rust Backend Performance Benchmark Harness (run with `-- --ignored --nocapture`).
//! Exercises real `AdbClient` over loopback TCP (shell,v2 + sync:STA2 + sync:RECV)
//! across 500, 2,000, and 5,000 packages (Cold & Warm icon cache) plus a read-only
//! copy of local `%LOCALAPPDATA%\AppDock\appdock.db` when present.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use appdock_adb::{AdbClient, AdbLimits};
use appdock_android::{PackageId, PackageInstallState, PackageOrigin};
use appdock_classify::ClassificationEngine;
use appdock_core::compute_icon_cache_key_scoped;
use appdock_desktop::bridge::{BackendCmd, DesktopController, EventSink};
use appdock_store::{AppDockStore, IconCacheEntry};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

#[derive(Clone)]
struct BenchPkg {
    origin: PackageOrigin,
    state: PackageInstallState,
    base_apk: String,
}

#[allow(clippy::struct_field_names)]
struct MockAdbCounters {
    shell_calls: AtomicU64,
    sync_stat_calls: AtomicU64,
    sync_recv_calls: AtomicU64,
}

impl MockAdbCounters {
    fn new() -> Self {
        Self {
            shell_calls: AtomicU64::new(0),
            sync_stat_calls: AtomicU64::new(0),
            sync_recv_calls: AtomicU64::new(0),
        }
    }

    fn reset(&self) {
        self.shell_calls.store(0, Ordering::SeqCst);
        self.sync_stat_calls.store(0, Ordering::SeqCst);
        self.sync_recv_calls.store(0, Ordering::SeqCst);
    }
}

struct MockServerData {
    serial: String,
    scan_payload: String,
    apk_bytes: Vec<u8>,
    counters: MockAdbCounters,
}

fn build_dataset(
    pkg_count: usize,
    apk_bytes: Vec<u8>,
) -> (Arc<MockServerData>, Vec<(String, String)>) {
    use std::fmt::Write as _;
    let mut pkgs = BTreeMap::new();
    pkgs.insert(
        "android".to_string(),
        BenchPkg {
            origin: PackageOrigin::System,
            state: PackageInstallState::Enabled,
            base_apk: "/system/framework/framework-res.apk".into(),
        },
    );
    pkgs.insert(
        "com.android.launcher".to_string(),
        BenchPkg {
            origin: PackageOrigin::System,
            state: PackageInstallState::Enabled,
            base_apk: "/system/priv-app/Launcher/base.apk".into(),
        },
    );
    pkgs.insert(
        "com.google.android.webview".to_string(),
        BenchPkg {
            origin: PackageOrigin::System,
            state: PackageInstallState::Enabled,
            base_apk: "/system/app/WebView/base.apk".into(),
        },
    );
    pkgs.insert(
        "com.vng.inputmethod.labankey".to_string(),
        BenchPkg {
            origin: PackageOrigin::User,
            state: PackageInstallState::Enabled,
            base_apk: "/data/app/LabanKey/base.apk".into(),
        },
    );

    let mut pkg_paths = Vec::with_capacity(pkg_count);
    for i in 0..pkg_count.saturating_sub(4) {
        let name = format!("com.bench.vendor{}.app{:04}", i % 25, i);
        let apk = format!("/data/app/bench_{i}/base.apk");
        let origin = match i % 3 {
            0 => PackageOrigin::User,
            1 => PackageOrigin::System,
            _ => PackageOrigin::UpdatedSystem,
        };
        let state = if i % 11 == 0 {
            PackageInstallState::Disabled
        } else {
            PackageInstallState::Enabled
        };
        pkg_paths.push((name.clone(), apk.clone()));
        pkgs.insert(
            name,
            BenchPkg {
                origin,
                state,
                base_apk: apk,
            },
        );
    }

    let mut all_u = String::from("===ALL_U===\n");
    let mut user3 = String::from("===USER3===\n");
    let mut inst = String::from("===INST===\n");
    let mut dis = String::from("===DIS===\n");
    let mut sys = String::from("===SYS===\n");
    for (name, p) in &pkgs {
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
    let data = Arc::new(MockServerData {
        serial: "BENCH_SERIAL_001".into(),
        scan_payload: format!("{all_u}{user3}{inst}{dis}{sys}"),
        apk_bytes,
        counters: MockAdbCounters::new(),
    });
    (data, pkg_paths)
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

async fn handle_sync_session(stream: &mut TcpStream, data: &MockServerData) {
    let mut hdr = [0u8; 8];
    while stream.read_exact(&mut hdr).await.is_ok() {
        let tag = &hdr[0..4];
        let path_len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
        if tag == b"QUIT" {
            break;
        }
        let mut path_buf = vec![0u8; path_len];
        if stream.read_exact(&mut path_buf).await.is_err() {
            break;
        }
        let remote_path = String::from_utf8_lossy(&path_buf);

        if tag == b"STA2" {
            data.counters.sync_stat_calls.fetch_add(1, Ordering::SeqCst);
            let mut resp = [0u8; 72];
            resp[0..4].copy_from_slice(b"STA2");
            if remote_path.contains("split_config.") {
                // ENOENT (error = 2, mode = 0)
                resp[4..8].copy_from_slice(&2u32.to_le_bytes());
            } else {
                resp[24..28].copy_from_slice(&0o100_644u32.to_le_bytes());
                resp[40..48].copy_from_slice(&(data.apk_bytes.len() as u64).to_le_bytes());
                resp[56..64].copy_from_slice(&1_735_000_000i64.to_le_bytes());
            }
            let _ = stream.write_all(&resp).await;
        } else if tag == b"STAT" {
            data.counters.sync_stat_calls.fetch_add(1, Ordering::SeqCst);
            let mut resp = [0u8; 16];
            resp[0..4].copy_from_slice(b"STAT");
            if !remote_path.contains("split_config.") {
                resp[4..8].copy_from_slice(&0o100_644u32.to_le_bytes());
                resp[8..12].copy_from_slice(&(data.apk_bytes.len() as u32).to_le_bytes());
                resp[12..16].copy_from_slice(&1_735_000_000u32.to_le_bytes());
            }
            let _ = stream.write_all(&resp).await;
        } else if tag == b"RECV" {
            data.counters.sync_recv_calls.fetch_add(1, Ordering::SeqCst);
            for chunk in data.apk_bytes.chunks(64 * 1024) {
                let _ = stream.write_all(b"DATA").await;
                let _ = stream.write_all(&(chunk.len() as u32).to_le_bytes()).await;
                let _ = stream.write_all(chunk).await;
            }
            let _ = stream.write_all(b"DONE\x00\x00\x00\x00").await;
        } else {
            break;
        }
    }
}

async fn spawn_mock_adb_server(data: Arc<MockServerData>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let data = Arc::clone(&data);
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
                    let body = format!(
                        "{} device product:CPH2251 model:CPH2251 device:OP4F57L1\n",
                        data.serial
                    );
                    write_frame(&mut stream, body.as_bytes()).await;
                    return;
                }
                if req.starts_with("host:transport:") {
                    let _ = stream.write_all(b"OKAY").await;
                    let Some(cmd) = read_req(&mut stream).await else {
                        return;
                    };
                    if cmd == "sync:" {
                        let _ = stream.write_all(b"OKAY").await;
                        handle_sync_session(&mut stream, &data).await;
                        return;
                    }
                    if let Some(shell_cmd) = cmd
                        .strip_prefix("shell,v2,raw:")
                        .or_else(|| cmd.strip_prefix("shell,v2:"))
                    {
                        let _ = stream.write_all(b"OKAY").await;
                        data.counters.shell_calls.fetch_add(1, Ordering::SeqCst);
                        let stdout = if shell_cmd.contains("echo S1=$(getprop ro.serialno)") {
                            format!("S1={}\nS2={}\n", data.serial, data.serial)
                        } else if shell_cmd.contains("ro.product.manufacturer") {
                            format!(
                                "SERIAL={}\nBOOTSER={}\nMFR=OPPO\nBRAND=OPPO\nMODEL=CPH2251\nMKT=OPPO Reno6 5G\nOPPO_MKT=OPPO Reno6 5G\nREL=13\nSDK=33\nFP=OPPO/CPH2251/OP4F57L1:13/TP1A/1:user/release-keys\nDISP=CPH2251_11_F.45\nLOCALE=vi-VN\nCOLOROS=V13.1\nlevel: 85\n",
                                data.serial, data.serial
                            )
                        } else if shell_cmd.contains("pm list users") {
                            "===FG===\n0\n===USERS===\nUsers:\n\tUserInfo{0:Owner:c13} running\n"
                                .into()
                        } else if shell_cmd.contains("ACCESS:") {
                            "ACCESS:0:OK\n".into()
                        } else if shell_cmd.contains("===HOME_ACTIVE===") {
                            "===HOME_ACTIVE===\ncom.android.launcher/.Main\n\
                            ===HOME_ALL===\ncom.android.launcher/.Main\n\
                            ===IME_ACTIVE===\ncom.vng.inputmethod.labankey/.Ime\n\
                            ===IME_ALL===\ncom.vng.inputmethod.labankey/.Ime\n\
                            ===WEBVIEW===\nCurrent WebView Update Service state\n  Valid package com.google.android.webview (120.0)\n  Current WebView package (name, version): (com.google.android.webview, 120.0)\n\
                            ===DEVPOLICY===\nCurrent Device Policy Manager state:\n  Enabled Device Admins (User 0):\n\
                            ===DIALER===\n===SMS===\n===ACCESSIBILITY===\nnull\n"
                                .into()
                        } else if shell_cmd.contains("===ALL_U===") {
                            data.scan_payload.clone()
                        } else {
                            String::new()
                        };
                        write_shell_v2(&mut stream, &stdout, 0).await;
                        return;
                    }
                    let _ = stream.write_all(b"OKAY").await;
                    return;
                }
                if req.starts_with("host-serial:") && req.ends_with(":features") {
                    let _ = stream.write_all(b"OKAY").await;
                    write_frame(&mut stream, b"shell_v2,stat_v2,sendrecv_v2").await;
                    return;
                }
                let _ = stream.write_all(b"FAIL0007unknown").await;
            });
        }
    });
    addr
}

struct CountingSink {
    tx: mpsc::UnboundedSender<(String, serde_json::Value)>,
    total_events: Arc<AtomicU64>,
}

impl EventSink for CountingSink {
    fn emit_json(&self, event: &str, payload: serde_json::Value) {
        self.total_events.fetch_add(1, Ordering::SeqCst);
        let _ = self.tx.send((event.to_string(), payload));
    }
}

fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Pure-Rust zero-dependency minimal stored ZIP containing a single real 64x64 PNG launcher icon.
fn build_minimal_valid_apk_bytes() -> (Vec<u8>, Vec<u8>) {
    let mut png_bytes = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let icons_dir = PathBuf::from(local)
            .join("AppDock")
            .join("cache")
            .join("icons");
        if let Ok(entries) = std::fs::read_dir(icons_dir) {
            for e in entries.flatten() {
                if e.path().extension().is_some_and(|x| x == "png")
                    && let Ok(b) = std::fs::read(e.path())
                    && b.len() > 100
                    && b.starts_with(b"\x89PNG\r\n\x1a\n")
                {
                    png_bytes = b;
                    break;
                }
            }
        }
    }
    assert!(
        !png_bytes.is_empty(),
        "Expected at least one real PNG icon in local AppDock cache for benchmark"
    );

    let name = b"res/mipmap-xxhdpi-v4/ic_launcher.png";
    let crc = crc32_ieee(&png_bytes);
    let size = png_bytes.len() as u32;
    let name_len = name.len() as u16;

    let mut zip = Vec::with_capacity(png_bytes.len() + 256);
    // Local file header
    zip.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
    zip.extend_from_slice(&20u16.to_le_bytes()); // version needed
    zip.extend_from_slice(&0u16.to_le_bytes()); // flags
    zip.extend_from_slice(&0u16.to_le_bytes()); // stored
    zip.extend_from_slice(&0u16.to_le_bytes()); // mod time
    zip.extend_from_slice(&0u16.to_le_bytes()); // mod date
    zip.extend_from_slice(&crc.to_le_bytes());
    zip.extend_from_slice(&size.to_le_bytes());
    zip.extend_from_slice(&size.to_le_bytes());
    zip.extend_from_slice(&name_len.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes()); // extra len
    zip.extend_from_slice(name);
    zip.extend_from_slice(&png_bytes);

    let cd_offset = zip.len() as u32;
    // Central directory header
    zip.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
    zip.extend_from_slice(&20u16.to_le_bytes()); // version made by
    zip.extend_from_slice(&20u16.to_le_bytes()); // version needed
    zip.extend_from_slice(&0u16.to_le_bytes()); // flags
    zip.extend_from_slice(&0u16.to_le_bytes()); // stored
    zip.extend_from_slice(&0u16.to_le_bytes()); // mod time
    zip.extend_from_slice(&0u16.to_le_bytes()); // mod date
    zip.extend_from_slice(&crc.to_le_bytes());
    zip.extend_from_slice(&size.to_le_bytes());
    zip.extend_from_slice(&size.to_le_bytes());
    zip.extend_from_slice(&name_len.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes()); // extra
    zip.extend_from_slice(&0u16.to_le_bytes()); // comment
    zip.extend_from_slice(&0u16.to_le_bytes()); // disk start
    zip.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
    zip.extend_from_slice(&0u32.to_le_bytes()); // external attrs
    zip.extend_from_slice(&0u32.to_le_bytes()); // local header offset
    zip.extend_from_slice(name);

    let cd_size = (zip.len() as u32) - cd_offset;
    // End of central directory
    zip.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes()); // disk num
    zip.extend_from_slice(&0u16.to_le_bytes()); // cd disk
    zip.extend_from_slice(&1u16.to_le_bytes()); // entries on disk
    zip.extend_from_slice(&1u16.to_le_bytes()); // total entries
    zip.extend_from_slice(&cd_size.to_le_bytes());
    zip.extend_from_slice(&cd_offset.to_le_bytes());
    zip.extend_from_slice(&0u16.to_le_bytes()); // comment len

    (zip, png_bytes)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "Performance benchmark harness; run explicitly with -- --ignored --nocapture"]
async fn benchmark_rust_backend_baseline_and_post() {
    let (apk_bytes, sample_png) = build_minimal_valid_apk_bytes();
    let mut dataset_reports = Vec::new();

    for count in [500usize, 2_000, 5_000] {
        let tmp = tempfile::tempdir().unwrap();
        let icons_dir = tmp.path().join("icons");
        std::fs::create_dir_all(&icons_dir).unwrap();

        let (server_data, pkg_paths) = build_dataset(count, apk_bytes.clone());
        let addr = spawn_mock_adb_server(Arc::clone(&server_data)).await;
        let adb = Arc::new(AdbClient::new(addr, None, AdbLimits::default()));

        let (ev_tx, mut ev_rx) = mpsc::unbounded_channel();
        let total_events = Arc::new(AtomicU64::new(0));
        let sink: Arc<dyn EventSink> = Arc::new(CountingSink {
            tx: ev_tx,
            total_events: Arc::clone(&total_events),
        });

        let ctrl = DesktopController::spawn_for_tests_with_adb(
            adb,
            AppDockStore::open_in_memory().unwrap(),
            ClassificationEngine::with_cleanroom_baseline().unwrap(),
            Some(icons_dir.clone()),
            sink,
            false,
        );

        // 1. Device select + full package scan & classification
        let t_scan0 = Instant::now();
        ctrl.send(BackendCmd::RefreshDevices).unwrap();
        let mut loaded_count = 0usize;
        while let Some((ev, payload)) = tokio::time::timeout(Duration::from_secs(30), ev_rx.recv())
            .await
            .expect("timeout waiting for packages-loaded")
        {
            if ev == "appdock://packages-loaded" {
                loaded_count = payload["rows"].as_array().map_or(0, Vec::len);
                break;
            }
        }
        let scan_ms = t_scan0.elapsed().as_secs_f64() * 1000.0;
        let scan_adb_shells = server_data.counters.shell_calls.load(Ordering::SeqCst);

        // Drain initial warmup queue briefly
        tokio::time::sleep(Duration::from_millis(150)).await;
        while ev_rx.try_recv().is_ok() {}
        server_data.counters.reset();
        total_events.store(0, Ordering::SeqCst);

        // 2. Cold icon loading (60 distinct packages not in cache)
        let cold_n = 60usize;
        let cold_targets: std::collections::HashSet<String> = pkg_paths
            .iter()
            .skip(100)
            .take(cold_n)
            .map(|(p, _)| p.clone())
            .collect();
        let t_cold0 = Instant::now();
        for (pkg, apk) in pkg_paths.iter().skip(100).take(cold_n) {
            ctrl.send(BackendCmd::RequestPackageIcon {
                package_id: PackageId::parse(pkg).unwrap(),
                base_apk_path: apk.clone(),
                force: false,
            })
            .unwrap();
        }
        let mut cold_remaining = cold_targets;
        let mut cold_ready = 0usize;
        while !cold_remaining.is_empty() {
            let (ev, payload) = tokio::time::timeout(Duration::from_secs(30), ev_rx.recv())
                .await
                .expect("timeout waiting for cold icon")
                .unwrap();
            if ev == "appdock://icon-event"
                && let Some(pid) = payload["packageId"].as_str()
                && cold_remaining.remove(pid)
                && payload["status"].as_str() == Some("ready")
            {
                cold_ready += 1;
            }
        }
        assert_eq!(cold_ready, cold_n, "all cold icons should resolve ready");
        let cold_ms = t_cold0.elapsed().as_secs_f64() * 1000.0;
        let cold_stat = server_data.counters.sync_stat_calls.load(Ordering::SeqCst);
        let cold_recv = server_data.counters.sync_recv_calls.load(Ordering::SeqCst);
        let cold_ipc = total_events.load(Ordering::SeqCst);

        // 3. Warm icon loading (120 packages pre-populated in disk cache)
        let warm_n = 120usize;
        let warm_targets: std::collections::HashSet<String> = pkg_paths
            .iter()
            .skip(200)
            .take(warm_n)
            .map(|(p, _)| p.clone())
            .collect();
        for (pkg, _apk) in pkg_paths.iter().skip(200).take(warm_n) {
            let key = compute_icon_cache_key_scoped(
                "BENCH_SERIAL_001",
                0,
                pkg,
                apk_bytes.len() as u64,
                1_735_000_000,
                "",
            );
            std::fs::write(icons_dir.join(format!("{key}.png")), &sample_png).unwrap();
            std::fs::write(
                icons_dir.join(format!("{key}.label")),
                format!("Label {pkg}"),
            )
            .unwrap();
        }

        server_data.counters.reset();
        total_events.store(0, Ordering::SeqCst);
        let t_warm0 = Instant::now();
        for (pkg, apk) in pkg_paths.iter().skip(200).take(warm_n) {
            ctrl.send(BackendCmd::RequestPackageIcon {
                package_id: PackageId::parse(pkg).unwrap(),
                base_apk_path: apk.clone(),
                force: false,
            })
            .unwrap();
        }
        let mut warm_remaining = warm_targets;
        let mut warm_ready = 0usize;
        while !warm_remaining.is_empty() {
            let (ev, payload) = tokio::time::timeout(Duration::from_secs(30), ev_rx.recv())
                .await
                .expect("timeout waiting for warm icon")
                .unwrap();
            if ev == "appdock://icon-event"
                && let Some(pid) = payload["packageId"].as_str()
                && warm_remaining.remove(pid)
                && payload["status"].as_str() == Some("ready")
            {
                warm_ready += 1;
            }
        }
        assert_eq!(warm_ready, warm_n, "all warm icons should resolve ready");
        let warm_ms = t_warm0.elapsed().as_secs_f64() * 1000.0;
        let warm_stat = server_data.counters.sync_stat_calls.load(Ordering::SeqCst);
        let warm_recv = server_data.counters.sync_recv_calls.load(Ordering::SeqCst);
        let warm_ipc = total_events.load(Ordering::SeqCst);

        // 4. 120 concurrent IconStore protocol reads
        let icon_store = ctrl.icon_store();
        let keys: Vec<String> = pkg_paths
            .iter()
            .skip(200)
            .take(warm_n)
            .map(|(pkg, _)| {
                compute_icon_cache_key_scoped(
                    "BENCH_SERIAL_001",
                    0,
                    pkg,
                    apk_bytes.len() as u64,
                    1_735_000_000,
                    "",
                )
            })
            .collect();
        let t_proto0 = Instant::now();
        let mut handles = Vec::with_capacity(keys.len());
        for k in keys {
            let store_c = Arc::clone(&icon_store);
            handles.push(tokio::task::spawn_blocking(move || {
                store_c.read_png_bytes_strict(&k).unwrap().len()
            }));
        }
        let mut total_bytes = 0usize;
        for h in handles {
            total_bytes += h.await.unwrap();
        }
        let proto_ms = t_proto0.elapsed().as_secs_f64() * 1000.0;

        dataset_reports.push(serde_json::json!({
            "packageCount": count,
            "loadedCount": loaded_count,
            "scanMs": (scan_ms * 100.0).round() / 100.0,
            "scanAdbShellCalls": scan_adb_shells,
            "coldIconsN": cold_n,
            "coldIconsMs": (cold_ms * 100.0).round() / 100.0,
            "coldAdbStatCalls": cold_stat,
            "coldAdbRecvCalls": cold_recv,
            "coldIpcEvents": cold_ipc,
            "warmIconsN": warm_n,
            "warmIconsMs": (warm_ms * 100.0).round() / 100.0,
            "warmAdbStatCalls": warm_stat,
            "warmAdbRecvCalls": warm_recv,
            "warmIpcEvents": warm_ipc,
            "protocol120ReadsMs": (proto_ms * 100.0).round() / 100.0,
            "protocolBytesServed": total_bytes,
        }));
    }

    // 5. Real local DB copy benchmark (never modifies user's %LOCALAPPDATA%\AppDock!)
    let mut real_db_report = serde_json::json!(null);
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let src_db = PathBuf::from(&local).join("AppDock").join("appdock.db");
        if src_db.is_file() {
            let tmp = tempfile::tempdir().unwrap();
            let dst_db = tmp.path().join("appdock_copy.db");
            std::fs::copy(&src_db, &dst_db).unwrap();
            let src_wal = PathBuf::from(&local).join("AppDock").join("appdock.db-wal");
            if src_wal.is_file() {
                let _ = std::fs::copy(&src_wal, tmp.path().join("appdock_copy.db-wal"));
            }

            // Baseline pattern: open new SQLite connection on every icon cache hit (200 opens)
            let t_open200 = Instant::now();
            for i in 0..200u32 {
                let mut s = AppDockStore::open(&dst_db).unwrap();
                let _ = s.touch_icon_cache_entry(&format!("00000000000000000000{i:04x}"));
            }
            let churn_ms = t_open200.elapsed().as_secs_f64() * 1000.0;

            // Target pattern: 1 persistent worker SQLite connection reused for 200 touches
            let t_reused = Instant::now();
            let mut s = AppDockStore::open(&dst_db).unwrap();
            for i in 0..200u32 {
                let _ = s.touch_icon_cache_entry(&format!("00000000000000000000{i:04x}"));
            }
            let reused_ms = t_reused.elapsed().as_secs_f64() * 1000.0;

            // Baseline pattern: 2x open per cold icon write (100 opens for 50 icons)
            let t_write_churn = Instant::now();
            for i in 0..50u32 {
                let key = format!("aaaaaaaaaaaaaaaaaaaa{i:04x}");
                let mut s1 = AppDockStore::open(&dst_db).unwrap();
                let _ = s1.upsert_icon_cache_entry(&IconCacheEntry {
                    cache_key: key.clone(),
                    file_rel_path: format!("{key}.png"),
                    size_bytes: 4096,
                    width: 64,
                    height: 64,
                });
                drop(s1);
                let mut s2 = AppDockStore::open(&dst_db).unwrap();
                let _ = s2.upsert_package_visuals(
                    "REAL_COPY_SER",
                    &format!("com.bench.pkg{i}"),
                    "/data/app/base.apk",
                    "vi:v2",
                    Some("App"),
                    Some(&key),
                    Some(1024),
                );
            }
            let write_churn_ms = t_write_churn.elapsed().as_secs_f64() * 1000.0;

            // Target pattern: reused connection for 50 cold icon writes (0 extra opens)
            let t_write_reused = Instant::now();
            for i in 50..100u32 {
                let key = format!("bbbbbbbbbbbbbbbbbbbb{i:04x}");
                let _ = s.upsert_icon_cache_entry(&IconCacheEntry {
                    cache_key: key.clone(),
                    file_rel_path: format!("{key}.png"),
                    size_bytes: 4096,
                    width: 64,
                    height: 64,
                });
                let _ = s.upsert_package_visuals(
                    "REAL_COPY_SER",
                    &format!("com.bench.pkg{i}"),
                    "/data/app/base.apk",
                    "vi:v2",
                    Some("App"),
                    Some(&key),
                    Some(1024),
                );
            }
            let write_reused_ms = t_write_reused.elapsed().as_secs_f64() * 1000.0;

            real_db_report = serde_json::json!({
                "sourceDbBytes": std::fs::metadata(&src_db).unwrap().len(),
                "touch200ChurnOpens": 200,
                "touch200ChurnMs": (churn_ms * 100.0).round() / 100.0,
                "touch200ReusedOpens": 1,
                "touch200ReusedMs": (reused_ms * 100.0).round() / 100.0,
                "write50DoubleOpenOpens": 100,
                "write50DoubleOpenMs": (write_churn_ms * 100.0).round() / 100.0,
                "write50ReusedOpens": 0,
                "write50ReusedMs": (write_reused_ms * 100.0).round() / 100.0,
            });
        }
    }

    let report = serde_json::json!({
        "datasets": dataset_reports,
        "realLocalDbCopy": real_db_report,
    });
    if let Ok(out) = std::env::var("APPDOCK_RUST_BENCH_OUT") {
        std::fs::write(out, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    }
    println!("RUST_PERF_BENCHMARK={report}");
}
