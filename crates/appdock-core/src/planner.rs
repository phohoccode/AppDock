//! Zero-mutation Dry-Run Planner backed by `appdock-safety::SafetyEngine`.
//!
//! Never sends any mutation command to the device. Produces both a human/UI-ready
//! [`DryRunReport`] (with exact ADB command previews) and a sealed [`ValidatedExecutionPlan`]
//! bound to the live `(physical_serial, transport_serial, session_generation, user_id)`.

use crate::commands::{build_action_commands, verify_device_physical_serial};
use crate::error::{CoreError, CoreResult};
use appdock_adb::AdbTransport;
use appdock_android::{DeviceFingerprint, discover_users, scan_packages_for_user};
use appdock_safety::{
    BlockedItem, DynamicProtectionSnapshot, OperationTarget, PlanRequest, SafetyEngine, SafetyMode,
    SafetyWarning, ValidatedExecutionPlan, ValidatedStep, probe_dynamic_protections_for_device,
};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryRunStepPreview {
    pub step: ValidatedStep,
    pub adb_commands: Vec<String>,
}

/// Complete zero-mutation preview shown to the user before confirming execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryRunReport {
    pub plan_id: String,
    pub target: OperationTarget,
    pub device_model: String,
    pub device_sdk: u32,
    pub mode: SafetyMode,
    pub created_at: String,
    pub max_age_secs: i64,
    pub executable_steps: Vec<DryRunStepPreview>,
    pub blocked_items: Vec<BlockedItem>,
    pub warnings: Vec<SafetyWarning>,
    pub requires_expert_ack: bool,
    pub requires_user_data_loss_ack: bool,
    pub requires_system_uninstall_ack: bool,
    pub dynamic_protections: DynamicProtectionSnapshot,
}

/// Output of [`DryRunPlanner::build_plan`]: both the inspectable preview and the sealed plan.
#[derive(Debug, Clone)]
pub struct DryRunOutput {
    pub plan: ValidatedExecutionPlan,
    pub report: DryRunReport,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct DryRunPlanner;

impl DryRunPlanner {
    /// Builds a dry-run preview and sealed [`ValidatedExecutionPlan`] using ONLY read-only ADB queries.
    pub async fn build_plan<T: AdbTransport + ?Sized>(
        transport: &T,
        device: &DeviceFingerprint,
        request: &PlanRequest,
        cancel: CancellationToken,
    ) -> CoreResult<DryRunOutput> {
        let target = &request.target;

        // 1. Verify live physical_serial on transport matches expected device identity.
        let live_serial = verify_device_physical_serial(
            transport,
            &target.transport_serial,
            Duration::from_secs(8),
            cancel.clone(),
        )
        .await?;
        if live_serial != target.physical_serial {
            return Err(CoreError::DeviceIdentityMismatch {
                transport: target.transport_serial.clone(),
                expected: target.physical_serial.clone(),
                actual: live_serial,
            });
        }

        // 2. Verify target Android user exists and is accessible (never hardcode user 0).
        let users = discover_users(
            transport,
            &target.transport_serial,
            device.sdk_int,
            cancel.clone(),
        )
        .await?;
        let Some(target_user) = users.users.iter().find(|u| u.id == target.user_id) else {
            return Err(CoreError::UserUnavailable {
                serial: target.transport_serial.clone(),
                user_id: target.user_id,
                reason: "user ID not present on device".to_string(),
            });
        };
        if !target_user.accessible {
            return Err(CoreError::UserUnavailable {
                serial: target.transport_serial.clone(),
                user_id: target.user_id,
                reason: target_user
                    .inaccessible_reason
                    .clone()
                    .unwrap_or_else(|| "user profile is locked or restricted".to_string()),
            });
        }

        // 3. Read-only live package scan for target user.
        let scan = scan_packages_for_user(
            transport,
            &target.transport_serial,
            target.user_id,
            device.sdk_int,
            false,
            cancel.clone(),
        )
        .await?;

        // 4. Read-only live dynamic protection probes (TV probes run ONLY on TV environments).
        let dynamic = probe_dynamic_protections_for_device(
            transport,
            &target.transport_serial,
            target.user_id,
            device.sdk_int,
            device.is_tv_environment(),
            cancel,
        )
        .await?;

        // 5. Validate exclusively through SafetyEngine -> sealed ValidatedExecutionPlan.
        let plan = SafetyEngine::validate_plan(
            request,
            device,
            &scan.packages,
            &dynamic,
            Timestamp::now(),
        )?;

        let executable_steps = plan
            .steps()
            .iter()
            .map(|step| DryRunStepPreview {
                adb_commands: build_action_commands(
                    step.effective_action,
                    &step.package_id,
                    target.user_id,
                    device.sdk_int,
                ),
                step: step.clone(),
            })
            .collect();

        let report = DryRunReport {
            plan_id: plan.plan_id().to_string(),
            target: plan.target().clone(),
            device_model: plan.device_model().to_string(),
            device_sdk: plan.device_sdk(),
            mode: plan.mode(),
            created_at: plan.created_at().to_string(),
            max_age_secs: plan.max_age_secs(),
            executable_steps,
            blocked_items: plan.blocked().to_vec(),
            warnings: plan.warnings().to_vec(),
            requires_expert_ack: plan.requires_expert_ack(),
            requires_user_data_loss_ack: plan.requires_user_data_loss_ack(),
            requires_system_uninstall_ack: plan.requires_system_uninstall_ack(),
            dynamic_protections: dynamic,
        };

        Ok(DryRunOutput { plan, report })
    }
}
