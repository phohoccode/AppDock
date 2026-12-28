//! Strictly read-only live-device classification coverage probe.
//! Does NOT execute any package mutation or restart ADB Server.

use appdock_adb::{AdbClient, AdbDeviceState};
use appdock_android::{
    deduplicate_devices, discover_users, probe_device_fingerprint, scan_packages_for_user,
};
use appdock_classify::{ClassificationEngine, ClassificationSource, ClassificationTier};
use appdock_safety::probe_dynamic_protections;
use std::collections::BTreeMap;
use std::time::Instant;
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = AdbClient::default();
    let srv = client.ensure_server_ready().await?;
    println!(
        "ADB Server: {} (v{}, ownership={:?})",
        srv.addr, srv.protocol_version, srv.ownership
    );

    let entries = client.list_devices().await?;
    let mut probed = Vec::new();
    for entry in entries.iter().filter(|e| e.state == AdbDeviceState::Device) {
        probed.push(probe_device_fingerprint(&client, entry, CancellationToken::new()).await?);
    }
    let logical = deduplicate_devices(probed);
    let Some(dev) = logical.first() else {
        println!("No online Android device detected.");
        return Ok(());
    };

    let fp = &dev.primary;
    println!(
        "Device: {} | ROM: {:?} | Android {} (SDK {}) | Serial: {} | Transport: {}",
        fp.display_name,
        fp.rom_family,
        fp.android_release,
        fp.sdk_int,
        fp.physical_serial,
        fp.transport_serial
    );

    let users = discover_users(
        &client,
        &fp.transport_serial,
        fp.sdk_int,
        CancellationToken::new(),
    )
    .await?;
    let uid = users.preferred_user().map_or(0, |u| u.id);

    let t_scan = Instant::now();
    let scan = scan_packages_for_user(
        &client,
        &fp.transport_serial,
        uid,
        fp.sdk_int,
        false,
        CancellationToken::new(),
    )
    .await?;
    let scan_ms = t_scan.elapsed().as_millis();

    let t_dyn = Instant::now();
    let dyn_snap = probe_dynamic_protections(
        &client,
        &fp.transport_serial,
        uid,
        fp.sdk_int,
        CancellationToken::new(),
    )
    .await?;
    let dyn_ms = t_dyn.elapsed().as_millis();

    let engine = ClassificationEngine::with_cleanroom_baseline()?;
    let t_cls = Instant::now();
    let mut by_tier: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut by_source: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut safety_locked_count = 0usize;
    let mut catalog_matched_count = 0usize;
    let mut oem_rule_matched_count = 0usize;
    let mut oem_pkg_total = 0usize;
    let mut oem_pkg_classified = 0usize;
    let mut samples: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();

    for pkg in &scan.packages {
        let pid_str = pkg.package_id.as_str();
        let is_oem_pkg = pid_str.starts_with("com.oppo.")
            || pid_str.starts_with("com.oplus.")
            || pid_str.starts_with("com.coloros.")
            || pid_str.starts_with("com.heytap.")
            || pid_str.starts_with("com.nearme.")
            || pid_str.starts_with("com.oneplus.")
            || pid_str == "oplus";
        if is_oem_pkg {
            oem_pkg_total += 1;
        }

        let res = engine.classify(&pkg.package_id, fp, Some(&dyn_snap));
        *by_tier.entry(res.tier.as_en()).or_insert(0) += 1;
        if is_oem_pkg && res.tier != ClassificationTier::Unknown {
            oem_pkg_classified += 1;
        }

        let src_key = match res.source {
            ClassificationSource::DynamicProtection => "DynamicProtection",
            ClassificationSource::HardBlocklist => "HardBlocklist",
            ClassificationSource::AppDockCatalog {
                matched_oem_sdk_rule: true,
                ..
            } => {
                catalog_matched_count += 1;
                oem_rule_matched_count += 1;
                "AppDockCatalog(OEM/SDK)"
            }
            ClassificationSource::AppDockCatalog {
                matched_oem_sdk_rule: false,
                ..
            } => {
                catalog_matched_count += 1;
                "AppDockCatalog(Default)"
            }
            ClassificationSource::ExternalUadNgFeed { .. } => "ExternalUadNgFeed",
            ClassificationSource::Uncataloged => "Uncataloged",
        };
        *by_source.entry(src_key).or_insert(0) += 1;
        if res.safety_locked {
            safety_locked_count += 1;
        }
        let list = samples.entry(res.tier.as_en()).or_default();
        if list.len() < 5 {
            list.push(format!("{} [{}]", pid_str, res.source.label_en()));
        }
    }
    let cls_us = t_cls.elapsed().as_micros();

    let total = scan.packages.len();
    let unknown = *by_tier
        .get(ClassificationTier::Unknown.as_en())
        .unwrap_or(&0);
    let classified = total - unknown;
    println!(
        "User {uid}: total={total}, scan={scan_ms}ms ({} RT), dyn_probe={dyn_ms}ms (all_verified={}), classify={cls_us}us ({:.2}ms)",
        scan.round_trips,
        dyn_snap.health.all_mandatory_verified(),
        cls_us as f64 / 1000.0
    );
    println!(
        "Baseline catalog rules: {} (v{}) | Overall Classified: {classified}/{total} ({:.1}%) | Safety-locked: {safety_locked_count}",
        engine.baseline_len(),
        engine.baseline_version(),
        (classified as f64 / total.max(1) as f64) * 100.0
    );
    println!(
        "Catalog match rate: {catalog_matched_count}/{total} ({:.1}%) | OEM/SDK conditional rule matches: {oem_rule_matched_count}",
        (catalog_matched_count as f64 / total.max(1) as f64) * 100.0
    );
    println!(
        "OEM-specific package match rate (oppo/oplus/coloros/heytap/nearme): {oem_pkg_classified}/{oem_pkg_total} ({:.1}%)",
        (oem_pkg_classified as f64 / oem_pkg_total.max(1) as f64) * 100.0
    );
    println!("By Tier: {by_tier:?}");
    println!("By Source: {by_source:?}");
    for (tier, items) in &samples {
        println!("  Samples [{tier}]: {}", items.join(" ; "));
    }
    Ok(())
}
