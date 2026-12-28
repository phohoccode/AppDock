#![allow(clippy::unwrap_used, clippy::expect_used)]

use appdock_adb::sync::DEFAULT_FILE_MODE;
use appdock_adb::{
    AdbClient, AdbConnectionKind, AdbDeviceState, AdbError, AdbLimits, AdbServerOwnership,
    protocol::{SHELL_V2_ID_EXIT, SHELL_V2_ID_STDERR, SHELL_V2_ID_STDOUT},
};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;

async fn read_adb_cmd(sock: &mut TcpStream) -> Option<String> {
    let mut len_buf = [0u8; 4];
    if sock.read_exact(&mut len_buf).await.is_err() {
        return None;
    }
    let len = usize::from_str_radix(std::str::from_utf8(&len_buf).ok()?, 16).ok()?;
    let mut cmd_buf = vec![0u8; len];
    sock.read_exact(&mut cmd_buf).await.ok()?;
    Some(String::from_utf8_lossy(&cmd_buf).into_owned())
}

async fn write_okay_len(sock: &mut TcpStream, body: &str) {
    let resp = format!("OKAY{:04x}{body}", body.len());
    sock.write_all(resp.as_bytes()).await.unwrap();
}

async fn write_fail(sock: &mut TcpStream, reason: &str) {
    let resp = format!("FAIL{:04x}{reason}", reason.len());
    sock.write_all(resp.as_bytes()).await.unwrap();
}

async fn write_shell_v2_frame(sock: &mut TcpStream, id: u8, payload: &[u8]) {
    let mut hdr = [0u8; 5];
    hdr[0] = id;
    hdr[1..5].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    sock.write_all(&hdr).await.unwrap();
    sock.write_all(payload).await.unwrap();
}

#[tokio::test]
async fn server_version_compatibility_and_external_ownership() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();

    tokio::spawn(async move {
        // First connection is `is_server_running()` TCP probe, second is `host:version`.
        for _ in 0..3 {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                if let Some(cmd) = read_adb_cmd(&mut sock).await
                    && cmd == "host:version"
                {
                    write_okay_len(&mut sock, "0029").await; // 41
                }
            });
        }
    });

    let client = AdbClient::new(addr, None, AdbLimits::default());
    let info = client.ensure_server_ready().await.unwrap();
    assert_eq!(info.ownership, AdbServerOwnership::ExternalRunning);
    assert_eq!(info.protocol_version, 41);
}

#[tokio::test]
async fn rejects_incompatible_old_adb_protocol_version() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();

    tokio::spawn(async move {
        for _ in 0..3 {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                if let Some(cmd) = read_adb_cmd(&mut sock).await
                    && cmd == "host:version"
                {
                    write_okay_len(&mut sock, "0020").await; // 32 < 39
                }
            });
        }
    });

    let client = AdbClient::new(addr, None, AdbLimits::default());
    let err = client.ensure_server_ready().await.unwrap_err();
    assert!(matches!(
        err,
        AdbError::IncompatibleServerVersion { actual: 32, .. }
    ));
}

#[tokio::test]
async fn track_devices_streams_updates_and_cancels_cleanly() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();

    tokio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        let cmd = read_adb_cmd(&mut sock).await.unwrap();
        assert_eq!(cmd, "host:track-devices-l");
        sock.write_all(b"OKAY").await.unwrap();

        let snap1 = "SER001 unauthorized transport_id:1\n";
        sock.write_all(format!("{:04x}{snap1}", snap1.len()).as_bytes())
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(30)).await;
        let snap2 = "SER001 device model:Pixel_9 transport_id:1\n192.168.2.10:5555 device model:CPH2251 transport_id:2\n";
        sock.write_all(format!("{:04x}{snap2}", snap2.len()).as_bytes())
            .await
            .unwrap();
        // Hold socket open until client cancels.
        tokio::time::sleep(Duration::from_secs(5)).await;
    });

    let client = AdbClient::new(addr, None, AdbLimits::default());
    let cancel = CancellationToken::new();
    let mut rx = client.track_devices(cancel.clone()).await.unwrap();

    let first = rx.recv().await.unwrap().unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].state, AdbDeviceState::Unauthorized);

    let second = rx.recv().await.unwrap().unwrap();
    assert_eq!(second.len(), 2);
    assert_eq!(second[0].state, AdbDeviceState::Device);
    assert_eq!(second[0].connection, AdbConnectionKind::Usb);
    assert_eq!(second[1].connection, AdbConnectionKind::WifiTcpIp);

    cancel.cancel();
    assert!(rx.recv().await.is_none());
}

#[tokio::test]
async fn shell_v2_returns_separate_stdout_stderr_and_exit_code() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();

    tokio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        let t = read_adb_cmd(&mut sock).await.unwrap();
        assert_eq!(t, "host:transport:SER001");
        sock.write_all(b"OKAY").await.unwrap();

        let cmd = read_adb_cmd(&mut sock).await.unwrap();
        assert_eq!(cmd, "shell,v2,raw:pm list users");
        sock.write_all(b"OKAY").await.unwrap();

        write_shell_v2_frame(
            &mut sock,
            SHELL_V2_ID_STDOUT,
            b"Users:\n\tUserInfo{0:Owner:c13} running\n",
        )
        .await;
        write_shell_v2_frame(&mut sock, SHELL_V2_ID_STDERR, b"warn: minor\n").await;
        write_shell_v2_frame(&mut sock, SHELL_V2_ID_EXIT, &[7u8]).await;
    });

    let client = AdbClient::new(addr, None, AdbLimits::default());
    let out = client
        .shell("SER001", "pm list users", None, CancellationToken::new())
        .await
        .unwrap();
    assert!(out.used_v2);
    assert!(out.stdout.contains("UserInfo{0:Owner:c13}"));
    assert_eq!(out.stderr, "warn: minor\n");
    assert_eq!(out.exit_code, 7);
}

#[tokio::test]
async fn shell_falls_back_to_legacy_when_v2_unsupported() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();

    tokio::spawn(async move {
        // Attempt 1: shell,v2 rejected
        let (mut s1, _) = listener.accept().await.unwrap();
        assert_eq!(read_adb_cmd(&mut s1).await.unwrap(), "host:transport:OLD1");
        s1.write_all(b"OKAY").await.unwrap();
        let c1 = read_adb_cmd(&mut s1).await.unwrap();
        assert!(c1.starts_with("shell,v2,raw:"));
        write_fail(&mut s1, "unknown service shell,v2").await;

        // Attempt 2: legacy shell succeeds with sentinel exit code
        let (mut s2, _) = listener.accept().await.unwrap();
        assert_eq!(read_adb_cmd(&mut s2).await.unwrap(), "host:transport:OLD1");
        s2.write_all(b"OKAY").await.unwrap();
        let c2 = read_adb_cmd(&mut s2).await.unwrap();
        assert!(c2.starts_with("shell:echo hello"));
        s2.write_all(b"OKAYhello\n__APPDOCK_RC__:0\n")
            .await
            .unwrap();
    });

    let client = AdbClient::new(addr, None, AdbLimits::default());
    let out = client
        .shell("OLD1", "echo hello", None, CancellationToken::new())
        .await
        .unwrap();
    assert!(!out.used_v2);
    assert_eq!(out.stdout, "hello");
    assert_eq!(out.exit_code, 0);
}

#[tokio::test]
async fn shell_enforces_max_output_limit() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();

    tokio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        let _ = read_adb_cmd(&mut sock).await;
        sock.write_all(b"OKAY").await.unwrap();
        let _ = read_adb_cmd(&mut sock).await;
        sock.write_all(b"OKAY").await.unwrap();
        write_shell_v2_frame(&mut sock, SHELL_V2_ID_STDOUT, &[b'A'; 4096]).await;
    });

    let limits = AdbLimits {
        max_shell_output_bytes: 1024,
        ..AdbLimits::default()
    };
    let client = AdbClient::new(addr, None, limits);
    let err = client
        .shell("SER1", "cat huge", None, CancellationToken::new())
        .await
        .unwrap_err();
    assert!(matches!(err, AdbError::PayloadLimitExceeded { .. }));
}

#[tokio::test]
async fn sync_stat_send_and_recv_round_trip() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let stored = Arc::new(Mutex::new(Vec::<u8>::new()));
    let stored_srv = Arc::clone(&stored);

    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let stored_conn = Arc::clone(&stored_srv);
            tokio::spawn(async move {
                let Some(cmd) = read_adb_cmd(&mut sock).await else {
                    return;
                };
                if cmd == "host-serial:SER1:features" {
                    write_okay_len(&mut sock, "shell_v2,stat_v2,sendrecv_v2").await;
                    return;
                }
                if cmd == "host:transport:SER1" {
                    sock.write_all(b"OKAY").await.unwrap();
                    let Some(svc) = read_adb_cmd(&mut sock).await else {
                        return;
                    };
                    assert_eq!(svc, "sync:");
                    sock.write_all(b"OKAY").await.unwrap();

                    let mut hdr = [0u8; 8];
                    sock.read_exact(&mut hdr).await.unwrap();
                    let tag = &hdr[0..4];
                    let path_len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
                    let mut path = vec![0u8; path_len];
                    sock.read_exact(&mut path).await.unwrap();

                    if tag == b"SEND" {
                        let mut received = Vec::new();
                        loop {
                            let mut ch = [0u8; 8];
                            sock.read_exact(&mut ch).await.unwrap();
                            if &ch[0..4] == b"DATA" {
                                let n = u32::from_le_bytes([ch[4], ch[5], ch[6], ch[7]]) as usize;
                                let mut body = vec![0u8; n];
                                sock.read_exact(&mut body).await.unwrap();
                                received.extend_from_slice(&body);
                            } else if &ch[0..4] == b"DONE" {
                                *stored_conn.lock().unwrap() = received;
                                sock.write_all(b"OKAY\0\0\0\0").await.unwrap();
                                break;
                            }
                        }
                    } else if tag == b"STA2" {
                        let data_len = stored_conn.lock().unwrap().len() as u64;
                        let mut resp = [0u8; 72];
                        resp[0..4].copy_from_slice(b"STA2");
                        resp[4..8].copy_from_slice(&0u32.to_le_bytes()); // err = 0
                        resp[24..28].copy_from_slice(&DEFAULT_FILE_MODE.to_le_bytes());
                        resp[40..48].copy_from_slice(&data_len.to_le_bytes());
                        resp[56..64].copy_from_slice(&1_700_000_000i64.to_le_bytes());
                        sock.write_all(&resp).await.unwrap();
                    } else if tag == b"RECV" {
                        let data = stored_conn.lock().unwrap().clone();
                        for chunk in data.chunks(1024) {
                            let mut ch = [0u8; 8];
                            ch[0..4].copy_from_slice(b"DATA");
                            ch[4..8].copy_from_slice(&(chunk.len() as u32).to_le_bytes());
                            sock.write_all(&ch).await.unwrap();
                            sock.write_all(chunk).await.unwrap();
                        }
                        sock.write_all(b"DONE\0\0\0\0").await.unwrap();
                    }
                }
            });
        }
    });

    let dir = tempfile::tempdir().unwrap();
    let src_file = dir.path().join("sample.bin");
    let dst_file = dir.path().join("pulled.bin");
    let payload: Vec<u8> = (0..150_000).map(|i| (i % 251) as u8).collect();
    std::fs::write(&src_file, &payload).unwrap();

    let client = AdbClient::new(addr, None, AdbLimits::default());

    let mut send_progress = Vec::new();
    let sent = client
        .sync_send_file_with_progress(
            "SER1",
            &src_file,
            "/data/local/tmp/sample.bin",
            DEFAULT_FILE_MODE,
            CancellationToken::new(),
            |p| send_progress.push(p.transferred_bytes),
        )
        .await
        .unwrap();
    assert_eq!(sent, payload.len() as u64);
    assert_eq!(send_progress.last().copied(), Some(payload.len() as u64));

    let stat = client
        .sync_stat("SER1", "/data/local/tmp/sample.bin")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stat.size, payload.len() as u64);
    assert_eq!(stat.mtime, 1_700_000_000);

    let received = client
        .sync_recv_file_with_progress(
            "SER1",
            "/data/local/tmp/sample.bin",
            &dst_file,
            CancellationToken::new(),
            |_| {},
        )
        .await
        .unwrap();
    assert_eq!(received, payload.len() as u64);
    assert_eq!(std::fs::read(&dst_file).unwrap(), payload);
}

#[tokio::test]
async fn wireless_pair_connect_disconnect_and_tcpip_round_trip() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();

    tokio::spawn(async move {
        for _ in 0..4 {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let cmd = read_adb_cmd(&mut sock).await.unwrap();
            if cmd == "host:pair:123456:192.168.2.50:37123" {
                write_okay_len(&mut sock, "Successfully paired to 192.168.2.50:37123").await;
            } else if cmd == "host:connect:192.168.2.50:5555" {
                write_okay_len(&mut sock, "connected to 192.168.2.50:5555").await;
            } else if cmd == "host:disconnect:192.168.2.50:5555" {
                write_okay_len(&mut sock, "disconnected 192.168.2.50:5555").await;
            } else if cmd == "host:transport:USB1" {
                sock.write_all(b"OKAY").await.unwrap();
                let sub = read_adb_cmd(&mut sock).await.unwrap();
                assert_eq!(sub, "tcpip:5555");
                sock.write_all(b"OKAYrestarting in TCP mode port: 5555\n")
                    .await
                    .unwrap();
            }
        }
    });

    let client = AdbClient::new(addr, None, AdbLimits::default());
    let pair_msg = client
        .pair_wireless("192.168.2.50:37123", "123456")
        .await
        .unwrap();
    assert!(pair_msg.contains("Successfully paired"));

    let conn_msg = client.connect_wifi("192.168.2.50:5555").await.unwrap();
    assert!(conn_msg.contains("connected"));

    let disc_msg = client.disconnect_wifi("192.168.2.50:5555").await.unwrap();
    assert!(disc_msg.contains("disconnected"));

    let tcpip_msg = client.enable_tcpip("USB1", 5555).await.unwrap();
    assert!(tcpip_msg.contains("5555"));
}
