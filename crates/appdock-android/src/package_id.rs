//! Validated Android package identifier newtype preventing shell injection.

use crate::error::{AndroidError, AndroidResult};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Strictly validated, case-sensitive Android package identifier.
///
/// Follows Android manifest rules: either `"android"` or at least two dot-separated
/// ASCII segments where each segment starts with `[A-Za-z]` and continues with
/// `[A-Za-z0-9_]`. Rejects whitespace, quotes, shell metacharacters, path traversal,
/// and non-ASCII characters.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PackageId(String);

impl PackageId {
    pub fn parse(raw: &str) -> AndroidResult<Self> {
        if is_valid_package_id(raw) {
            Ok(Self(raw.to_string()))
        } else {
            Err(AndroidError::InvalidPackageId(raw.to_string()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PackageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for PackageId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl From<PackageId> for String {
    fn from(value: PackageId) -> Self {
        value.0
    }
}

impl TryFrom<String> for PackageId {
    type Error = AndroidError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

/// Known single-segment AOSP / OEM framework resource packages observed on real devices
/// (e.g. `package:/system_ext/framework/oplus-framework-res.apk=oplus` on ColorOS).
const KNOWN_SINGLE_SEGMENT_FRAMEWORK_PACKAGES: &[&str] = &[
    "android",
    "oplus",
    "miui",
    "androidhwext",
    "vivo",
    "mediatek",
    "flyme",
    "honor",
];

pub fn is_valid_package_id(raw: &str) -> bool {
    if KNOWN_SINGLE_SEGMENT_FRAMEWORK_PACKAGES.contains(&raw) {
        return true;
    }
    if raw.len() > 255 {
        return false;
    }
    let mut count = 0usize;
    for segment in raw.split('.') {
        if !is_valid_segment(segment.as_bytes()) {
            return false;
        }
        count += 1;
    }
    count >= 2
}

fn is_valid_segment(bytes: &[u8]) -> bool {
    let Some((&first, rest)) = bytes.split_first() else {
        return false;
    };
    first.is_ascii_alphabetic() && rest.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_case_sensitive_android_package_ids() {
        for valid in [
            "android",
            "oplus",
            "miui",
            "com.android.systemui",
            "com.qualcomm.qti.uceShimService",
            "com.qualcomm.qti.uceshimservice",
            "org.example.app_v2",
            "A.b",
        ] {
            assert!(PackageId::parse(valid).is_ok(), "should accept {valid}");
        }
        assert_ne!(
            PackageId::parse("com.qualcomm.qti.uceShimService").ok(),
            PackageId::parse("com.qualcomm.qti.uceshimservice").ok()
        );
    }

    #[test]
    fn rejects_shell_injection_and_malformed_ids() {
        for invalid in [
            "",
            "nodot",
            "com..example",
            "com.example.",
            ".com.example",
            "com.0example",
            "com._example",
            "com.example; rm -rf /",
            "com.example$(id)",
            "com.example | cat",
            "com.example\nfoo",
            "com.example ",
            "com.exämple.app",
        ] {
            assert!(
                PackageId::parse(invalid).is_err(),
                "should reject {invalid}"
            );
        }
    }
}
