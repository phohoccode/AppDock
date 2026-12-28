//! Strictly READ-ONLY live verification of `probe_dynamic_protections` on a real Android device.
//! Performs ZERO package mutations.

use appdock_adb::{AdbClient, AdbDeviceState};
use appdock_android::{discover_users, probe_device_fingerprint};
use appdock_safety::probe_dynamic_protections;
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = AdbClient::default();
    let server = client.ensure_server_ready().await?;
    println!(
        "ADB Server: {} | protocol={} | ownership={:?}",
        server.addr, server.protocol_version, server.ownership
    );

    let entries = client.list_devices().await?;
    let cancel = CancellationToken::new();

    for entry in entries.iter().filter(|e| e.state == AdbDeviceState::Device) {
        let fp = probe_device_fingerprint(&client, entry, cancel.clone()).await?;
        let users =
            discover_users(&client, &fp.transport_serial, fp.sdk_int, cancel.clone()).await?;
        let Some(user) = users.preferred_user() else {
            continue;
        };

        let dyn_snap = probe_dynamic_protections(
            &client,
            &fp.transport_serial,
            user.id,
            fp.sdk_int,
            cancel.clone(),
        )
        .await?;

        println!(
            "\nDynamic Protection Probe on {} (User {} '{}', {} round-trip):",
            fp.display_name, user.id, user.name, dyn_snap.round_trips
        );
        println!(
            "  all_mandatory_verified={} (launcher={} ime={} webview={} devpolicy={})",
            dyn_snap.health.all_mandatory_verified(),
            dyn_snap.health.launcher_verified,
            dyn_snap.health.ime_verified,
            dyn_snap.health.webview_verified,
            dyn_snap.health.device_policy_verified
        );
        println!(
            "  active_launcher={:?} (total={})",
            dyn_snap.active_launcher,
            dyn_snap.all_launchers.len()
        );
        println!(
            "  active_ime={:?} (enabled={})",
            dyn_snap.active_ime,
            dyn_snap.enabled_imes.len()
        );
        println!(
            "  active_webview={:?} (valid={})",
            dyn_snap.active_webview,
            dyn_snap.valid_webviews.len()
        );
        println!(
            "  device_owner={:?} | profile_owners={:?}",
            dyn_snap.device_owner, dyn_snap.profile_owners
        );
        println!(
            "  default_dialers={:?} | default_sms={:?}",
            dyn_snap.default_dialers, dyn_snap.default_sms_apps
        );
        println!(
            "  accessibility_packages={:?}",
            dyn_snap.accessibility_packages
        );
        if !dyn_snap.health.notes.is_empty() {
            println!("  probe_notes={:?}", dyn_snap.health.notes);
        }
    }

    Ok(())
}
