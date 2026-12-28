#![allow(clippy::unwrap_used, clippy::expect_used)]

use appdock_adb::{
    AdbClient, AdbLimits,
    protocol::{SHELL_V2_ID_EXIT, SHELL_V2_ID_STDOUT},
};
use appdock_android::{
    PackageId, PackageInstallState, PackageOrigin, RomFamily, UserProfileKind, discover_users,
    inspect_package_details, probe_device_fingerprint, scan_packages_for_user,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;

async fn read_cmd(sock: &mut TcpStream) -> Option<String> {
    let mut len_buf = [0u8; 4];
    sock.read_exact(&mut len_buf).await.ok()?;
    let len = usize::from_str_radix(std::str::from_utf8(&len_buf).ok()?, 16).ok()?;
    let mut buf = vec![0u8; len];
    sock.read_exact(&mut buf).await.ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

async fn send_v2(sock: &mut TcpStream, stdout: &str, exit_code: u8) {
    let mut hdr = [0u8; 5];
    hdr[0] = SHELL_V2_ID_STDOUT;
    hdr[1..5].copy_from_slice(&(stdout.len() as u32).to_le_bytes());
    sock.write_all(&hdr).await.unwrap();
    sock.write_all(stdout.as_bytes()).await.unwrap();

    let exit_hdr = [SHELL_V2_ID_EXIT, 1, 0, 0, 0];
    sock.write_all(&exit_hdr).await.unwrap();
    sock.write_all(&[exit_code]).await.unwrap();
}

#[tokio::test]
async fn end_to_end_read_only_scan_over_mock_adb_tcp() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();

    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let Some(cmd) = read_cmd(&mut sock).await else {
                    return;
                };
                if cmd == "host:devices-l" {
                    let body =
                        "R58M001 device product:dm1q model:SM_S911B device:dm1q transport_id:1\n";
                    let resp = format!("OKAY{:04x}{body}", body.len());
                    sock.write_all(resp.as_bytes()).await.unwrap();
                    return;
                }
                if cmd == "host:transport:R58M001" {
                    sock.write_all(b"OKAY").await.unwrap();
                    let Some(sub) = read_cmd(&mut sock).await else {
                        return;
                    };
                    sock.write_all(b"OKAY").await.unwrap();
                    if sub.contains("echo SERIAL=") {
                        send_v2(
                            &mut sock,
                            "SERIAL=R58M001\nMFR=samsung\nBRAND=samsung\nMODEL=SM-S911B\nMKT=Galaxy S23\nREL=14\nSDK=34\nFP=samsung/dm1q/dm1q:14\nDISP=UP1A\nLOCALE=vi-VN\nONEUI=60100\n  level: 91\n",
                            0,
                        )
                        .await;
                    } else if sub.contains("pm list users") {
                        send_v2(
                            &mut sock,
                            "===FG===\n0\n===USERS===\nUsers:\n\tUserInfo{0:Owner:c13} running\n\tUserInfo{10:Work:1030} running\n\tUserInfo{95:DualApp:2000010} running\n",
                            0,
                        )
                        .await;
                    } else if sub.contains("ACCESS:") {
                        send_v2(
                            &mut sock,
                            "ACCESS:0:OK\nACCESS:10:OK\nACCESS:95:DENIED\n",
                            0,
                        )
                        .await;
                    } else if sub.contains("===ALL_U===") {
                        send_v2(
                            &mut sock,
                            "===ALL_U===\n\
package:/data/app/u/base.apk=com.example.user\n\
package:/system/app/s/base.apk=com.samsung.bloat\n\
package:/data/app/upd/base.apk=com.google.android.gm\n\
package:/product/app/d/base.apk=com.samsung.disabled\n\
package:/system/app/r/base.apk=com.samsung.removed\n\
===USER3===\npackage:com.example.user\n\
===INST===\npackage:com.example.user\npackage:com.samsung.bloat\npackage:com.google.android.gm\npackage:com.samsung.disabled\n\
===DIS===\npackage:com.samsung.disabled\n\
===SYS===\npackage:com.samsung.bloat\npackage:com.google.android.gm\npackage:com.samsung.disabled\npackage:com.samsung.removed\n",
                            0,
                        )
                        .await;
                    } else if sub.contains("stat -c '%s %n'") {
                        send_v2(
                            &mut sock,
                            "1024000 /data/app/u/base.apk\n512000 /system/app/s/base.apk\n",
                            0,
                        )
                        .await;
                    } else if sub.contains("===DUMPSYS===") {
                        send_v2(
                            &mut sock,
                            "===PATHS===\npackage:/data/app/upd/base.apk\npackage:/data/app/upd/split_config.vi.apk\n===DUMPSYS===\n\
versionCode=9901 minSdk=26 targetSdk=34\nversionName=2026.12\npkgFlags=[ SYSTEM UPDATED_SYSTEM_APP ]\n\
User 0: installed=true enabled=0\nandroid.permission.INTERNET: granted=true\n",
                            0,
                        )
                        .await;
                    } else if sub.contains("stat -c '%s'") {
                        send_v2(&mut sock, "2000000\n500000\n", 0).await;
                    }
                }
            });
        }
    });

    let client = AdbClient::new(addr, None, AdbLimits::default());
    let cancel = CancellationToken::new();

    let devs = client.list_devices().await.unwrap();
    assert_eq!(devs.len(), 1);

    let fp = probe_device_fingerprint(&client, &devs[0], cancel.clone())
        .await
        .unwrap();
    assert_eq!(fp.rom_family, RomFamily::OneUi);
    assert_eq!(fp.sdk_int, 34);
    assert_eq!(fp.physical_serial, "R58M001");

    let users = discover_users(&client, &fp.transport_serial, fp.sdk_int, cancel.clone())
        .await
        .unwrap();
    assert_eq!(users.users.len(), 3);
    assert_eq!(users.users[1].profile_kind, UserProfileKind::WorkProfile);
    assert!(users.users[1].accessible);
    assert!(!users.users[2].accessible);

    let scan = scan_packages_for_user(
        &client,
        &fp.transport_serial,
        0,
        fp.sdk_int,
        true,
        cancel.clone(),
    )
    .await
    .unwrap();
    assert_eq!(scan.round_trips, 2); // 1 pm list batch + 1 stat chunk
    assert_eq!(scan.counts.total, 5);
    assert_eq!(scan.counts.user, 1);
    assert_eq!(scan.counts.system, 3);
    assert_eq!(scan.counts.updated_system, 1);
    assert_eq!(scan.counts.enabled, 3);
    assert_eq!(scan.counts.disabled, 1);
    assert_eq!(scan.counts.uninstalled_for_user, 1);

    let gm = scan
        .packages
        .iter()
        .find(|p| p.package_id.as_str() == "com.google.android.gm")
        .unwrap();
    assert_eq!(gm.origin, PackageOrigin::UpdatedSystem);
    assert_eq!(gm.state, PackageInstallState::Enabled);

    let details = inspect_package_details(
        &client,
        &fp.transport_serial,
        &PackageId::parse("com.google.android.gm").unwrap(),
        0,
        fp.sdk_int,
        cancel,
    )
    .await
    .unwrap();
    assert_eq!(details.version_code, Some(9901));
    assert_eq!(details.apk_paths.len(), 2);
    assert_eq!(details.total_apk_size_bytes, Some(2_500_000));
    assert!(details.is_updated_system_flag);
}
