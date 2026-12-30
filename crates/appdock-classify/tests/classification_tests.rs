#![allow(clippy::unwrap_used, clippy::expect_used)]

use appdock_adb::AdbConnectionKind;
use appdock_android::{
    DeviceCapabilities, DeviceFingerprint, DeviceFormFactor, PackageId, RomFamily,
};
use appdock_classify::{
    ClassificationConfidence, ClassificationEngine, ClassificationSource, ClassificationTier,
    ClassifyError, ExternalUadFeed, MAX_EXTERNAL_FEED_BYTES, catalog::CleanRoomCatalog,
    catalog::load_cleanroom_tv_catalog, load_cleanroom_baseline,
};
use appdock_safety::{DynamicProtectionSnapshot, ProbeHealth};
use std::collections::BTreeSet;

fn sample_device(
    manufacturer: &str,
    brand: &str,
    rom_family: RomFamily,
    sdk_int: u32,
) -> DeviceFingerprint {
    DeviceFingerprint {
        physical_serial: "MOCKSERIAL01".into(),
        transport_serial: "MOCKSERIAL01".into(),
        display_name: "MockPhone".into(),
        connection: AdbConnectionKind::Usb,
        manufacturer: manufacturer.into(),
        brand: brand.into(),
        model: "MockPhone".into(),
        market_name: None,
        android_release: "13".into(),
        sdk_int,
        build_fingerprint: "mock/mock/mock:13/TP1A/1:user/release-keys".into(),
        build_display_id: "TP1A.1".into(),
        locale: "en-US".into(),
        rom_family,
        form_factor: DeviceFormFactor::Phone,
        capabilities: DeviceCapabilities::default(),
        battery_percent: Some(85),
    }
}

fn pkg(s: &str) -> PackageId {
    PackageId::parse(s).unwrap()
}

#[test]
fn cleanroom_baseline_loads_and_is_apache_bilingual() {
    let cat = load_cleanroom_baseline().expect("baseline catalog must load");
    assert_eq!(cat.license, "Apache-2.0");
    assert_eq!(cat.catalog_id, "appdock-cleanroom-baseline");
    assert!(
        cat.len() >= 35,
        "expected >= 35 baseline rules, got {}",
        cat.len()
    );

    let engine = ClassificationEngine::with_cleanroom_baseline().unwrap();
    let dev = sample_device("OPPO", "OPPO", RomFamily::ColorOs, 33);
    let res = engine.classify(&pkg("com.facebook.system"), &dev, None);
    assert_eq!(res.tier, ClassificationTier::Recommended);
    assert_ne!(res.summary_en, "");
    assert_ne!(res.summary_vi, "");
    assert!(!res.safety_locked);
}

#[test]
fn precedence_dynamic_protection_overrides_catalog_and_external_feed() {
    let mut engine = ClassificationEngine::with_cleanroom_baseline().unwrap();
    // External UAD-NG feed maliciously/erroneously marks active IME and active launcher as Recommended.
    let feed_json = r#"{
        "com.vng.inputmethod.labankey": {
            "list": "Oem",
            "description": "Keyboard mistakenly marked recommended",
            "removal": "Recommended"
        },
        "com.facebook.system": {
            "list": "Misc",
            "description": "Meta stub",
            "removal": "Recommended"
        }
    }"#;
    let feed = ExternalUadFeed::from_json_str(feed_json, "test-uad", true).unwrap();
    engine.set_external_feed(Some(feed));

    let dev = sample_device("OPPO", "OPPO", RomFamily::ColorOs, 33);
    let dyn_snap = DynamicProtectionSnapshot {
        user_id: 0,
        active_launcher: Some(pkg("com.facebook.system")), // even if a Recommended package were active launcher!
        all_launchers: BTreeSet::from([pkg("com.facebook.system")]),
        active_ime: Some(pkg("com.vng.inputmethod.labankey")),
        enabled_imes: BTreeSet::from([pkg("com.vng.inputmethod.labankey")]),
        active_webview: Some(pkg("com.google.android.webview")),
        valid_webviews: BTreeSet::from([pkg("com.google.android.webview")]),
        device_owner: Some(pkg("com.corp.mdm")),
        profile_owners: BTreeSet::new(),
        default_dialers: BTreeSet::new(),
        default_sms_apps: BTreeSet::new(),
        accessibility_packages: BTreeSet::new(),
        health: ProbeHealth {
            launcher_verified: true,
            ime_verified: true,
            webview_verified: true,
            device_policy_verified: true,
            ..ProbeHealth::default()
        },
        round_trips: 1,
        ..DynamicProtectionSnapshot::default()
    };

    // Active IME overridden to Unsafe + safety_locked despite UAD-NG saying Recommended.
    let ime_res = engine.classify(&pkg("com.vng.inputmethod.labankey"), &dev, Some(&dyn_snap));
    assert_eq!(ime_res.tier, ClassificationTier::Unsafe);
    assert!(ime_res.safety_locked);
    assert_eq!(ime_res.source, ClassificationSource::DynamicProtection);
    assert_eq!(ime_res.confidence, ClassificationConfidence::EnforcedSafety);

    // Active Launcher overridden to Unsafe + safety_locked despite baseline catalog saying Recommended.
    let launcher_res = engine.classify(&pkg("com.facebook.system"), &dev, Some(&dyn_snap));
    assert_eq!(launcher_res.tier, ClassificationTier::Unsafe);
    assert!(launcher_res.safety_locked);
    assert_eq!(launcher_res.source, ClassificationSource::DynamicProtection);

    // Device Owner (MDM) overridden to Unsafe + safety_locked.
    let mdm_res = engine.classify(&pkg("com.corp.mdm"), &dev, Some(&dyn_snap));
    assert_eq!(mdm_res.tier, ClassificationTier::Unsafe);
    assert!(mdm_res.safety_locked);
    assert_eq!(mdm_res.source, ClassificationSource::DynamicProtection);
}

#[test]
fn precedence_hard_blocklist_overrides_external_feed_and_catalog() {
    let mut engine = ClassificationEngine::with_cleanroom_baseline().unwrap();
    let feed_json = r#"{
        "com.android.systemui": {
            "list": "Aosp",
            "description": "Bogus recommended label for SystemUI",
            "removal": "Recommended"
        },
        "com.miui.securitycenter": {
            "list": "Oem",
            "description": "Bogus recommended label for MIUI Security Center",
            "removal": "Recommended"
        }
    }"#;
    engine.set_external_feed(Some(
        ExternalUadFeed::from_json_str(feed_json, "bogus-uad", true).unwrap(),
    ));

    let aosp_dev = sample_device("Google", "google", RomFamily::Pixel, 34);
    let sysui = engine.classify(&pkg("com.android.systemui"), &aosp_dev, None);
    assert_eq!(sysui.tier, ClassificationTier::Unsafe);
    assert!(sysui.safety_locked);
    assert_eq!(sysui.source, ClassificationSource::HardBlocklist);

    let xiaomi_dev = sample_device("Xiaomi", "Redmi", RomFamily::Miui, 33);
    let miui_sec = engine.classify(&pkg("com.miui.securitycenter"), &xiaomi_dev, None);
    assert_eq!(miui_sec.tier, ClassificationTier::Unsafe);
    assert!(miui_sec.safety_locked);
    assert_eq!(miui_sec.source, ClassificationSource::HardBlocklist);
}

#[test]
fn unknown_package_is_never_assumed_safe() {
    let engine = ClassificationEngine::with_cleanroom_baseline().unwrap();
    let dev = sample_device("OPPO", "OPPO", RomFamily::ColorOs, 33);
    let res = engine.classify(&pkg("com.unknown.mystery.service"), &dev, None);

    assert_eq!(res.tier, ClassificationTier::Unknown);
    assert_eq!(res.confidence, ClassificationConfidence::Unverified);
    assert_eq!(res.source, ClassificationSource::Uncataloged);
    assert!(!res.safety_locked);
    assert!(res.summary_en.contains("NOT assumed safe"));
    assert!(res.summary_vi.contains("KHÔNG mặc định là an toàn"));
    // Conservatism rank of Unknown must be strictly stricter than Recommended/Optional/Advanced/Expert.
    assert!(
        ClassificationTier::Unknown.conservatism_rank()
            > ClassificationTier::Expert.conservatism_rank()
    );
}

#[test]
fn oem_rom_and_sdk_contextual_rules_apply_correctly() {
    let engine = ClassificationEngine::with_cleanroom_baseline().unwrap();

    // Chrome: SDK 24..=28 overrides to Advanced (often system WebView), SDK 33 stays Optional.
    let android_8 = sample_device("Google", "google", RomFamily::GenericAosp, 26);
    let chrome_sdk26 = engine.classify(&pkg("com.android.chrome"), &android_8, None);
    assert_eq!(chrome_sdk26.tier, ClassificationTier::Advanced);
    assert!(matches!(
        chrome_sdk26.source,
        ClassificationSource::AppDockCatalog {
            matched_oem_sdk_rule: true,
            ..
        }
    ));

    let android_13 = sample_device("OPPO", "OPPO", RomFamily::ColorOs, 33);
    let chrome_sdk33 = engine.classify(&pkg("com.android.chrome"), &android_13, None);
    assert_eq!(chrome_sdk33.tier, ClassificationTier::Optional);
    assert!(matches!(
        chrome_sdk33.source,
        ClassificationSource::AppDockCatalog {
            matched_oem_sdk_rule: false,
            ..
        }
    ));

    // HeyTap Market matches OPPO + ColorOS + SDK >= 29 rule.
    let heytap = engine.classify(&pkg("com.heytap.market"), &android_13, None);
    assert_eq!(heytap.tier, ClassificationTier::Recommended);
    assert!(matches!(
        heytap.source,
        ClassificationSource::AppDockCatalog {
            matched_oem_sdk_rule: true,
            ..
        }
    ));

    // Samsung Bixby matches Samsung + OneUi + SDK >= 28 rule, not OPPO.
    let samsung = sample_device("samsung", "samsung", RomFamily::OneUi, 34);
    let bixby_samsung = engine.classify(&pkg("com.samsung.android.bixby.agent"), &samsung, None);
    assert_eq!(bixby_samsung.tier, ClassificationTier::Recommended);
    assert!(matches!(
        bixby_samsung.source,
        ClassificationSource::AppDockCatalog {
            matched_oem_sdk_rule: true,
            ..
        }
    ));

    let bixby_oppo = engine.classify(&pkg("com.samsung.android.bixby.agent"), &android_13, None);
    assert!(matches!(
        bixby_oppo.source,
        ClassificationSource::AppDockCatalog {
            matched_oem_sdk_rule: false,
            ..
        }
    ));
}

#[test]
fn external_uad_feed_enforces_license_case_sensitivity_and_conservative_tiebreak() {
    let sample_uad = r#"{
        "com.qualcomm.qti.uceShimService": {
            "list": "Qualcomm",
            "description": "CamelCase package entry",
            "removal": "Expert"
        },
        "com.qualcomm.qti.uceshimservice": {
            "list": "Qualcomm",
            "description": "lowercase package entry",
            "removal": "Advanced"
        },
        "com.google.android.youtube": {
            "list": "Google",
            "description": "More conservative rating test",
            "removal": "Expert"
        },
        "com.android.vending": {
            "list": "Google",
            "description": "Less conservative rating must not downgrade baseline Expert",
            "removal": "Recommended"
        }
    }"#;

    // Without explicit GPL-3.0 acknowledgment, import MUST fail.
    let err = ExternalUadFeed::from_json_str(sample_uad, "uad_lists.json", false).unwrap_err();
    assert!(matches!(
        err,
        ClassifyError::ExternalFeedLicenseNotAcknowledged
    ));

    // With acknowledgment, both case-distinct keys are preserved accurately.
    let feed = ExternalUadFeed::from_json_str(sample_uad, "uad_lists.json", true).unwrap();
    assert_eq!(feed.license, "GPL-3.0");
    assert_eq!(feed.len(), 4);

    let mut engine = ClassificationEngine::with_cleanroom_baseline().unwrap();
    engine.set_external_feed(Some(feed));
    let dev = sample_device("OPPO", "OPPO", RomFamily::ColorOs, 33);

    let camel = engine.classify(&pkg("com.qualcomm.qti.uceShimService"), &dev, None);
    let lower = engine.classify(&pkg("com.qualcomm.qti.uceshimservice"), &dev, None);
    assert_eq!(camel.tier, ClassificationTier::Expert);
    assert_eq!(lower.tier, ClassificationTier::Advanced);

    // Baseline says Optional for YouTube; external feed says Expert -> more conservative wins.
    let yt = engine.classify(&pkg("com.google.android.youtube"), &dev, None);
    assert_eq!(yt.tier, ClassificationTier::Expert);
    assert!(matches!(
        yt.source,
        ClassificationSource::ExternalUadNgFeed { .. }
    ));

    // Baseline says Expert for Play Store; external feed says Recommended -> baseline Expert preserved.
    let play = engine.classify(&pkg("com.android.vending"), &dev, None);
    assert_eq!(play.tier, ClassificationTier::Expert);
    assert!(matches!(
        play.source,
        ClassificationSource::AppDockCatalog { .. }
    ));
}

#[test]
fn malformed_catalogs_and_oversized_feeds_fail_cleanly() {
    // 1. Corrupt JSON
    assert!(matches!(
        CleanRoomCatalog::from_json_str("{not valid json"),
        Err(ClassifyError::MalformedJson(_))
    ));

    // 2. Unsupported schema_version
    let wrong_ver = r#"{"schema_version": 99, "catalog_id": "x", "catalog_version": "1", "license": "Apache-2.0", "rules": []}"#;
    assert!(matches!(
        CleanRoomCatalog::from_json_str(wrong_ver),
        Err(ClassifyError::ValidationFailed(_))
    ));

    // 3. Invalid PackageId (shell metacharacters)
    let bad_pkg = r#"{"schema_version": 1, "catalog_id": "x", "catalog_version": "1", "license": "Apache-2.0", "rules": [{"package_id": "com.bad;rm -rf /", "category": "a", "default_tier": "Recommended", "confidence": "High", "summary_en": "x", "summary_vi": "x"}]}"#;
    assert!(matches!(
        CleanRoomCatalog::from_json_str(bad_pkg),
        Err(ClassifyError::ValidationFailed(_))
    ));

    // 4. Empty summary_en
    let empty_sum = r#"{"schema_version": 1, "catalog_id": "x", "catalog_version": "1", "license": "Apache-2.0", "rules": [{"package_id": "com.valid.pkg", "category": "a", "default_tier": "Recommended", "confidence": "High", "summary_en": "   ", "summary_vi": "x"}]}"#;
    assert!(matches!(
        CleanRoomCatalog::from_json_str(empty_sum),
        Err(ClassifyError::ValidationFailed(_))
    ));

    // 5. External feed with only invalid entries fails validation gracefully.
    let invalid_ext = r#"{"bad;pkg": {"list": "Misc", "removal": "Recommended"}, "com.ok.pkg": {"list": "Misc", "removal": "BogusTier"}}"#;
    assert!(matches!(
        ExternalUadFeed::from_json_str(invalid_ext, "bad.json", true),
        Err(ClassifyError::ValidationFailed(_))
    ));

    // 6. External feed exceeding MAX_EXTERNAL_FEED_BYTES is rejected before JSON parsing.
    let huge = " ".repeat((MAX_EXTERNAL_FEED_BYTES as usize) + 16);
    assert!(matches!(
        ExternalUadFeed::from_json_str(&huge, "huge.json", true),
        Err(ClassifyError::FileTooLarge { .. })
    ));
}

#[test]
fn conservative_baseline_overrides_risky_uad_recommended_entries() {
    let mut engine = ClassificationEngine::with_cleanroom_baseline().unwrap();
    let feed_json = r#"{
        "com.android.vendors.bridge.softsim": {
            "list": "Oem",
            "description": "Needed for virtual SIM.",
            "removal": "Recommended"
        },
        "com.tencent.soter.soterserver": {
            "list": "Oem",
            "description": "Tencent Soter biometric auth",
            "removal": "Recommended"
        },
        "com.oplus.portrait": {
            "list": "Oem",
            "description": "AOD Canvas",
            "removal": "Recommended"
        },
        "com.coloros.sceneservice": {
            "list": "Oem",
            "description": "Breeno smart service",
            "removal": "Recommended"
        },
        "com.example.community.only": {
            "list": "Misc",
            "description": "Community only entry",
            "removal": "Recommended"
        }
    }"#;
    engine.set_external_feed(Some(
        ExternalUadFeed::from_json_str(feed_json, "uad_lists.json", true).unwrap(),
    ));

    let oppo = sample_device("OPPO", "OPPO", RomFamily::ColorOs, 33);

    // Risky OEM/feature packages are protected from being downgraded to Recommended by UAD-NG.
    let softsim = engine.classify(&pkg("com.android.vendors.bridge.softsim"), &oppo, None);
    assert_eq!(softsim.tier, ClassificationTier::Advanced);

    for pid in [
        "com.tencent.soter.soterserver",
        "com.oplus.portrait",
        "com.coloros.sceneservice",
        "com.coloros.healthcheck",
        "com.oplus.postmanservice",
        "com.oplus.eid",
    ] {
        let res = engine.classify(&pkg(pid), &oppo, None);
        assert_eq!(
            res.tier,
            ClassificationTier::Optional,
            "expected {pid} to remain Optional rather than Recommended"
        );
    }

    // Community-only entries retain Community confidence so UI can gate Safe to Clean strictly.
    let comm = engine.classify(&pkg("com.example.community.only"), &oppo, None);
    assert_eq!(comm.tier, ClassificationTier::Recommended);
    assert_eq!(comm.confidence, ClassificationConfidence::Community);
    assert!(matches!(
        comm.source,
        ClassificationSource::ExternalUadNgFeed { .. }
    ));
}

#[test]
fn tv_catalog_is_apache_cleanroom_conservative_and_locks_tv_core_packages() {
    let tv_cat = load_cleanroom_tv_catalog().expect("TV catalog must load");
    assert_eq!(tv_cat.license, "Apache-2.0");
    assert!(tv_cat.len() >= 30);

    let engine = ClassificationEngine::with_cleanroom_baseline().unwrap();
    let mut gtv = sample_device("Sony", "Sony", RomFamily::GenericAosp, 31);
    gtv.form_factor = DeviceFormFactor::GoogleTv;
    gtv.capabilities.has_leanback = true;

    // Hard-blocked TV core services MUST be safety_locked & Unsafe on TV
    for core_tv in [
        "com.android.tv.settings",
        "com.android.bluetooth",
        "com.android.providers.tv",
        "com.google.android.gms",
        "com.google.android.tv.remote.service",
    ] {
        let res = engine.classify(&pkg(core_tv), &gtv, None);
        assert!(res.safety_locked, "{core_tv} must be safety_locked on TV");
        assert_eq!(res.tier, ClassificationTier::Unsafe);
    }

    // OEM launchers, PatchWall, HDMI, remote & core services MUST NEVER be Recommended
    for guarded in [
        "com.mitv.tvhome",
        "com.sony.dtv.tvx",
        "com.sony.dtv.braviasyncservice",
        "com.sony.dtv.rcsettings",
        "com.tcl.tv",
        "com.nvidia.shield.remote.server",
        "org.droidtv.playtv",
        "com.droidlogic.tvinput",
    ] {
        let res = engine.classify(&pkg(guarded), &gtv, None);
        assert_ne!(
            res.tier,
            ClassificationTier::Recommended,
            "{guarded} must never be marked Recommended"
        );
        assert_ne!(
            res.tier,
            ClassificationTier::Optional,
            "{guarded} must never be marked Optional"
        );
    }

    // Preloaded streaming apps are Optional (never blindly Recommended)
    let netflix = engine.classify(&pkg("com.netflix.ninja"), &gtv, None);
    assert_eq!(netflix.tier, ClassificationTier::Optional);

    // Verified retail demo & telemetry are Recommended
    let demo = engine.classify(&pkg("com.sony.dtv.demomode"), &gtv, None);
    assert_eq!(demo.tier, ClassificationTier::Recommended);
    let nv_fb = engine.classify(&pkg("com.nvidia.feedback"), &gtv, None);
    assert_eq!(nv_fb.tier, ClassificationTier::Recommended);

    // Unknown TV package stays Unknown (never treated as safe)
    let unk = engine.classify(&pkg("com.unknown.tvbox.mysteryservice"), &gtv, None);
    assert_eq!(unk.tier, ClassificationTier::Unknown);
}
