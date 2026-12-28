//! Read-only diagnostic probe for verifying Phase 1 against real connected Android devices.
//!
//! Performs ZERO mutations on the device:
//! - Connects to existing ADB server (never kills/restarts it)
//! - Verifies `host:track-devices-l` push stream + cancellation
//! - Fingerprints devices & deduplicates physical serials
//! - Discovers multi-user profiles & scans every accessible running user (including non-0 users)
//! - Measures fast scan + sized scan wall-clock latency & round-trip counts
//! - Inspects a sample package via `dumpsys package` + `pm path`
//! - Verifies pure-Rust `sync:STAT`/`STA2` + `sync:RECV` (pulling a small read-only APK to host temp)

use appdock_adb::{AdbClient, AdbDeviceState};
use appdock_android::{
    deduplicate_devices, discover_users, inspect_package_details, probe_device_fingerprint,
    scan_packages_for_user,
};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = AdbClient::default();
    let server = client.ensure_server_ready().await?;
    println!(
        "ADB Server: {} | protocol={} | ownership={:?} | binary={:?}",
        server.addr, server.protocol_version, server.ownership, server.binary_path
    );

    // 1. Verify push-based `host:track-devices-l` stream + clean cancellation.
    let track_cancel = CancellationToken::new();
    let mut track_rx = client.track_devices(track_cancel.clone()).await?;
    let tracked = tokio::time::timeout(Duration::from_secs(3), track_rx.recv())
        .await?
        .ok_or("track-devices-l closed unexpectedly")??;
    track_cancel.cancel();
    println!(
        "track-devices-l initial snapshot: {} device(s)",
        tracked.len()
    );

    let entries = client.list_devices().await?;
    println!("Raw ADB entries: {}", entries.len());
    for e in &entries {
        println!(
            "  - serial={} state={:?} conn={:?} model={:?} transport_id={:?}",
            e.serial, e.state, e.connection, e.model, e.transport_id
        );
    }

    let cancel = CancellationToken::new();
    let mut probed = Vec::new();
    for entry in entries.iter().filter(|e| e.state == AdbDeviceState::Device) {
        let features = client.device_features(&entry.serial).await?;
        let fp = probe_device_fingerprint(&client, entry, cancel.clone()).await?;
        println!(
            "\nDevice Fingerprint:\n  display={} | mfr={} | brand={} | model={}\n  physical_serial={} | transport={} | sdk={} (Android {}) | rom={:?} | locale={} | battery={:?}%\n  features: shell_v2={} stat_v2={} sendrecv_v2={} abb_exec={}",
            fp.display_name,
            fp.manufacturer,
            fp.brand,
            fp.model,
            fp.physical_serial,
            fp.transport_serial,
            fp.sdk_int,
            fp.android_release,
            fp.rom_family,
            fp.locale,
            fp.battery_percent,
            features.shell_v2,
            features.stat_v2,
            features.sendrecv_v2,
            features.abb_exec
        );
        probed.push(fp);
    }

    let logical = deduplicate_devices(probed);
    println!("\nDeduplicated physical devices: {}", logical.len());

    for dev in &logical {
        let serial = &dev.primary.transport_serial;
        let users = discover_users(&client, serial, dev.primary.sdk_int, cancel.clone()).await?;
        println!(
            "\nUsers (foreground={:?}, round_trips={}):",
            users.current_foreground_user_id, users.round_trips
        );
        for u in &users.users {
            println!(
                "  - User {} '{}' | kind={:?} | running={} | accessible={} | flags=0x{:x}",
                u.id, u.name, u.profile_kind, u.running, u.accessible, u.flags
            );
        }

        // Scan every accessible & running user (proving non-0 multi-user scanning works live).
        for user in users.users.iter().filter(|u| u.accessible && u.running) {
            let scan_fast = scan_packages_for_user(
                &client,
                serial,
                user.id,
                dev.primary.sdk_int,
                false,
                cancel.clone(),
            )
            .await?;
            println!(
                "\nFast Package Scan (User {} '{}', {} ms, {} round-trip(s)):",
                user.id, user.name, scan_fast.elapsed_ms, scan_fast.round_trips
            );
            println!(
                "  total={} | user={} | system={} | updated_system={} | enabled={} | disabled={} | uninstalled_for_user={}",
                scan_fast.counts.total,
                scan_fast.counts.user,
                scan_fast.counts.system,
                scan_fast.counts.updated_system,
                scan_fast.counts.enabled,
                scan_fast.counts.disabled,
                scan_fast.counts.uninstalled_for_user
            );
            if !scan_fast.warnings.is_empty() {
                println!("  warnings: {:?}", scan_fast.warnings);
            }

            // Full sized scan + deep dumpsys + read-only sync:STAT/RECV on the primary user.
            if Some(user.id) == users.preferred_user().map(|u| u.id) {
                let scan_sized = scan_packages_for_user(
                    &client,
                    serial,
                    user.id,
                    dev.primary.sdk_int,
                    true,
                    cancel.clone(),
                )
                .await?;
                let sized_count = scan_sized
                    .packages
                    .iter()
                    .filter(|p| p.apk_size_bytes.is_some())
                    .count();
                println!(
                    "Sized Package Scan (User {}, {} ms, {} round-trip(s), sized={}/{}):",
                    user.id,
                    scan_sized.elapsed_ms,
                    scan_sized.round_trips,
                    sized_count,
                    scan_sized.packages.len()
                );

                // Pick the smallest non-empty User APK (readable by shell UID 2000; some
                // `/system_ext/overlay` APKs are SELinux-restricted) for a fast read-only
                // `sync:STAT` + `sync:RECV` verification.
                if let Some(smallest) = scan_sized
                    .packages
                    .iter()
                    .filter(|p| {
                        p.origin == appdock_android::PackageOrigin::User
                            && p.apk_size_bytes
                                .is_some_and(|s| s > 0 && s < 25 * 1024 * 1024)
                    })
                    .min_by_key(|p| p.apk_size_bytes.unwrap_or(u64::MAX))
                {
                    let stat = client.sync_stat(serial, &smallest.base_apk_path).await?;
                    let tmp = std::env::temp_dir()
                        .join(format!("appdock-probe-{}.apk", std::process::id()));
                    let recv_bytes = client
                        .sync_recv_file_with_progress(
                            serial,
                            &smallest.base_apk_path,
                            &tmp,
                            cancel.clone(),
                            |_| {},
                        )
                        .await?;
                    let header = std::fs::read(&tmp).is_ok_and(|b| b.starts_with(b"PK\x03\x04"));
                    let _ = std::fs::remove_file(&tmp);
                    println!(
                        "Read-Only sync:STAT + sync:RECV ({}): stat={:?} bytes | recv={} bytes | valid_zip_magic={}",
                        smallest.package_id,
                        stat.map(|s| s.size),
                        recv_bytes,
                        header
                    );

                    let details = inspect_package_details(
                        &client,
                        serial,
                        &smallest.package_id,
                        user.id,
                        dev.primary.sdk_int,
                        cancel.clone(),
                    )
                    .await?;
                    println!(
                        "Sample Package Inspection ({}): version={:?} ({:?}) | minSdk={:?} targetSdk={:?} | splits={} | total_apk_bytes={:?} | granted_perms={} | paths_hash={}...",
                        details.package_id,
                        details.version_name,
                        details.version_code,
                        details.min_sdk,
                        details.target_sdk,
                        details.apk_paths.len(),
                        details.total_apk_size_bytes,
                        details.granted_permissions.len(),
                        &details.apk_paths_hash[..16]
                    );
                }
            }
        }
    }

    Ok(())
}
