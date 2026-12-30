#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::assert_is_empty
)]

//! Phase 5 verification suite for Safe Catalog Updater, Ed25519 verification,
//! external UAD-NG isolation, rollback, last-known-good offline recovery, conflict tracking,
//! and 10,000-rule / 2,000-package scale benchmarks.

use appdock_adb::AdbConnectionKind;
use appdock_android::{DeviceFingerprint, PackageId, RomFamily};
use appdock_classify::{
    CatalogManager, CatalogSourceOrigin, ClassificationEngine, ClassificationTier, ClassifyError,
    ExternalUadFeed, MAX_EXTERNAL_FEED_BYTES, OFFICIAL_UAD_NG_REPO_URL, SignatureStatus,
    SignedAppDockCatalogEnvelope, sha256_hex,
};
use appdock_safety::{DynamicProtectionSnapshot, ProbeHealth};
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::time::Instant;
use tempfile::TempDir;

fn sample_device(mfr: &str, rom: RomFamily, sdk: u32) -> DeviceFingerprint {
    DeviceFingerprint {
        transport_serial: "MOCK01".into(),
        physical_serial: "MOCK01".into(),
        display_name: format!("{mfr} Mock"),
        manufacturer: mfr.into(),
        brand: mfr.into(),
        model: "Mock".into(),
        market_name: None,
        android_release: "13".into(),
        sdk_int: sdk,
        build_fingerprint: "mock/mock/mock:13/TP1A/1:user/release-keys".into(),
        build_display_id: "TP1A".into(),
        locale: "en-US".into(),
        rom_family: rom,
        form_factor: appdock_android::DeviceFormFactor::Phone,
        capabilities: appdock_android::DeviceCapabilities::default(),
        battery_percent: Some(90),
        connection: AdbConnectionKind::Usb,
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}

fn sign_appdock_payload(
    keypair: &Ed25519KeyPair,
    version: &str,
    payload_json: &str,
) -> SignedAppDockCatalogEnvelope {
    let sig = keypair.sign(payload_json.as_bytes());
    SignedAppDockCatalogEnvelope {
        schema_version: 1,
        catalog_version: version.into(),
        payload_sha256: sha256_hex(payload_json.as_bytes()),
        ed25519_signature_hex: hex_encode(sig.as_ref()),
        payload_json: payload_json.into(),
    }
}

fn sample_cleanroom_json(version: &str, pkg: &str, tier: &str, license: &str) -> String {
    format!(
        r#"{{
  "schema_version": 1,
  "catalog_id": "appdock-cleanroom-baseline",
  "catalog_version": "{version}",
  "license": "{license}",
  "rules": [
    {{
      "package_id": "{pkg}",
      "category": "test",
      "default_tier": "{tier}",
      "confidence": "Verified",
      "summary_en": "Test clean-room rule {version}",
      "summary_vi": "Luật kiểm thử {version}",
      "impact_en": "Test impact",
      "impact_vi": "Ảnh hưởng kiểm thử",
      "dependencies": [],
      "needed_by": [],
      "conditions": []
    }}
  ]
}}"#
    )
}

#[test]
fn signed_appdock_catalog_verifies_ed25519_checksum_rollback_and_offline_fallback() {
    let dir = TempDir::new().unwrap();
    let rng = SystemRandom::new();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
    let kp = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
    let pub_key: [u8; 32] = kp.public_key().as_ref().try_into().unwrap();

    let mut mgr = CatalogManager::open(dir.path().to_path_buf()).unwrap();

    // 1. Install valid Ed25519-signed v2026.12.2
    let p_v2 = sample_cleanroom_json("2026.12.2", "com.cleanroom.v2", "Recommended", "Apache-2.0");
    let env_v2 = sign_appdock_payload(&kp, "2026.12.2", &p_v2);
    let info_v2 = mgr
        .install_signed_appdock_catalog(
            &env_v2,
            &pub_key,
            CatalogSourceOrigin::LocalImport,
            "https://github.com/phohoccode/appdock",
        )
        .unwrap();
    assert_eq!(info_v2.version, "2026.12.2");
    assert!(matches!(
        info_v2.signature_status,
        SignatureStatus::VerifiedEd25519 { .. }
    ));

    // 2. Tamper 1 byte in payload with matching SHA-256 -> Ed25519 MUST REJECT & keep v2!
    let mut tampered = env_v2.clone();
    tampered.payload_json = tampered.payload_json.replace("Recommended", "Optional");
    tampered.payload_sha256 = sha256_hex(tampered.payload_json.as_bytes());
    assert!(matches!(
        mgr.install_signed_appdock_catalog(
            &tampered,
            &pub_key,
            CatalogSourceOrigin::LocalImport,
            "https://example.invalid"
        ),
        Err(ClassifyError::InvalidSignature(_))
    ));
    assert_eq!(mgr.build_engine().baseline_version(), "2026.12.2");

    // 3. Mismatched SHA-256 -> MUST REJECT!
    let mut bad_sha = env_v2.clone();
    bad_sha.payload_sha256 = "0".repeat(64);
    assert!(matches!(
        mgr.install_signed_appdock_catalog(
            &bad_sha,
            &pub_key,
            CatalogSourceOrigin::LocalImport,
            "https://example.invalid"
        ),
        Err(ClassifyError::ChecksumMismatch { .. })
    ));

    // 4. Non-Apache-2.0 license in AppDock Clean-Room slot -> MUST REJECT!
    let gpl_cleanroom =
        sample_cleanroom_json("2026.12.9", "com.cleanroom.bad", "Recommended", "GPL-3.0");
    let env_gpl = sign_appdock_payload(&kp, "2026.12.9", &gpl_cleanroom);
    assert!(matches!(
        mgr.install_signed_appdock_catalog(
            &env_gpl,
            &pub_key,
            CatalogSourceOrigin::LocalImport,
            "https://example.invalid"
        ),
        Err(ClassifyError::ValidationFailed(_))
    ));

    // 5. Install v2026.12.3 -> previous v2026.12.2 preserved for rollback.
    let p_v3 = sample_cleanroom_json("2026.12.3", "com.cleanroom.v3", "Optional", "Apache-2.0");
    let env_v3 = sign_appdock_payload(&kp, "2026.12.3", &p_v3);
    let info_v3 = mgr
        .install_signed_appdock_catalog(
            &env_v3,
            &pub_key,
            CatalogSourceOrigin::LocalImport,
            "https://github.com/phohoccode/appdock",
        )
        .unwrap();
    assert!(info_v3.has_rollback);
    assert_eq!(info_v3.previous_version.as_deref(), Some("2026.12.2"));

    // 6. Simulate corrupted/interrupted `current.json` -> reopen auto-recovers last-known-good v2!
    let cur_file = dir.path().join("appdock").join("current.json");
    std::fs::write(&cur_file, b"{truncated_write_crash").unwrap();
    let mut recovered = CatalogManager::open(dir.path().to_path_buf()).unwrap();
    assert_eq!(recovered.build_engine().baseline_version(), "2026.12.2");

    // 7. Roll back past cached v2 to embedded Apache-2.0 baseline!
    let rolled_embedded = recovered.rollback_appdock_catalog().unwrap();
    assert_eq!(
        rolled_embedded.source_origin,
        CatalogSourceOrigin::EmbeddedBaseline
    );
    assert!(recovered.build_engine().baseline_len() >= 50);
}

#[test]
fn external_uad_isolation_consent_rollback_toggle_and_conflict_tracking() {
    let dir = TempDir::new().unwrap();
    let mut mgr = CatalogManager::open(dir.path().to_path_buf()).unwrap();

    // 1. Reject download without explicit consent or insecure HTTP URL.
    assert!(matches!(
        mgr.download_external_uad_https("https://example.com/uad_lists.json", false),
        Err(ClassifyError::DownloadConsentRequired)
    ));
    assert!(matches!(
        mgr.download_external_uad_https("http://insecure.example.com/uad_lists.json", true),
        Err(ClassifyError::InsecureUrl(_))
    ));

    // 2. Reject oversized payload (> 8 MiB).
    let oversized = vec![b' '; (MAX_EXTERNAL_FEED_BYTES as usize) + 32];
    assert!(matches!(
        mgr.install_external_uad_bytes(
            &oversized,
            "huge",
            CatalogSourceOrigin::LocalImport,
            OFFICIAL_UAD_NG_REPO_URL,
            None,
            SignatureStatus::LocalUnverified,
            true
        ),
        Err(ClassifyError::FileTooLarge { .. })
    ));

    // 3. Install external UAD-NG v1 (explicitly marked NotProvidedByUpstream — NOT Ed25519!).
    let uad_v1 = br#"{
        "com.oem.uad.only": {
            "list": "Oem",
            "description": "External UAD v1 entry",
            "removal": "Recommended"
        },
        "com.android.systemui": {
            "list": "Aosp",
            "description": "Erroneous recommended tag for SystemUI",
            "removal": "Recommended"
        },
        "com.google.android.youtube": {
            "list": "Google",
            "description": "More conservative rating in UAD",
            "removal": "Expert"
        }
    }"#;
    let info1 = mgr
        .install_external_uad_bytes(
            uad_v1,
            "v1",
            CatalogSourceOrigin::HttpsDownload,
            OFFICIAL_UAD_NG_REPO_URL,
            Some(&sha256_hex(uad_v1)),
            SignatureStatus::NotProvidedByUpstream,
            true,
        )
        .unwrap();
    assert_eq!(info1.license, "GPL-3.0");
    assert_eq!(
        info1.signature_status,
        SignatureStatus::NotProvidedByUpstream
    );

    // Verify strict directory isolation: external data lives under `external/uad-ng/`,
    // NEVER inside `appdock/`!
    assert!(
        dir.path()
            .join("external")
            .join("uad-ng")
            .join("current.json")
            .exists()
    );
    assert!(!dir.path().join("appdock").join("current.json").exists());

    // Verify conflicts & Safety Engine precedence.
    let dev = sample_device("OPPO", RomFamily::ColorOs, 33);
    let dyn_snap = DynamicProtectionSnapshot {
        user_id: 0,
        active_launcher: Some(PackageId::parse("com.oem.uad.only").unwrap()),
        all_launchers: BTreeSet::from([PackageId::parse("com.oem.uad.only").unwrap()]),
        active_ime: Some(PackageId::parse("com.vng.inputmethod.labankey").unwrap()),
        enabled_imes: BTreeSet::from([PackageId::parse("com.vng.inputmethod.labankey").unwrap()]),
        active_webview: Some(PackageId::parse("com.google.android.webview").unwrap()),
        valid_webviews: BTreeSet::from([PackageId::parse("com.google.android.webview").unwrap()]),
        health: ProbeHealth {
            launcher_verified: true,
            ime_verified: true,
            webview_verified: true,
            device_policy_verified: true,
            ..ProbeHealth::default()
        },
        ..DynamicProtectionSnapshot::default()
    };

    let engine = mgr.build_engine();
    // Hard Blocklist beats External UAD-NG and records conflict!
    let sysui = engine.classify(
        &PackageId::parse("com.android.systemui").unwrap(),
        &dev,
        Some(&dyn_snap),
    );
    assert_eq!(sysui.tier, ClassificationTier::Unsafe);
    assert!(sysui.safety_locked);
    assert_eq!(sysui.conflicts.len(), 1);
    assert_eq!(
        sysui.conflicts[0].overridden_tier,
        ClassificationTier::Recommended
    );

    // Dynamic Protection beats External UAD-NG and records conflict!
    let dyn_launcher = engine.classify(
        &PackageId::parse("com.oem.uad.only").unwrap(),
        &dev,
        Some(&dyn_snap),
    );
    assert_eq!(dyn_launcher.tier, ClassificationTier::Unsafe);
    assert!(dyn_launcher.safety_locked);
    assert_eq!(dyn_launcher.conflicts.len(), 1);

    // Conservative tie-break (External Expert vs Clean-Room Optional for YouTube) records conflict!
    let yt = engine.classify(
        &PackageId::parse("com.google.android.youtube").unwrap(),
        &dev,
        Some(&dyn_snap),
    );
    assert_eq!(yt.tier, ClassificationTier::Expert);
    assert_eq!(yt.conflicts.len(), 1);

    // 4. Disable external catalog without deleting it -> `com.oem.uad.only` falls back to Unknown (without dyn_snap).
    mgr.set_external_enabled(false).unwrap();
    let disabled_eng = mgr.build_engine();
    assert_eq!(
        disabled_eng
            .classify(&PackageId::parse("com.oem.uad.only").unwrap(), &dev, None)
            .tier,
        ClassificationTier::Unknown
    );
    mgr.set_external_enabled(true).unwrap();

    // 5. Install v2 -> rollback to v1!
    let uad_v2 = br#"{
        "com.oem.uad.v2only": {
            "list": "Oem",
            "description": "External UAD v2 entry",
            "removal": "Advanced"
        }
    }"#;
    let info2 = mgr
        .install_external_uad_bytes(
            uad_v2,
            "v2",
            CatalogSourceOrigin::LocalImport,
            OFFICIAL_UAD_NG_REPO_URL,
            None,
            SignatureStatus::LocalUnverified,
            true,
        )
        .unwrap();
    assert!(info2.has_rollback);
    assert_eq!(info2.previous_version.as_deref(), Some("v1"));

    let rolled = mgr.rollback_external_uad().unwrap();
    assert_eq!(rolled.version, "v1");
    assert_eq!(
        mgr.build_engine()
            .classify(&PackageId::parse("com.oem.uad.only").unwrap(), &dev, None)
            .tier,
        ClassificationTier::Recommended
    );
}

#[test]
fn scale_benchmark_10000_rules_and_2000_packages() {
    // Generate a realistic 10,000-entry synthetic external catalog JSON.
    let mut json = String::with_capacity(10_000 * 140);
    json.push('{');
    let tiers = ["Recommended", "Advanced", "Expert", "Unsafe"];
    for i in 0..10_000usize {
        if i > 0 {
            json.push(',');
        }
        let _ = write!(
            json,
            "\"com.synth.vendor{}.pkg{:05}\":{{\"list\":\"Oem\",\"description\":\"Synthetic community rule #{i}\",\"removal\":\"{}\"}}",
            i % 25,
            i,
            tiers[i % tiers.len()]
        );
    }
    json.push('}');

    let t_parse = Instant::now();
    let feed = ExternalUadFeed::from_json_str(&json, "bench-10k", true).unwrap();
    let parse_ms = t_parse.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(feed.len(), 10_000);

    let mut engine = ClassificationEngine::with_cleanroom_baseline().unwrap();
    engine.set_external_feed(Some(feed));

    let dev = sample_device("OPPO", RomFamily::ColorOs, 33);
    let pkgs: Vec<PackageId> = (0..2_000usize)
        .map(|i| {
            if i % 4 == 0 {
                PackageId::parse(&format!("com.unknown.unlisted.app{i:04}")).unwrap()
            } else {
                PackageId::parse(&format!("com.synth.vendor{}.pkg{:05}", i % 25, i)).unwrap()
            }
        })
        .collect();

    let t_cls = Instant::now();
    let results: Vec<_> = pkgs
        .iter()
        .map(|p| engine.classify(p, &dev, None))
        .collect();
    let classify_ms = t_cls.elapsed().as_secs_f64() * 1000.0;

    let t_cov = Instant::now();
    let cov = ClassificationEngine::summarize_coverage(&results, dev.rom_family);
    let cov_us = t_cov.elapsed().as_micros();

    eprintln!(
        "[SCALE BENCH] 10,000-rule parse={parse_ms:.2}ms | 2,000-pkg classify={classify_ms:.2}ms | coverage_summary={cov_us}us | classified={}/{}",
        cov.classified_packages, cov.total_packages
    );
    assert_eq!(cov.total_packages, 2_000);
    assert_eq!(cov.unknown_packages, 500);
    assert_eq!(cov.classified_packages, 1_500);
    // Even in debug builds, 2,000-pkg classification against 10,000 rules must stay fast (< 100ms).
    assert!(
        classify_ms < 100.0,
        "2,000-pkg classification took too long: {classify_ms:.2}ms"
    );
}
