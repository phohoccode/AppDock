//! Strictly typed, safety-gated Android System Tweaks (`Private DNS`, Animation Scales,
//! Display Density with hard safe bounds, and Safe Reboot).
//!
//! Zero raw shell console exposure: [`ValidatedTweakPlan`] has no public constructor,
//! no `Deserialize`, and no `Default`.

use crate::error::{SafetyError, SafetyResult};
use crate::plan::{DEFAULT_MAX_PLAN_AGE_SECS, OperationTarget};
use appdock_android::DeviceFingerprint;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const MIN_SAFE_DPI: u32 = 160;
pub const MAX_SAFE_DPI: u32 = 640;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PrivateDnsMode {
    Off,
    Opportunistic,
    Hostname,
}

impl PrivateDnsMode {
    pub const fn as_android_value(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Opportunistic => "opportunistic",
            Self::Hostname => "hostname",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RebootTarget {
    Normal,
    Recovery,
    Bootloader,
}

impl RebootTarget {
    pub const fn as_cli_cmd(self) -> &'static str {
        match self {
            Self::Normal => "reboot",
            Self::Recovery => "reboot recovery",
            Self::Bootloader => "reboot bootloader",
        }
    }

    pub const fn label_en(self) -> &'static str {
        match self {
            Self::Normal => "Reboot Device",
            Self::Recovery => "Reboot to Recovery",
            Self::Bootloader => "Reboot to Bootloader",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SystemTweakAction {
    SetPrivateDns {
        mode: PrivateDnsMode,
        hostname: Option<String>,
    },
    SetAnimationScales {
        window: f32,
        transition: f32,
        animator: f32,
    },
    SetDisplayDensity {
        dpi: u32,
    },
    ResetDisplayOverrides,
    SafeReboot {
        target: RebootTarget,
    },
}

impl SystemTweakAction {
    pub fn as_journal_label(&self) -> String {
        match self {
            Self::SetPrivateDns { mode, hostname } => match (mode, hostname) {
                (PrivateDnsMode::Hostname, Some(h)) => format!("SetPrivateDns:hostname={h}"),
                _ => format!("SetPrivateDns:{}", mode.as_android_value()),
            },
            Self::SetAnimationScales {
                window,
                transition,
                animator,
            } => format!("SetAnimationScales:{window:.2}/{transition:.2}/{animator:.2}"),
            Self::SetDisplayDensity { dpi } => format!("SetDisplayDensity:{dpi}"),
            Self::ResetDisplayOverrides => "ResetDisplayOverrides".to_string(),
            Self::SafeReboot { target } => format!("SafeReboot:{}", target.as_cli_cmd()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TweakPlanPreview {
    pub plan_id: String,
    pub device_model: String,
    pub action_label: String,
    pub previous_state: Option<String>,
    pub warning_en: Option<String>,
    pub warning_vi: Option<String>,
    pub adb_commands: Vec<String>,
}

/// Sealed, unforgeable system tweak plan.
#[derive(Debug, Clone)]
pub struct ValidatedTweakPlan {
    plan_id: String,
    target: OperationTarget,
    action: SystemTweakAction,
    previous_state: Option<String>,
    created_at: Timestamp,
    max_age_secs: i64,
    warning_en: Option<String>,
    warning_vi: Option<String>,
}

impl ValidatedTweakPlan {
    pub fn plan_id(&self) -> &str {
        &self.plan_id
    }
    pub fn target(&self) -> &OperationTarget {
        &self.target
    }
    pub fn action(&self) -> &SystemTweakAction {
        &self.action
    }
    pub fn previous_state(&self) -> Option<&str> {
        self.previous_state.as_deref()
    }
    pub fn warning_en(&self) -> Option<&str> {
        self.warning_en.as_deref()
    }
    pub fn warning_vi(&self) -> Option<&str> {
        self.warning_vi.as_deref()
    }
    pub fn is_stale(&self, now: Timestamp) -> bool {
        now.duration_since(self.created_at).as_secs() > self.max_age_secs
    }
}

/// Strictly validates a Private DNS hostname (RFC 1123 subset, zero shell metacharacters).
pub fn validate_dns_hostname(raw: &str) -> SafetyResult<String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() || trimmed.len() > 253 || !trimmed.contains('.') {
        return Err(SafetyError::InvalidTarget(
            "Enter a valid DNS hostname (for example dns.adguard-dns.com).".to_string(),
        ));
    }
    for label in trimmed.split('.') {
        if label.is_empty() || label.len() > 63 {
            return Err(SafetyError::InvalidTarget(format!(
                "Invalid DNS hostname label in '{trimmed}'."
            )));
        }
        if label.starts_with('-') || label.ends_with('-') {
            return Err(SafetyError::InvalidTarget(format!(
                "DNS hostname labels cannot start or end with '-': '{trimmed}'."
            )));
        }
        if !label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(SafetyError::InvalidTarget(format!(
                "DNS hostname contains forbidden characters: '{trimmed}'."
            )));
        }
    }
    Ok(trimmed)
}

fn validate_scale(v: f32) -> SafetyResult<f32> {
    if !v.is_finite() || !(0.0..=2.0).contains(&v) {
        return Err(SafetyError::InvalidTarget(format!(
            "Animation scale {v} must be between 0.0 and 2.0."
        )));
    }
    Ok((v * 100.0).round() / 100.0)
}

/// Validates a typed [`SystemTweakAction`] against hard Android safety bounds and produces a sealed
/// [`ValidatedTweakPlan`].
pub fn validate_tweak_plan(
    target: OperationTarget,
    device: &DeviceFingerprint,
    action: SystemTweakAction,
    previous_state: Option<String>,
    now: Timestamp,
) -> SafetyResult<ValidatedTweakPlan> {
    if target.physical_serial.trim().is_empty() || target.physical_serial != device.physical_serial
    {
        return Err(SafetyError::InvalidTarget(
            "Target device serial does not match active device.".to_string(),
        ));
    }

    let (sanitized_action, warning_en, warning_vi) = match action {
        SystemTweakAction::SetPrivateDns { mode, hostname } => {
            if device.sdk_int > 0 && device.sdk_int < 28 {
                return Err(SafetyError::InvalidTarget(
                    "Private DNS requires Android 9 (SDK 28) or newer.".to_string(),
                ));
            }
            match mode {
                PrivateDnsMode::Hostname => {
                    let host = validate_dns_hostname(hostname.as_deref().unwrap_or(""))?;
                    (
                        SystemTweakAction::SetPrivateDns {
                            mode,
                            hostname: Some(host.clone()),
                        },
                        Some(format!(
                            "Routes your phone's DNS through '{host}' to block ads across apps and websites without a VPN. You can switch back to Automatic anytime."
                        )),
                        Some(format!(
                            "Chuyển máy chủ DNS của máy sang '{host}' để chặn quảng cáo trên web và trong ứng dụng (không cần cài VPN). Có thể quay lại Tự động bất cứ lúc nào."
                        )),
                    )
                }
                _ => (
                    SystemTweakAction::SetPrivateDns {
                        mode,
                        hostname: None,
                    },
                    None,
                    None,
                ),
            }
        }
        SystemTweakAction::SetAnimationScales {
            window,
            transition,
            animator,
        } => {
            let w = validate_scale(window)?;
            let tr = validate_scale(transition)?;
            let an = validate_scale(animator)?;
            (
                SystemTweakAction::SetAnimationScales {
                    window: w,
                    transition: tr,
                    animator: an,
                },
                None,
                None,
            )
        }
        SystemTweakAction::SetDisplayDensity { dpi } => {
            if !(MIN_SAFE_DPI..=MAX_SAFE_DPI).contains(&dpi) {
                return Err(SafetyError::InvalidTarget(format!(
                    "Display DPI {dpi} is outside safe bounds ({MIN_SAFE_DPI}-{MAX_SAFE_DPI})."
                )));
            }
            (
                SystemTweakAction::SetDisplayDensity { dpi },
                Some(format!(
                    "Changes display scaling to {dpi} DPI immediately. Use 'Reset Display' anytime to restore the physical default."
                )),
                Some(format!(
                    "Đổi mật độ hiển thị sang {dpi} DPI ngay lập tức. Có thể bấm 'Khôi phục mặc định' bất cứ lúc nào."
                )),
            )
        }
        SystemTweakAction::ResetDisplayOverrides => {
            (SystemTweakAction::ResetDisplayOverrides, None, None)
        }
        SystemTweakAction::SafeReboot { target } => (
            SystemTweakAction::SafeReboot { target },
            Some(format!(
                "Reboots your phone ({}). Connection will pause briefly until the phone turns back on.",
                target.label_en()
            )),
            Some(
                "Điện thoại sẽ khởi động lại và tạm ngắt kết nối cho đến khi máy bật lên lại."
                    .to_string(),
            ),
        ),
    };

    Ok(ValidatedTweakPlan {
        plan_id: Uuid::new_v4().to_string(),
        target,
        action: sanitized_action,
        previous_state,
        created_at: now,
        max_age_secs: DEFAULT_MAX_PLAN_AGE_SECS,
        warning_en,
        warning_vi,
    })
}

/// Builds shell-safe ADB commands for a validated tweak action.
pub fn build_tweak_commands(action: &SystemTweakAction) -> Vec<String> {
    match action {
        SystemTweakAction::SetPrivateDns { mode, hostname } => match (mode, hostname) {
            (PrivateDnsMode::Hostname, Some(host)) => vec![
                "settings put global private_dns_mode hostname".to_string(),
                format!("settings put global private_dns_specifier {host}"),
            ],
            _ => vec![format!(
                "settings put global private_dns_mode {}",
                mode.as_android_value()
            )],
        },
        SystemTweakAction::SetAnimationScales {
            window,
            transition,
            animator,
        } => vec![
            format!("settings put global window_animation_scale {window}"),
            format!("settings put global transition_animation_scale {transition}"),
            format!("settings put global animator_duration_scale {animator}"),
        ],
        SystemTweakAction::SetDisplayDensity { dpi } => vec![format!("wm density {dpi}")],
        SystemTweakAction::ResetDisplayOverrides => {
            vec!["wm size reset".to_string(), "wm density reset".to_string()]
        }
        SystemTweakAction::SafeReboot { target } => vec![target.as_cli_cmd().to_string()],
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use appdock_adb::AdbConnectionKind;
    use appdock_android::RomFamily;

    fn mock_device(sdk: u32) -> DeviceFingerprint {
        DeviceFingerprint {
            physical_serial: "SER1".to_string(),
            transport_serial: "SER1".to_string(),
            connection: AdbConnectionKind::Usb,
            manufacturer: "OPPO".to_string(),
            brand: "OPPO".to_string(),
            model: "CPH2251".to_string(),
            market_name: Some("OPPO Reno6 5G".to_string()),
            display_name: "OPPO Reno6 5G".to_string(),
            android_release: "13".to_string(),
            sdk_int: sdk,
            build_display_id: "TEST".to_string(),
            build_fingerprint: "TEST".to_string(),
            battery_percent: Some(80),
            rom_family: RomFamily::ColorOs,
            form_factor: appdock_android::DeviceFormFactor::Phone,
            capabilities: appdock_android::DeviceCapabilities::default(),
            locale: "vi-VN".to_string(),
        }
    }

    #[test]
    fn rejects_dns_command_injection_and_unsafe_dpi() {
        let dev = mock_device(33);
        let tgt = OperationTarget {
            physical_serial: "SER1".into(),
            transport_serial: "SER1".into(),
            session_generation: 1,
            user_id: 0,
        };
        let bad_dns = validate_tweak_plan(
            tgt.clone(),
            &dev,
            SystemTweakAction::SetPrivateDns {
                mode: PrivateDnsMode::Hostname,
                hostname: Some("dns.adguard.com; rm -rf /".into()),
            },
            None,
            Timestamp::now(),
        );
        assert!(bad_dns.is_err());

        let bad_dpi = validate_tweak_plan(
            tgt.clone(),
            &dev,
            SystemTweakAction::SetDisplayDensity { dpi: 40 },
            None,
            Timestamp::now(),
        );
        assert!(bad_dpi.is_err());

        let ok_dns = validate_tweak_plan(
            tgt,
            &dev,
            SystemTweakAction::SetPrivateDns {
                mode: PrivateDnsMode::Hostname,
                hostname: Some("dns.adguard-dns.com".into()),
            },
            Some("opportunistic".into()),
            Timestamp::now(),
        )
        .unwrap();
        assert_eq!(
            build_tweak_commands(ok_dns.action()),
            vec![
                "settings put global private_dns_mode hostname",
                "settings put global private_dns_specifier dns.adguard-dns.com",
            ]
        );
    }
}
