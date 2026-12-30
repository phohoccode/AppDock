//! Read-only Multi-Profile Audit (Owner, Work Profile, Guest, Clone/DualApp).
//!
//! Strictly preserves `(physical_serial, user_id)` isolation:
//! - Never unlocks inaccessible/encrypted profiles
//! - Never synchronizes or propagates mutations across Android users

use crate::error::CoreResult;
use appdock_adb::AdbTransport;
use appdock_android::{
    DeviceFingerprint, PackageInstallState, PackageOrigin, ScannedPackage, UserProfileKind,
    discover_users, scan_packages_for_user,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileAuditSummary {
    pub user_id: u32,
    pub name: String,
    pub profile_kind: String,
    pub accessible: bool,
    pub inaccessible_reason: Option<String>,
    pub total_packages: usize,
    pub enabled_count: usize,
    pub disabled_count: usize,
    pub uninstalled_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MultiProfileGhostFinding {
    pub target_user_id: u32,
    pub target_user_name: String,
    pub package_id: String,
    pub owner_state: String,
    pub target_state: String,
    pub note_en: String,
    pub note_vi: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DualAppSharedWarning {
    pub clone_user_id: u32,
    pub clone_user_name: String,
    pub package_id: String,
    pub note_en: String,
    pub note_vi: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MultiProfileAuditReport {
    pub physical_serial: String,
    pub owner_user_id: u32,
    pub profiles: Vec<ProfileAuditSummary>,
    pub ghost_bloat_findings: Vec<MultiProfileGhostFinding>,
    pub dual_app_shared_warnings: Vec<DualAppSharedWarning>,
}

pub async fn run_multi_profile_audit<T: AdbTransport + ?Sized>(
    transport: &T,
    device: &DeviceFingerprint,
    owner_user_id: u32,
    cancel: CancellationToken,
) -> CoreResult<MultiProfileAuditReport> {
    let users_rep = discover_users(
        transport,
        &device.transport_serial,
        device.sdk_int,
        cancel.clone(),
    )
    .await?;

    let mut profiles = Vec::new();
    let mut scans_by_user: HashMap<u32, (String, UserProfileKind, Vec<ScannedPackage>)> =
        HashMap::new();

    for u in &users_rep.users {
        if cancel.is_cancelled() {
            break;
        }
        let kind_str = format!("{:?}", u.profile_kind);
        if !u.accessible {
            // Strictly skip inaccessible/locked profiles without attempting to unlock.
            profiles.push(ProfileAuditSummary {
                user_id: u.id,
                name: u.name.clone(),
                profile_kind: kind_str,
                accessible: false,
                inaccessible_reason: u.inaccessible_reason.clone(),
                total_packages: 0,
                enabled_count: 0,
                disabled_count: 0,
                uninstalled_count: 0,
            });
            continue;
        }

        match scan_packages_for_user(
            transport,
            &device.transport_serial,
            u.id,
            device.sdk_int,
            false,
            cancel.clone(),
        )
        .await
        {
            Ok(scan) => {
                profiles.push(ProfileAuditSummary {
                    user_id: u.id,
                    name: u.name.clone(),
                    profile_kind: kind_str,
                    accessible: true,
                    inaccessible_reason: None,
                    total_packages: scan.counts.total,
                    enabled_count: scan.counts.enabled,
                    disabled_count: scan.counts.disabled,
                    uninstalled_count: scan.counts.uninstalled_for_user,
                });
                scans_by_user.insert(u.id, (u.name.clone(), u.profile_kind, scan.packages));
            }
            Err(e) => {
                profiles.push(ProfileAuditSummary {
                    user_id: u.id,
                    name: u.name.clone(),
                    profile_kind: kind_str,
                    accessible: false,
                    inaccessible_reason: Some(e.to_string()),
                    total_packages: 0,
                    enabled_count: 0,
                    disabled_count: 0,
                    uninstalled_count: 0,
                });
            }
        }
    }

    let mut ghost_bloat_findings = Vec::new();
    let mut dual_app_shared_warnings = Vec::new();

    if let Some((_, _, owner_pkgs)) = scans_by_user.get(&owner_user_id) {
        let owner_debloated: HashMap<&str, PackageInstallState> = owner_pkgs
            .iter()
            .filter(|p| {
                p.origin != PackageOrigin::User
                    && matches!(
                        p.state,
                        PackageInstallState::Disabled | PackageInstallState::UninstalledForUser
                    )
            })
            .map(|p| (p.package_id.as_str(), p.state))
            .collect();

        let owner_enabled_user_apps: HashSet<&str> = owner_pkgs
            .iter()
            .filter(|p| p.origin == PackageOrigin::User && p.state == PackageInstallState::Enabled)
            .map(|p| p.package_id.as_str())
            .collect();

        for (uid, (uname, kind, pkgs)) in &scans_by_user {
            if *uid == owner_user_id {
                continue;
            }
            for pkg in pkgs {
                if pkg.state != PackageInstallState::Enabled {
                    continue;
                }
                let pid = pkg.package_id.as_str();
                if let Some(owner_st) = owner_debloated.get(pid) {
                    ghost_bloat_findings.push(MultiProfileGhostFinding {
                        target_user_id: *uid,
                        target_user_name: uname.clone(),
                        package_id: pid.to_string(),
                        owner_state: format!("{owner_st:?}"),
                        target_state: "Enabled".into(),
                        note_en: format!(
                            "Disabled/removed on owner profile, but still Enabled on profile '{uname}' (User {uid}). Switch to User {uid} to review safely."
                        ),
                        note_vi: format!(
                            "Đã tắt/gỡ ở hồ sơ chính, nhưng vẫn Bật trên hồ sơ '{uname}' (User {uid}). Chuyển sang User {uid} để kiểm tra riêng."
                        ),
                    });
                }
                if *kind == UserProfileKind::CloneOrDualApp && owner_enabled_user_apps.contains(pid)
                {
                    dual_app_shared_warnings.push(DualAppSharedWarning {
                        clone_user_id: *uid,
                        clone_user_name: uname.clone(),
                        package_id: pid.to_string(),
                        note_en: format!(
                            "Cloned in '{uname}' (User {uid}). Modifying or disabling it on User {owner_user_id} can break the cloned app."
                        ),
                        note_vi: format!(
                            "Đang được nhân bản trong '{uname}' (User {uid}). Tắt hoặc gỡ ở User {owner_user_id} có thể làm hỏng bản sao."
                        ),
                    });
                }
            }
        }
    }

    ghost_bloat_findings.truncate(100);
    dual_app_shared_warnings.truncate(50);

    Ok(MultiProfileAuditReport {
        physical_serial: device.physical_serial.clone(),
        owner_user_id,
        profiles,
        ghost_bloat_findings,
        dual_app_shared_warnings,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use appdock_adb::{
        AdbClient, AdbConnectionKind, AdbLimits,
        protocol::{SHELL_V2_ID_EXIT, SHELL_V2_ID_STDOUT},
    };
    use appdock_android::{DeviceCapabilities, DeviceFormFactor, RomFamily};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    async fn read_cmd(sock: &mut TcpStream) -> Option<String> {
        let mut len_buf = [0u8; 4];
        sock.read_exact(&mut len_buf).await.ok()?;
        let len = usize::from_str_radix(std::str::from_utf8(&len_buf).ok()?, 16).ok()?;
        let mut buf = vec![0u8; len];
        sock.read_exact(&mut buf).await.ok()?;
        Some(String::from_utf8_lossy(&buf).into_owned())
    }

    async fn send_v2(sock: &mut TcpStream, stdout: &str) {
        let mut hdr = [0u8; 5];
        hdr[0] = SHELL_V2_ID_STDOUT;
        hdr[1..5].copy_from_slice(&(stdout.len() as u32).to_le_bytes());
        sock.write_all(&hdr).await.unwrap();
        sock.write_all(stdout.as_bytes()).await.unwrap();
        let exit_hdr = [SHELL_V2_ID_EXIT, 1, 0, 0, 0];
        sock.write_all(&exit_hdr).await.unwrap();
        sock.write_all(&[0u8]).await.unwrap();
    }

    #[tokio::test]
    async fn multi_profile_audit_skips_locked_profiles_and_detects_ghost_bloat() {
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
                    if cmd.starts_with("host:transport:") {
                        sock.write_all(b"OKAY").await.unwrap();
                        let Some(sub) = read_cmd(&mut sock).await else {
                            return;
                        };
                        if let Some(shell_cmd) = sub
                            .strip_prefix("shell,v2,raw:")
                            .or_else(|| sub.strip_prefix("shell,v2:"))
                        {
                            sock.write_all(b"OKAY").await.unwrap();
                            let out = if shell_cmd.contains("pm list users") {
                                "===FG===\n0\n===USERS===\nUsers:\n\tUserInfo{0:Owner:13} running\n\tUserInfo{10:Work:30} running\n\tUserInfo{999:MultiApp:40000010} running\n"
                            } else if shell_cmd.contains("ACCESS:") {
                                "ACCESS:0:OK\nACCESS:10:OK\nACCESS:999:DENIED\n"
                            } else if shell_cmd.contains("--user 0") {
                                "===ALL_U===\npackage:/system/app/Bloat.apk=com.vendor.bloat\n\
                                 ===USER3===\n\
                                 ===INST===\npackage:com.vendor.bloat\n\
                                 ===DIS===\npackage:com.vendor.bloat\n\
                                 ===SYS===\npackage:com.vendor.bloat\n\
                                 ===LAUNCHER===\n===LEANBACK===\n"
                            } else if shell_cmd.contains("--user 10") {
                                "===ALL_U===\npackage:/system/app/Bloat.apk=com.vendor.bloat\n\
                                 ===USER3===\n\
                                 ===INST===\npackage:com.vendor.bloat\n\
                                 ===DIS===\n\
                                 ===SYS===\npackage:com.vendor.bloat\n\
                                 ===LAUNCHER===\n===LEANBACK===\n"
                            } else {
                                ""
                            };
                            send_v2(&mut sock, out).await;
                        }
                    }
                });
            }
        });

        let client = AdbClient::new(addr, None, AdbLimits::default());
        let dev = DeviceFingerprint {
            physical_serial: "SER_MP".into(),
            transport_serial: "SER_MP".into(),
            connection: AdbConnectionKind::Usb,
            manufacturer: "OPPO".into(),
            brand: "OPPO".into(),
            model: "CPH".into(),
            market_name: None,
            android_release: "14".into(),
            sdk_int: 34,
            build_display_id: "CPH".into(),
            build_fingerprint: "fp".into(),
            locale: "en-US".into(),
            rom_family: RomFamily::ColorOs,
            form_factor: DeviceFormFactor::Phone,
            capabilities: DeviceCapabilities::default(),
            battery_percent: Some(90),
            display_name: "CPH".into(),
        };

        let rep = run_multi_profile_audit(&client, &dev, 0, CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(rep.profiles.len(), 3);
        let p999 = rep.profiles.iter().find(|p| p.user_id == 999).unwrap();
        assert!(!p999.accessible);
        assert_eq!(rep.ghost_bloat_findings.len(), 1);
        assert_eq!(rep.ghost_bloat_findings[0].target_user_id, 10);
        assert_eq!(rep.ghost_bloat_findings[0].package_id, "com.vendor.bloat");
    }
}
