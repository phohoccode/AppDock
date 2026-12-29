//! Versioned, read-only on-device DEX helper client (`protocol_version = 1`).
//!
//! Strictly read-only: exposes NO mutation APIs and NO generic shell execution.
//! Enforces SHA-256 verification before deployment, strict response size bounds,
//! per-call timeouts, cancellation, and clean fallback to AppDock's Pure-Rust APK
//! label/icon extractor whenever the `.dex` binary is absent or blocked by OEM policy.

use appdock_adb::AdbTransport;
use appdock_android::PackageId;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

pub const DEX_HELPER_PROTOCOL_VERSION: u32 = 1;
pub const DEX_HELPER_REMOTE_PATH: &str = "/data/local/tmp/appdock-helper.dex";
pub const DEX_HELPER_ENTRY_CLASS: &str = "io.appdock.helper.AppDockHelper";
pub const DEX_HELPER_MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
pub const DEX_HELPER_MAX_PACKAGES_PER_CALL: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DexHelperCapability {
    pub supported: bool,
    pub reason: String,
    pub sdk_int: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DexHelperItem {
    pub package_id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub version_name: String,
    #[serde(default)]
    pub apk_bytes: u64,
    #[serde(default)]
    pub icon_png_base64: String,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DexHelperResponse {
    pub protocol_version: u32,
    #[serde(default)]
    pub user_id: Option<u32>,
    #[serde(default)]
    pub items: Vec<DexHelperItem>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct VerifiedDexArtifact {
    pub bytes: Vec<u8>,
    pub sha256_hex: String,
}

/// Evaluates whether a device can plausibly run the optional read-only DEX helper.
pub fn detect_dex_helper_capability(sdk_int: u32, has_prebuilt_dex: bool) -> DexHelperCapability {
    if !has_prebuilt_dex {
        return DexHelperCapability {
            supported: false,
            reason:
                "Optional prebuilt appdock-helper.dex not bundled; using Pure-Rust APK fallback."
                    .into(),
            sdk_int,
        };
    }
    if sdk_int > 0 && sdk_int < 24 {
        return DexHelperCapability {
            supported: false,
            reason: format!(
                "Android SDK {sdk_int} is below DEX helper minimum API 24; using Pure-Rust APK fallback."
            ),
            sdk_int,
        };
    }
    DexHelperCapability {
        supported: true,
        reason: "Eligible for read-only app_process metadata/icon helper.".into(),
        sdk_int,
    }
}

/// Reads and verifies the SHA-256 digest of a local `appdock-helper.dex` artifact before push.
pub fn load_verified_dex_artifact(
    path: &Path,
    expected_sha256: &str,
) -> Result<VerifiedDexArtifact, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Failed to read DEX helper: {e}"))?;
    if bytes.is_empty() || bytes.len() > 2 * 1024 * 1024 {
        return Err("DEX helper artifact size is outside safe bounds (1 B..2 MiB).".into());
    }
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let actual = format!("{:x}", hasher.finalize());
    let expected = expected_sha256.trim().to_ascii_lowercase();
    if actual != expected {
        return Err(format!(
            "DEX helper SHA-256 mismatch (expected {expected}, got {actual}); refusing to push."
        ));
    }
    Ok(VerifiedDexArtifact {
        bytes,
        sha256_hex: actual,
    })
}

/// Parses and validates an untrusted JSON response line returned by `appdock-helper.dex`.
pub fn parse_dex_helper_response(raw: &str) -> Result<DexHelperResponse, String> {
    if raw.len() > DEX_HELPER_MAX_RESPONSE_BYTES {
        return Err("DEX helper response exceeded strict 2 MiB size limit.".into());
    }
    let json_line = raw
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| l.starts_with('{'))
        .ok_or_else(|| "DEX helper produced no JSON protocol frame.".to_string())?;
    let mut resp: DexHelperResponse =
        serde_json::from_str(json_line).map_err(|e| format!("Malformed DEX helper JSON: {e}"))?;
    if resp.protocol_version != DEX_HELPER_PROTOCOL_VERSION {
        return Err(format!(
            "Unsupported DEX helper protocol version {} (expected {}).",
            resp.protocol_version, DEX_HELPER_PROTOCOL_VERSION
        ));
    }
    if let Some(err) = resp.error.take() {
        return Err(format!("DEX helper reported error: {err}"));
    }
    // Sanitize untrusted label strings returned from device.
    for item in &mut resp.items {
        item.label = item
            .label
            .chars()
            .filter(|c| !c.is_control())
            .take(120)
            .collect();
        item.version_name = item
            .version_name
            .chars()
            .filter(|c| !c.is_control())
            .take(64)
            .collect();
    }
    Ok(resp)
}

/// Executes a single bounded, non-persistent read-only batch request against the deployed helper.
pub async fn invoke_dex_helper_batch<T: AdbTransport + ?Sized>(
    transport: &T,
    serial: &str,
    user_id: u32,
    packages: &[PackageId],
    include_icons: bool,
    timeout: Duration,
    cancel: CancellationToken,
) -> Result<DexHelperResponse, String> {
    if packages.is_empty() {
        return Ok(DexHelperResponse {
            protocol_version: DEX_HELPER_PROTOCOL_VERSION,
            user_id: Some(user_id),
            items: Vec::new(),
            error: None,
        });
    }
    let mode = if include_icons { "icon" } else { "meta" };
    let args: Vec<&str> = packages
        .iter()
        .take(DEX_HELPER_MAX_PACKAGES_PER_CALL)
        .map(PackageId::as_str)
        .collect();
    let cmd = format!(
        "CLASSPATH={DEX_HELPER_REMOTE_PATH} app_process /system/bin {DEX_HELPER_ENTRY_CLASS} {mode} {user_id} {}",
        args.join(" ")
    );
    let out = transport
        .shell(serial, &cmd, Some(timeout), cancel)
        .await
        .map_err(|e| format!("DEX helper ADB invocation failed: {e}"))?;
    parse_dex_helper_response(&out.stdout)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn parses_valid_protocol_v1_and_sanitizes_control_chars() {
        let raw = "some log noise\n{\"protocolVersion\":1,\"userId\":0,\"items\":[{\"packageId\":\"com.example.a\",\"label\":\"App\\u0007 Name\",\"versionName\":\"1.2.3\",\"apkBytes\":12345}]}";
        let resp = parse_dex_helper_response(raw).unwrap();
        assert_eq!(resp.items.len(), 1);
        assert_eq!(resp.items[0].label, "App Name");
        assert_eq!(resp.items[0].apk_bytes, 12345);
    }

    #[test]
    fn rejects_wrong_protocol_version_malformed_json_and_oversized_response() {
        assert!(parse_dex_helper_response("{\"protocolVersion\":99,\"items\":[]}").is_err());
        assert!(parse_dex_helper_response("not json").is_err());
        let huge = format!(
            "{{\"protocolVersion\":1,\"items\":[{}]}}",
            "a".repeat(DEX_HELPER_MAX_RESPONSE_BYTES)
        );
        assert!(parse_dex_helper_response(&huge).is_err());
    }

    #[test]
    fn verifies_sha256_and_capability_fallback() {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        tmp.write_all(b"dex-payload").unwrap();
        let mut hasher = Sha256::new();
        hasher.update(b"dex-payload");
        let good = format!("{:x}", hasher.finalize());

        assert!(load_verified_dex_artifact(tmp.path(), &good).is_ok());
        assert!(load_verified_dex_artifact(tmp.path(), "0000").is_err());

        assert!(!detect_dex_helper_capability(33, false).supported);
        assert!(!detect_dex_helper_capability(22, true).supported);
        assert!(detect_dex_helper_capability(33, true).supported);
    }
}
