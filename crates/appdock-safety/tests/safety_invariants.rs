#![allow(clippy::unwrap_used, clippy::expect_used)]

use appdock_adb::AdbConnectionKind;
use appdock_android::{
    DeviceFingerprint, PackageId, PackageInstallState, PackageOrigin, RomFamily, ScannedPackage,
};
use appdock_safety::{
    BlockReason, DynamicProtectionSnapshot, OperationTarget, PackageAction, PlanItemRequest,
    PlanRequest, ProbeHealth, Reversibility, SafetyEngine, SafetyError, SafetyMode, SafetyWarning,
    UserAcknowledgments, parse_dynamic_protection_probe,
};
use jiff::Timestamp;
use std::collections::BTreeSet;

fn sample_device(rom: RomFamily) -> DeviceFingerprint {
    DeviceFingerprint {
        transport_serial: "SER_MOCK".into(),
        physical_serial: "HW_SER_001".into(),
        display_name: "Test Phone".into(),
        manufacturer: "TestMfr".into(),
        brand: "TestMfr".into(),
        model: "T1".into(),
        market_name: None,
        android_release: "14".into(),
        sdk_int: 34,
        build_fingerprint: "test/fp:14".into(),
        build_display_id: "UP1A".into(),
        locale: "vi-VN".into(),
        rom_family: rom,
        battery_percent: Some(90),
        connection: AdbConnectionKind::Usb,
    }
}

fn target(user_id: u32) -> OperationTarget {
    OperationTarget {
        physical_serial: "HW_SER_001".into(),
        transport_serial: "SER_MOCK".into(),
        session_generation: 1,
        user_id,
    }
}

fn pkg(id: &str, origin: PackageOrigin, state: PackageInstallState) -> ScannedPackage {
    let base = match origin {
        PackageOrigin::User | PackageOrigin::UpdatedSystem => {
            format!("/data/app/{id}/base.apk")
        }
        PackageOrigin::System => format!("/system/app/{id}/base.apk"),
    };
    ScannedPackage {
        package_id: PackageId::parse(id).unwrap(),
        origin,
        state,
        base_apk_path: base,
        apk_size_bytes: Some(1024),
        has_launcher: false,
    }
}

fn healthy_dynamic(user_id: u32) -> DynamicProtectionSnapshot {
    let launcher1 = PackageId::parse("com.oem.launcher").unwrap();
    let launcher2 = PackageId::parse("com.alt.launcher").unwrap();
    let ime1 = PackageId::parse("com.google.ime").unwrap();
    let ime2 = PackageId::parse("com.alt.ime").unwrap();
    let webview = PackageId::parse("com.google.android.webview").unwrap();
    let mdm = PackageId::parse("com.corp.mdm").unwrap();

    DynamicProtectionSnapshot {
        user_id,
        active_launcher: Some(launcher1.clone()),
        all_launchers: BTreeSet::from([launcher1, launcher2]),
        active_ime: Some(ime1.clone()),
        enabled_imes: BTreeSet::from([ime1, ime2]),
        active_webview: Some(webview.clone()),
        valid_webviews: BTreeSet::from([webview]),
        device_owner: Some(mdm),
        profile_owners: BTreeSet::new(),
        default_dialers: BTreeSet::new(),
        default_sms_apps: BTreeSet::new(),
        accessibility_packages: BTreeSet::new(),
        health: ProbeHealth {
            launcher_verified: true,
            ime_verified: true,
            webview_verified: true,
            device_policy_verified: true,
            notes: Vec::new(),
        },
        round_trips: 1,
    }
}

#[test]
fn expert_mode_cannot_bypass_hard_blocklist_or_dynamic_protections() {
    let device = sample_device(RomFamily::HyperOs);
    let dyn_snap = healthy_dynamic(0);
    let pkgs = vec![
        pkg(
            "android",
            PackageOrigin::System,
            PackageInstallState::Enabled,
        ),
        pkg(
            "com.android.systemui",
            PackageOrigin::System,
            PackageInstallState::Enabled,
        ),
        pkg(
            "com.miui.securitycenter",
            PackageOrigin::System,
            PackageInstallState::Enabled,
        ),
        pkg(
            "com.oem.launcher",
            PackageOrigin::System,
            PackageInstallState::Enabled,
        ),
        pkg(
            "com.google.ime",
            PackageOrigin::System,
            PackageInstallState::Enabled,
        ),
        pkg(
            "com.google.android.webview",
            PackageOrigin::System,
            PackageInstallState::Enabled,
        ),
        pkg(
            "com.corp.mdm",
            PackageOrigin::User,
            PackageInstallState::Enabled,
        ),
    ];

    let req = PlanRequest {
        target: target(0),
        mode: SafetyMode::Expert, // Expert mode attempting to uninstall everything critical!
        downgrade_system_uninstall_to_disable: false,
        max_plan_age_secs: Some(300),
        items: pkgs
            .iter()
            .map(|p| PlanItemRequest {
                package_id: p.package_id.clone(),
                action: PackageAction::UninstallForUser { keep_data: false },
                known_needed_by: Vec::new(),
            })
            .collect(),
    };

    let plan =
        SafetyEngine::validate_plan(&req, &device, &pkgs, &dyn_snap, Timestamp::now()).unwrap();
    assert_eq!(
        plan.steps().len(),
        0,
        "ALL 7 critical packages MUST be blocked"
    );
    assert_eq!(plan.blocked().len(), 7);
    assert!(matches!(
        plan.blocked()[0].reason,
        BlockReason::HardBlocklist { .. }
    ));
    assert!(matches!(
        plan.blocked()[2].reason,
        BlockReason::HardBlocklist { .. }
    ));
    assert_eq!(plan.blocked()[3].reason, BlockReason::DynamicActiveLauncher);
    assert_eq!(plan.blocked()[4].reason, BlockReason::DynamicActiveIme);
    assert_eq!(plan.blocked()[5].reason, BlockReason::DynamicActiveWebView);
    assert_eq!(plan.blocked()[6].reason, BlockReason::DynamicMdmOwner);
}

#[test]
fn batch_cannot_remove_last_remaining_non_active_launcher_or_ime() {
    let device = sample_device(RomFamily::Pixel);
    let mut dyn_snap = healthy_dynamic(0);
    // Suppose active_launcher is None (or not matched), only 2 launchers exist in total:
    dyn_snap.active_launcher = None;
    dyn_snap.active_ime = None;

    let pkgs = vec![
        pkg(
            "com.oem.launcher",
            PackageOrigin::System,
            PackageInstallState::Enabled,
        ),
        pkg(
            "com.alt.launcher",
            PackageOrigin::User,
            PackageInstallState::Enabled,
        ),
        pkg(
            "com.google.ime",
            PackageOrigin::System,
            PackageInstallState::Enabled,
        ),
        pkg(
            "com.alt.ime",
            PackageOrigin::User,
            PackageInstallState::Enabled,
        ),
    ];

    let req = PlanRequest {
        target: target(0),
        mode: SafetyMode::Expert,
        downgrade_system_uninstall_to_disable: false,
        max_plan_age_secs: None,
        items: pkgs
            .iter()
            .map(|p| PlanItemRequest {
                package_id: p.package_id.clone(),
                action: PackageAction::Disable,
                known_needed_by: Vec::new(),
            })
            .collect(),
    };

    let plan =
        SafetyEngine::validate_plan(&req, &device, &pkgs, &dyn_snap, Timestamp::now()).unwrap();
    // First launcher allowed (1 remains), second launcher BLOCKED (would leave 0)!
    // First IME allowed (1 remains), second IME BLOCKED (would leave 0)!
    assert_eq!(plan.steps().len(), 2);
    assert_eq!(plan.blocked().len(), 2);
    assert_eq!(
        plan.blocked()[0].reason,
        BlockReason::DynamicLastRemainingLauncher
    );
    assert_eq!(
        plan.blocked()[1].reason,
        BlockReason::DynamicLastRemainingIme
    );
}

#[test]
fn fail_closed_blocks_destructive_actions_when_any_mandatory_probe_unverified_but_allows_recovery()
{
    let device = sample_device(RomFamily::ColorOs);
    let degraded = parse_dynamic_protection_probe(0, "===HOME_ACTIVE===\n===WEBVIEW===\n");
    assert!(!degraded.health.all_mandatory_verified());

    let pkgs = vec![
        pkg(
            "com.oem.bloat",
            PackageOrigin::System,
            PackageInstallState::Enabled,
        ),
        pkg(
            "com.oem.previously_disabled",
            PackageOrigin::System,
            PackageInstallState::Disabled,
        ),
    ];

    let req = PlanRequest {
        target: target(0),
        mode: SafetyMode::Expert,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: None,
        items: vec![
            PlanItemRequest {
                package_id: PackageId::parse("com.oem.bloat").unwrap(),
                action: PackageAction::Disable,
                known_needed_by: Vec::new(),
            },
            PlanItemRequest {
                package_id: PackageId::parse("com.oem.previously_disabled").unwrap(),
                action: PackageAction::Enable,
                known_needed_by: Vec::new(),
            },
        ],
    };

    let plan =
        SafetyEngine::validate_plan(&req, &device, &pkgs, &degraded, Timestamp::now()).unwrap();
    // Destructive Disable MUST be fail-closed blocked; recovery Enable MUST remain allowed.
    assert_eq!(plan.steps().len(), 1);
    assert_eq!(
        plan.steps()[0].package_id.as_str(),
        "com.oem.previously_disabled"
    );
    assert_eq!(plan.blocked().len(), 1);
    assert!(matches!(
        plan.blocked()[0].reason,
        BlockReason::ProbeFailedClosed { .. }
    ));
}

#[test]
fn safe_mode_prioritizes_disable_before_uninstall_and_never_auto_removes_dependencies() {
    let device = sample_device(RomFamily::OneUi);
    let dyn_snap = healthy_dynamic(0);
    let pkgs = vec![
        pkg(
            "com.samsung.bixby",
            PackageOrigin::System,
            PackageInstallState::Enabled,
        ),
        pkg(
            "com.samsung.bixby.wakeup",
            PackageOrigin::System,
            PackageInstallState::Enabled,
        ),
    ];

    let req = PlanRequest {
        target: target(0),
        mode: SafetyMode::Safe,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: None,
        items: vec![PlanItemRequest {
            package_id: PackageId::parse("com.samsung.bixby").unwrap(),
            action: PackageAction::UninstallForUser { keep_data: false },
            known_needed_by: vec!["com.samsung.bixby.wakeup".into()],
        }],
    };

    let plan =
        SafetyEngine::validate_plan(&req, &device, &pkgs, &dyn_snap, Timestamp::now()).unwrap();
    // Only 1 step (NEVER auto-adds com.samsung.bixby.wakeup!), downgraded to Disable!
    assert_eq!(plan.steps().len(), 1);
    assert_eq!(plan.steps()[0].effective_action, PackageAction::Disable);
    assert!(
        plan.warnings()
            .iter()
            .any(|w| matches!(w, SafetyWarning::DowngradedToDisable { .. }))
    );
    assert!(
        plan.warnings()
            .iter()
            .any(|w| matches!(w, SafetyWarning::DependencyNotice { .. }))
    );
}

#[test]
fn user_app_uninstall_requires_explicit_data_loss_ack_and_warns_irreversibility() {
    let device = sample_device(RomFamily::Pixel);
    let dyn_snap = healthy_dynamic(0);
    let pkgs = vec![pkg(
        "com.example.game",
        PackageOrigin::User,
        PackageInstallState::Enabled,
    )];

    let req = PlanRequest {
        target: target(0),
        mode: SafetyMode::Safe,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: None,
        items: vec![PlanItemRequest {
            package_id: PackageId::parse("com.example.game").unwrap(),
            action: PackageAction::UninstallForUser { keep_data: false },
            known_needed_by: Vec::new(),
        }],
    };

    let plan =
        SafetyEngine::validate_plan(&req, &device, &pkgs, &dyn_snap, Timestamp::now()).unwrap();
    assert_eq!(plan.steps().len(), 1);
    assert_eq!(
        plan.steps()[0].reversibility,
        Reversibility::IrreversibleUserDataLoss
    );
    assert!(plan.requires_user_data_loss_ack());

    let missing = plan.check_acknowledgments(&UserAcknowledgments::default());
    assert!(matches!(
        missing,
        Err(SafetyError::MissingAcknowledgment { .. })
    ));

    let ok = plan.check_acknowledgments(&UserAcknowledgments {
        user_data_loss_acknowledged: true,
        ..UserAcknowledgments::default()
    });
    assert!(ok.is_ok());
}

#[test]
fn rejects_mismatched_device_serial_or_user_id_and_stale_plan() {
    let device = sample_device(RomFamily::Pixel);
    let dyn_snap = healthy_dynamic(10);
    let pkgs = vec![pkg(
        "com.oem.bloat",
        PackageOrigin::System,
        PackageInstallState::Enabled,
    )];

    // Wrong physical serial
    let bad_serial_req = PlanRequest {
        target: OperationTarget {
            physical_serial: "WRONG_HW".into(),
            ..target(10)
        },
        mode: SafetyMode::Safe,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: None,
        items: Vec::new(),
    };
    assert!(matches!(
        SafetyEngine::validate_plan(&bad_serial_req, &device, &pkgs, &dyn_snap, Timestamp::now()),
        Err(SafetyError::InvalidTarget(_))
    ));

    // Wrong user ID vs dynamic probe user ID
    let bad_user_req = PlanRequest {
        target: target(0),
        mode: SafetyMode::Safe,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: None,
        items: Vec::new(),
    };
    assert!(matches!(
        SafetyEngine::validate_plan(&bad_user_req, &device, &pkgs, &dyn_snap, Timestamp::now()),
        Err(SafetyError::InvalidTarget(_))
    ));

    // Stale plan check
    let created = Timestamp::from_second(1_700_000_000).unwrap();
    let ok_req = PlanRequest {
        target: target(10),
        mode: SafetyMode::Safe,
        downgrade_system_uninstall_to_disable: true,
        max_plan_age_secs: Some(60),
        items: vec![PlanItemRequest {
            package_id: PackageId::parse("com.oem.bloat").unwrap(),
            action: PackageAction::Disable,
            known_needed_by: Vec::new(),
        }],
    };
    let plan = SafetyEngine::validate_plan(&ok_req, &device, &pkgs, &dyn_snap, created).unwrap();
    let later = Timestamp::from_second(1_700_000_061).unwrap();
    assert!(matches!(
        plan.check_freshness(later),
        Err(SafetyError::StalePlan { .. })
    ));
}
