//! Tamed Mode orchestration: capability-checked progressive taming (`Gentle`, `Balanced`,
//! `Aggressive`) and exact baseline-preserving `Untame` with external-drift & partial-failure handling.

use crate::controls::execute_control_plan;
use crate::error::{CoreError, CoreResult};
use crate::executor::DeviceLockRegistry;
use appdock_adb::AdbTransport;
use appdock_android::{
    DeviceFingerprint, PackageDetails, PackageId, ScannedPackage, StandbyBucket,
    inspect_package_details,
};
use appdock_safety::{
    AppOpMode, ControlAcknowledgments, ControlAction, DynamicProtectionSnapshot, ManagedAppOp,
    OperationTarget, SafetyMode, TameCapabilities, TameLevel, build_tame_action_sequence,
    validate_control_plan,
};
use appdock_store::{AppDockStore, TameBaselineRecord};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TameStepFailure {
    pub action: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TameExecutionReport {
    pub package_id: String,
    pub level: TameLevel,
    pub capabilities: TameCapabilities,
    pub applied_actions: Vec<String>,
    pub failed_actions: Vec<TameStepFailure>,
    pub baseline_saved: bool,
    pub warnings_en: Vec<String>,
    pub warnings_vi: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UntameExternalDrift {
    pub target: String,
    pub expected_tamed: String,
    pub observed_live: String,
    pub baseline_value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UntameReport {
    pub package_id: String,
    pub restored_items: Vec<String>,
    pub external_drift_items: Vec<UntameExternalDrift>,
    pub failed_items: Vec<TameStepFailure>,
    pub baseline_cleared: bool,
}

/// Captures exact pre-tame baseline (without overwriting an existing baseline when changing
/// Tame levels) and applies each capability-checked step through `validate_control_plan`.
#[allow(clippy::too_many_arguments)]
pub async fn apply_tame_for_package<T: AdbTransport + ?Sized>(
    transport: &T,
    store: &mut AppDockStore,
    locks: &DeviceLockRegistry,
    target: &OperationTarget,
    mode: SafetyMode,
    device: &DeviceFingerprint,
    live_pkg: &ScannedPackage,
    dynamic: &DynamicProtectionSnapshot,
    level: TameLevel,
    ack: &ControlAcknowledgments,
    current_session_generation: u64,
    timeout: Duration,
) -> CoreResult<TameExecutionReport> {
    let details = inspect_package_details(
        transport,
        &target.transport_serial,
        &live_pkg.package_id,
        target.user_id,
        device.sdk_int,
        CancellationToken::new(),
    )
    .await
    .ok();

    let proposal = build_tame_action_sequence(level, device, live_pkg, details.as_ref(), dynamic)?;
    if proposal.requires_aggressive_ack && !ack.expert_acknowledged {
        return Err(CoreError::InvalidState(
            "Aggressive Tamed Mode requires explicit confirmation before execution.".into(),
        ));
    }

    // Build baseline ONLY from live state BEFORE applying mutations.
    // `upsert_tame_baseline_preserve_original` guarantees existing baseline entries are NOT overwritten.
    let baseline = build_baseline_record(
        target,
        &live_pkg.package_id,
        level,
        details.as_ref(),
        &proposal.actions,
    );
    store.upsert_tame_baseline_preserve_original(&baseline)?;

    let mut applied_actions = Vec::new();
    let mut failed_actions = Vec::new();
    let mut effective_ack = *ack;
    if proposal.requires_aggressive_ack {
        effective_ack.expert_acknowledged = true;
    }

    for action in proposal.actions {
        let label = action.as_journal_label();
        let plan = match validate_control_plan(
            target,
            mode,
            device,
            live_pkg,
            details.as_ref(),
            dynamic,
            action,
            Timestamp::now(),
        ) {
            Ok(p) => p,
            Err(e) => {
                failed_actions.push(TameStepFailure {
                    action: label,
                    reason: e.to_string(),
                });
                continue;
            }
        };
        if plan.requires_expert_ack() && !effective_ack.expert_acknowledged {
            failed_actions.push(TameStepFailure {
                action: label,
                reason: "Requires explicit confirmation for system package control change.".into(),
            });
            continue;
        }
        match execute_control_plan(
            transport,
            store,
            locks,
            &plan,
            &effective_ack,
            current_session_generation,
            timeout,
        )
        .await
        {
            Ok(_) => applied_actions.push(label),
            Err(e) => failed_actions.push(TameStepFailure {
                action: label,
                reason: e.to_string(),
            }),
        }
    }

    if applied_actions.is_empty() && !failed_actions.is_empty() {
        let msg = failed_actions
            .iter()
            .map(|f| format!("{}: {}", f.action, f.reason))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(CoreError::InvalidState(msg));
    }

    Ok(TameExecutionReport {
        package_id: live_pkg.package_id.as_str().to_string(),
        level,
        capabilities: proposal.capabilities,
        applied_actions,
        failed_actions,
        baseline_saved: true,
        warnings_en: proposal.warnings_en,
        warnings_vi: proposal.warnings_vi,
    })
}

/// Restores exact pre-tame AppOps, Permissions, and Standby Bucket from `tame_baselines`.
/// Never blindly resets to `Default`/`Active` and detects external modifications & partial failures.
#[allow(clippy::too_many_arguments)]
pub async fn untame_package<T: AdbTransport + ?Sized>(
    transport: &T,
    store: &mut AppDockStore,
    locks: &DeviceLockRegistry,
    target: &OperationTarget,
    mode: SafetyMode,
    device: &DeviceFingerprint,
    live_pkg: &ScannedPackage,
    dynamic: &DynamicProtectionSnapshot,
    overwrite_external_drift: bool,
    current_session_generation: u64,
    timeout: Duration,
) -> CoreResult<UntameReport> {
    let pid_str = live_pkg.package_id.as_str();
    let baseline = store
        .get_tame_baseline(&target.physical_serial, target.user_id, pid_str)?
        .ok_or_else(|| {
            CoreError::InvalidState(format!(
                "No pre-tame baseline recorded for '{pid_str}'. Refusing to guess Default/Active."
            ))
        })?;

    let live_details = inspect_package_details(
        transport,
        &target.transport_serial,
        &live_pkg.package_id,
        target.user_id,
        device.sdk_int,
        CancellationToken::new(),
    )
    .await
    .ok();

    let mut remaining_ops: BTreeMap<String, String> =
        serde_json::from_str(&baseline.baseline_app_ops_json).unwrap_or_default();
    let mut remaining_perms: BTreeMap<String, bool> =
        serde_json::from_str(&baseline.baseline_permissions_json).unwrap_or_default();
    let mut remaining_bucket = baseline.baseline_standby_bucket.clone();
    let applied_map: BTreeMap<String, String> =
        serde_json::from_str(&baseline.applied_actions_json).unwrap_or_default();

    let mut restored_items = Vec::new();
    let mut external_drift_items = Vec::new();
    let mut failed_items = Vec::new();

    // 1. Restore exact pre-tame AppOps.
    let ops_snapshot = remaining_ops.clone();
    for (op_name, base_mode_str) in ops_snapshot {
        let Some(op) = ManagedAppOp::from_name(&op_name) else {
            remaining_ops.remove(&op_name);
            continue;
        };
        let Some(base_mode) = AppOpMode::from_name(&base_mode_str) else {
            failed_items.push(TameStepFailure {
                action: format!("AppOp:{op_name}"),
                reason: format!("Unsupported saved baseline mode '{base_mode_str}'"),
            });
            continue;
        };

        // Detect external modification since Tame was applied.
        if let Some(expected_tamed) = applied_map.get(&format!("AppOp:{op_name}"))
            && let Some(det) = live_details.as_ref()
            && let Some(live_entry) = det.app_ops.iter().find(|o| o.op == op_name)
            && !live_entry
                .effective_mode
                .eq_ignore_ascii_case(expected_tamed)
            && !overwrite_external_drift
        {
            external_drift_items.push(UntameExternalDrift {
                target: format!("AppOp:{op_name}"),
                expected_tamed: expected_tamed.clone(),
                observed_live: live_entry.effective_mode.clone(),
                baseline_value: base_mode_str,
            });
            // Keep remaining or drop? Keep external drift preserved; do not overwrite user's external edit.
            remaining_ops.remove(&op_name);
            continue;
        }

        let plan = validate_control_plan(
            target,
            mode,
            device,
            live_pkg,
            live_details.as_ref(),
            dynamic,
            ControlAction::SetAppOp {
                op,
                mode: base_mode,
            },
            Timestamp::now(),
        )?;
        let ack = ControlAcknowledgments {
            data_loss_acknowledged: false,
            expert_acknowledged: true,
        };
        match execute_control_plan(
            transport,
            store,
            locks,
            &plan,
            &ack,
            current_session_generation,
            timeout,
        )
        .await
        {
            Ok(_) => {
                restored_items.push(format!("AppOp:{op_name}={}", base_mode.as_cli_name()));
                remaining_ops.remove(&op_name);
            }
            Err(e) => failed_items.push(TameStepFailure {
                action: format!("AppOp:{op_name}"),
                reason: e.to_string(),
            }),
        }
    }

    // 2. Restore exact pre-tame Runtime Permissions (if any were modified).
    let perms_snapshot = remaining_perms.clone();
    for (perm_name, was_granted) in perms_snapshot {
        if let Some(expected_tamed) = applied_map.get(&format!("Perm:{perm_name}"))
            && let Some(det) = live_details.as_ref()
            && let Some(rt) = det.runtime_permissions.iter().find(|r| r.name == perm_name)
        {
            let live_str = if rt.granted { "granted" } else { "denied" };
            if live_str != expected_tamed && !overwrite_external_drift {
                external_drift_items.push(UntameExternalDrift {
                    target: format!("Perm:{perm_name}"),
                    expected_tamed: expected_tamed.clone(),
                    observed_live: live_str.to_string(),
                    baseline_value: if was_granted { "granted" } else { "denied" }.into(),
                });
                remaining_perms.remove(&perm_name);
                continue;
            }
        }

        let action = if was_granted {
            ControlAction::GrantRuntimePermission {
                permission: perm_name.clone(),
            }
        } else {
            ControlAction::RevokeRuntimePermission {
                permission: perm_name.clone(),
            }
        };
        let plan = validate_control_plan(
            target,
            mode,
            device,
            live_pkg,
            live_details.as_ref(),
            dynamic,
            action,
            Timestamp::now(),
        )?;
        let ack = ControlAcknowledgments {
            data_loss_acknowledged: false,
            expert_acknowledged: true,
        };
        match execute_control_plan(
            transport,
            store,
            locks,
            &plan,
            &ack,
            current_session_generation,
            timeout,
        )
        .await
        {
            Ok(_) => {
                restored_items.push(format!(
                    "Perm:{perm_name}={}",
                    if was_granted { "granted" } else { "denied" }
                ));
                remaining_perms.remove(&perm_name);
            }
            Err(e) => failed_items.push(TameStepFailure {
                action: format!("Perm:{perm_name}"),
                reason: e.to_string(),
            }),
        }
    }

    // 3. Restore exact pre-tame Standby Bucket (only if recorded and non-exempted).
    if let Some(ref bucket_str) = remaining_bucket.clone() {
        if let Some(bucket) = StandbyBucket::from_raw(bucket_str)
            && !matches!(bucket, StandbyBucket::Exempted | StandbyBucket::Never)
        {
            let mut skip_due_to_drift = false;
            if let Some(expected_tamed) = applied_map.get("StandbyBucket")
                && let Some(det) = live_details.as_ref()
                && let Some(live_bucket) = det.standby_bucket
                && live_bucket.as_cli_name() != expected_tamed
                && !overwrite_external_drift
            {
                external_drift_items.push(UntameExternalDrift {
                    target: "StandbyBucket".into(),
                    expected_tamed: expected_tamed.clone(),
                    observed_live: live_bucket.as_cli_name().into(),
                    baseline_value: bucket_str.clone(),
                });
                remaining_bucket = None;
                skip_due_to_drift = true;
            }
            if !skip_due_to_drift {
                let plan = validate_control_plan(
                    target,
                    mode,
                    device,
                    live_pkg,
                    live_details.as_ref(),
                    dynamic,
                    ControlAction::SetStandbyBucket { bucket },
                    Timestamp::now(),
                )?;
                let ack = ControlAcknowledgments {
                    data_loss_acknowledged: false,
                    expert_acknowledged: true,
                };
                match execute_control_plan(
                    transport,
                    store,
                    locks,
                    &plan,
                    &ack,
                    current_session_generation,
                    timeout,
                )
                .await
                {
                    Ok(_) => {
                        restored_items.push(format!("StandbyBucket={}", bucket.as_cli_name()));
                        remaining_bucket = None;
                    }
                    Err(e) => failed_items.push(TameStepFailure {
                        action: "StandbyBucket".into(),
                        reason: e.to_string(),
                    }),
                }
            }
        } else {
            remaining_bucket = None;
        }
    }

    // Only clear baseline when zero failed items remain; otherwise persist remaining items for retry.
    let baseline_cleared = if failed_items.is_empty() {
        store.delete_tame_baseline(&target.physical_serial, target.user_id, pid_str)?;
        true
    } else {
        let ops_json = serde_json::to_string(&remaining_ops).unwrap_or_else(|_| "{}".into());
        let perms_json = serde_json::to_string(&remaining_perms).unwrap_or_else(|_| "{}".into());
        store.update_tame_baseline_remaining(
            &target.physical_serial,
            target.user_id,
            pid_str,
            remaining_bucket.as_deref(),
            &ops_json,
            &perms_json,
            &baseline.applied_actions_json,
        )?;
        false
    };

    Ok(UntameReport {
        package_id: pid_str.to_string(),
        restored_items,
        external_drift_items,
        failed_items,
        baseline_cleared,
    })
}

fn build_baseline_record(
    target: &OperationTarget,
    package_id: &PackageId,
    level: TameLevel,
    details: Option<&PackageDetails>,
    actions: &[ControlAction],
) -> TameBaselineRecord {
    let mut ops_map: BTreeMap<String, String> = BTreeMap::new();
    let perms_map: BTreeMap<String, bool> = BTreeMap::new();
    let mut applied_map: BTreeMap<String, String> = BTreeMap::new();
    let mut baseline_bucket: Option<String> = None;

    for action in actions {
        match action {
            ControlAction::SetAppOp { op, mode } => {
                let op_name = op.as_cli_name().to_string();
                let pre = details
                    .and_then(|d| d.app_ops.iter().find(|e| e.op == op_name))
                    .map_or_else(|| "default".to_string(), |e| e.effective_mode.clone());
                ops_map.insert(op_name.clone(), pre);
                applied_map.insert(format!("AppOp:{op_name}"), mode.as_cli_name().to_string());
            }
            ControlAction::SetStandbyBucket { bucket } => {
                if let Some(cur) = details.and_then(|d| d.standby_bucket) {
                    baseline_bucket = Some(cur.as_cli_name().to_string());
                } else {
                    baseline_bucket = Some("active".to_string());
                }
                applied_map.insert("StandbyBucket".into(), bucket.as_cli_name().to_string());
            }
            _ => {}
        }
    }

    TameBaselineRecord {
        physical_serial: target.physical_serial.clone(),
        user_id: target.user_id,
        package_id: package_id.as_str().to_string(),
        current_tame_level: level.as_str().to_string(),
        baseline_standby_bucket: baseline_bucket,
        baseline_app_ops_json: serde_json::to_string(&ops_map).unwrap_or_else(|_| "{}".into()),
        baseline_permissions_json: serde_json::to_string(&perms_map)
            .unwrap_or_else(|_| "{}".into()),
        applied_actions_json: serde_json::to_string(&applied_map).unwrap_or_else(|_| "{}".into()),
        created_at: String::new(),
        updated_at: String::new(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use appdock_adb::{
        AdbClient, AdbConnectionKind, AdbLimits,
        protocol::{SHELL_V2_ID_EXIT, SHELL_V2_ID_STDERR, SHELL_V2_ID_STDOUT},
    };
    use appdock_android::{
        DeviceCapabilities, DeviceFormFactor, PackageInstallState, PackageOrigin, RomFamily,
    };
    use std::sync::Arc;
    use std::sync::Mutex;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    struct MockTameServerState {
        serial: String,
        app_ops: BTreeMap<String, String>,
        standby_bucket: String,
        fail_restore_op: Option<String>,
    }

    impl MockTameServerState {
        fn new(serial: &str) -> Self {
            let mut ops = BTreeMap::new();
            ops.insert("RUN_ANY_IN_BACKGROUND".into(), "allow".into());
            ops.insert("RUN_IN_BACKGROUND".into(), "allow".into());
            ops.insert("SYSTEM_ALERT_WINDOW".into(), "default".into());
            ops.insert("POST_NOTIFICATION".into(), "allow".into());
            Self {
                serial: serial.into(),
                app_ops: ops,
                standby_bucket: "working_set".into(),
                fail_restore_op: None,
            }
        }
    }

    async fn read_cmd(sock: &mut TcpStream) -> Option<String> {
        let mut len_buf = [0u8; 4];
        sock.read_exact(&mut len_buf).await.ok()?;
        let len = usize::from_str_radix(std::str::from_utf8(&len_buf).ok()?, 16).ok()?;
        let mut buf = vec![0u8; len];
        sock.read_exact(&mut buf).await.ok()?;
        Some(String::from_utf8_lossy(&buf).into_owned())
    }

    async fn send_v2(sock: &mut TcpStream, stdout: &str, stderr: &str, exit_code: u8) {
        if !stdout.is_empty() {
            let mut hdr = [0u8; 5];
            hdr[0] = SHELL_V2_ID_STDOUT;
            hdr[1..5].copy_from_slice(&(stdout.len() as u32).to_le_bytes());
            sock.write_all(&hdr).await.unwrap();
            sock.write_all(stdout.as_bytes()).await.unwrap();
        }
        if !stderr.is_empty() {
            let mut hdr = [0u8; 5];
            hdr[0] = SHELL_V2_ID_STDERR;
            hdr[1..5].copy_from_slice(&(stderr.len() as u32).to_le_bytes());
            sock.write_all(&hdr).await.unwrap();
            sock.write_all(stderr.as_bytes()).await.unwrap();
        }
        let exit_hdr = [SHELL_V2_ID_EXIT, 1, 0, 0, 0];
        sock.write_all(&exit_hdr).await.unwrap();
        sock.write_all(&[exit_code]).await.unwrap();
    }

    async fn spawn_mock_tame_client(state: Arc<Mutex<MockTameServerState>>) -> AdbClient {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                let st = Arc::clone(&state);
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
                            let (stdout, stderr, code) = {
                                let mut guard = st.lock().unwrap();
                                if shell_cmd.contains("ro.serialno") {
                                    (
                                        format!("S1={}\nS2={}\n", guard.serial, guard.serial),
                                        String::new(),
                                        0,
                                    )
                                } else if shell_cmd.contains("===PATHS===") {
                                    let mut ops_out = String::new();
                                    for (k, v) in &guard.app_ops {
                                        use std::fmt::Write as _;
                                        let _ = writeln!(ops_out, "{k}: {v}");
                                    }
                                    (
                                        format!(
                                            "===PATHS===\npackage:/data/app/demo/base.apk\n===DUMPSYS===\nPackages:\n  Package [com.example.demo] (1):\n    versionCode=10 minSdk=28 targetSdk=34\n===APPOPS===\n{ops_out}===STANDBY===\n{}\n",
                                            guard.standby_bucket
                                        ),
                                        String::new(),
                                        0,
                                    )
                                } else if let Some(rest) = shell_cmd.strip_prefix("appops set ") {
                                    let parts: Vec<&str> = rest.split_whitespace().collect();
                                    if parts.len() >= 5 {
                                        let op = parts[parts.len() - 2];
                                        let mode = parts[parts.len() - 1];
                                        if guard.fail_restore_op.as_deref() == Some(op) {
                                            (
                                                String::new(),
                                                format!("Failure: simulated error on {op}"),
                                                1,
                                            )
                                        } else {
                                            guard.app_ops.insert(op.to_string(), mode.to_string());
                                            (String::new(), String::new(), 0)
                                        }
                                    } else {
                                        (String::new(), String::new(), 0)
                                    }
                                } else if let Some(rest) =
                                    shell_cmd.strip_prefix("am set-standby-bucket ")
                                {
                                    if let Some(bucket) = rest.split_whitespace().last() {
                                        guard.standby_bucket = bucket.to_string();
                                    }
                                    (String::new(), String::new(), 0)
                                } else {
                                    (String::new(), String::new(), 0)
                                }
                            };
                            send_v2(&mut sock, &stdout, &stderr, code).await;
                        }
                    }
                });
            }
        });
        AdbClient::new(addr, None, AdbLimits::default())
    }

    fn test_device() -> DeviceFingerprint {
        DeviceFingerprint {
            physical_serial: "SER_TAME".into(),
            transport_serial: "SER_TAME".into(),
            connection: AdbConnectionKind::Usb,
            manufacturer: "OPPO".into(),
            brand: "OPPO".into(),
            model: "CPH2251".into(),
            market_name: None,
            android_release: "14".into(),
            sdk_int: 34,
            build_display_id: "CPH2251".into(),
            build_fingerprint: "fp".into(),
            locale: "en-US".into(),
            rom_family: RomFamily::ColorOs,
            form_factor: DeviceFormFactor::Phone,
            capabilities: DeviceCapabilities::default(),
            battery_percent: Some(90),
            display_name: "CPH2251".into(),
        }
    }

    fn healthy_dyn() -> DynamicProtectionSnapshot {
        let mut s = DynamicProtectionSnapshot {
            user_id: 0,
            active_launcher: Some(PackageId::parse("com.android.launcher").unwrap()),
            active_ime: Some(PackageId::parse("com.google.ime").unwrap()),
            active_webview: Some(PackageId::parse("com.google.android.webview").unwrap()),
            ..DynamicProtectionSnapshot::default()
        };
        s.health.launcher_verified = true;
        s.health.ime_verified = true;
        s.health.webview_verified = true;
        s.health.device_policy_verified = true;
        s
    }

    #[tokio::test]
    async fn tame_preserves_baseline_across_levels_and_untame_restores_exact_values() {
        let state = Arc::new(Mutex::new(MockTameServerState::new("SER_TAME")));
        let transport = spawn_mock_tame_client(Arc::clone(&state)).await;
        let mut store = AppDockStore::open_in_memory().unwrap();
        let locks = DeviceLockRegistry::default();
        let dev = test_device();
        let dyn_snap = healthy_dyn();
        let pkg = ScannedPackage {
            package_id: PackageId::parse("com.example.demo").unwrap(),
            origin: PackageOrigin::User,
            state: PackageInstallState::Enabled,
            base_apk_path: "/data/app/demo/base.apk".into(),
            has_launcher: true,
            has_leanback_launcher: false,
            apk_size_bytes: None,
        };
        let target = OperationTarget {
            physical_serial: "SER_TAME".into(),
            transport_serial: "SER_TAME".into(),
            session_generation: 1,
            user_id: 0,
        };

        let rep1 = apply_tame_for_package(
            &transport,
            &mut store,
            &locks,
            &target,
            SafetyMode::Safe,
            &dev,
            &pkg,
            &dyn_snap,
            TameLevel::Gentle,
            &ControlAcknowledgments::default(),
            1,
            Duration::from_secs(5),
        )
        .await
        .unwrap();
        assert_ne!(rep1.applied_actions, Vec::<String>::new());

        let rep2 = apply_tame_for_package(
            &transport,
            &mut store,
            &locks,
            &target,
            SafetyMode::Safe,
            &dev,
            &pkg,
            &dyn_snap,
            TameLevel::Aggressive,
            &ControlAcknowledgments {
                data_loss_acknowledged: false,
                expert_acknowledged: true,
            },
            1,
            Duration::from_secs(5),
        )
        .await
        .unwrap();
        assert_ne!(rep2.applied_actions, Vec::<String>::new());
        assert_eq!(state.lock().unwrap().standby_bucket, "restricted");

        state
            .lock()
            .unwrap()
            .app_ops
            .insert("POST_NOTIFICATION".into(), "allow".into());

        let untame = untame_package(
            &transport,
            &mut store,
            &locks,
            &target,
            SafetyMode::Safe,
            &dev,
            &pkg,
            &dyn_snap,
            false,
            1,
            Duration::from_secs(5),
        )
        .await
        .unwrap();
        assert!(untame.baseline_cleared);
        assert_eq!(state.lock().unwrap().standby_bucket, "working_set");
        assert_eq!(
            state
                .lock()
                .unwrap()
                .app_ops
                .get("RUN_ANY_IN_BACKGROUND")
                .map(String::as_str),
            Some("allow")
        );
        assert_eq!(untame.external_drift_items.len(), 1);
        assert_eq!(
            untame.external_drift_items[0].target,
            "AppOp:POST_NOTIFICATION"
        );
    }

    #[tokio::test]
    async fn untame_keeps_remaining_baseline_on_partial_failure() {
        let state = Arc::new(Mutex::new(MockTameServerState::new("SER_TAME")));
        let transport = spawn_mock_tame_client(Arc::clone(&state)).await;
        let mut store = AppDockStore::open_in_memory().unwrap();
        let locks = DeviceLockRegistry::default();
        let dev = test_device();
        let dyn_snap = healthy_dyn();
        let pkg = ScannedPackage {
            package_id: PackageId::parse("com.example.demo").unwrap(),
            origin: PackageOrigin::User,
            state: PackageInstallState::Enabled,
            base_apk_path: "/data/app/demo/base.apk".into(),
            has_launcher: true,
            has_leanback_launcher: false,
            apk_size_bytes: None,
        };
        let target = OperationTarget {
            physical_serial: "SER_TAME".into(),
            transport_serial: "SER_TAME".into(),
            session_generation: 1,
            user_id: 0,
        };

        apply_tame_for_package(
            &transport,
            &mut store,
            &locks,
            &target,
            SafetyMode::Safe,
            &dev,
            &pkg,
            &dyn_snap,
            TameLevel::Gentle,
            &ControlAcknowledgments::default(),
            1,
            Duration::from_secs(5),
        )
        .await
        .unwrap();

        state.lock().unwrap().fail_restore_op = Some("RUN_ANY_IN_BACKGROUND".into());
        let untame = untame_package(
            &transport,
            &mut store,
            &locks,
            &target,
            SafetyMode::Safe,
            &dev,
            &pkg,
            &dyn_snap,
            false,
            1,
            Duration::from_secs(5),
        )
        .await
        .unwrap();
        assert!(!untame.baseline_cleared);
        assert_eq!(untame.failed_items.len(), 1);
        assert!(
            store
                .get_tame_baseline("SER_TAME", 0, "com.example.demo")
                .unwrap()
                .is_some()
        );
    }
}
