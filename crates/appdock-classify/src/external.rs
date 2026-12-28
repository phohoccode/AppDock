//! License-compliant runtime adapter for optional user-imported UAD-NG JSON feeds.
//!
//! AppDock does NOT bundle `uad_lists.json` (GPL-3.0) in its repository or binaries.
//! Users may optionally import a local `uad_lists.json` file at runtime after explicitly
//! acknowledging the upstream GPL-3.0 source notice. Dynamic Protections and Hard Blocklist
//! ALWAYS override any external feed classification.

use crate::error::{ClassifyError, ClassifyResult};
use crate::types::ClassificationTier;
use appdock_android::PackageId;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

pub const MAX_EXTERNAL_FEED_BYTES: u64 = 8 * 1024 * 1024;

pub const UAD_NG_LICENSE_NOTICE_EN: &str = "External UAD-NG package lists (uad_lists.json) are community-maintained under the GNU General Public License v3.0 (GPL-3.0) by Universal-Debloater-Alliance. AppDock does not bundle this file; importing it loads external data locally into your user cache. AppDock's Hard Blocklist and Live Dynamic Protections always take precedence.";

pub const UAD_NG_LICENSE_NOTICE_VI: &str = "Danh mục UAD-NG (uad_lists.json) do cộng đồng Universal-Debloater-Alliance duy trì dưới giấy phép GNU GPL-3.0. AppDock không nhúng tệp này vào bộ cài; việc nhập tệp chỉ nạp dữ liệu tham khảo cục bộ cho người dùng. Danh sách chặn cứng và Bảo vệ động của AppDock luôn có quyền ưu tiên cao nhất.";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawUadEntry {
    #[serde(default)]
    list: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    dependencies: Vec<String>,
    #[serde(default)]
    needed_by: Vec<String>,
    #[serde(default)]
    removal: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalUadEntry {
    pub list: String,
    pub description: String,
    pub tier: ClassificationTier,
    pub dependencies: Vec<String>,
    pub needed_by: Vec<String>,
}

/// Validated, case-sensitive runtime index of a user-imported UAD-NG JSON feed.
#[derive(Debug, Clone)]
pub struct ExternalUadFeed {
    pub source_label: String,
    pub license: String,
    entries: HashMap<String, ExternalUadEntry>,
    pub skipped_invalid_entries: usize,
}

impl ExternalUadFeed {
    /// Parses a user-supplied UAD-NG `uad_lists.json` string after verifying explicit
    /// license notice acknowledgment and payload bounds.
    pub fn from_json_str(
        raw: &str,
        source_label: impl Into<String>,
        license_acknowledged: bool,
    ) -> ClassifyResult<Self> {
        if !license_acknowledged {
            return Err(ClassifyError::ExternalFeedLicenseNotAcknowledged);
        }
        if raw.len() as u64 > MAX_EXTERNAL_FEED_BYTES {
            return Err(ClassifyError::FileTooLarge {
                path: "<memory>".into(),
                limit_bytes: MAX_EXTERNAL_FEED_BYTES,
            });
        }

        let parsed: HashMap<String, RawUadEntry> = serde_json::from_str(raw)?;
        if parsed.is_empty() {
            return Err(ClassifyError::ValidationFailed(
                "external UAD-NG feed contains zero entries".to_string(),
            ));
        }

        let mut entries = HashMap::with_capacity(parsed.len());
        let mut skipped = 0usize;

        for (pkg_name, raw_entry) in parsed {
            if PackageId::parse(&pkg_name).is_err() {
                skipped += 1;
                continue;
            }
            let Some(tier) = map_uad_removal(&raw_entry.removal) else {
                skipped += 1;
                continue;
            };
            entries.insert(
                pkg_name,
                ExternalUadEntry {
                    list: raw_entry.list,
                    description: raw_entry.description,
                    tier,
                    dependencies: raw_entry.dependencies,
                    needed_by: raw_entry.needed_by,
                },
            );
        }

        if entries.is_empty() {
            return Err(ClassifyError::ValidationFailed(
                "external UAD-NG feed contained no valid package entries".to_string(),
            ));
        }

        Ok(Self {
            source_label: source_label.into(),
            license: "GPL-3.0".to_string(),
            entries,
            skipped_invalid_entries: skipped,
        })
    }

    pub fn from_file(path: &Path, license_acknowledged: bool) -> ClassifyResult<Self> {
        if !license_acknowledged {
            return Err(ClassifyError::ExternalFeedLicenseNotAcknowledged);
        }
        let meta = std::fs::metadata(path).map_err(|source| ClassifyError::Io {
            path: path.display().to_string(),
            source,
        })?;
        if meta.len() > MAX_EXTERNAL_FEED_BYTES {
            return Err(ClassifyError::FileTooLarge {
                path: path.display().to_string(),
                limit_bytes: MAX_EXTERNAL_FEED_BYTES,
            });
        }
        let raw = std::fs::read_to_string(path).map_err(|source| ClassifyError::Io {
            path: path.display().to_string(),
            source,
        })?;
        let label = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("uad_lists.json")
            .to_string();
        Self::from_json_str(&raw, format!("UAD-NG ({label})"), true)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, package_id: &str) -> Option<&ExternalUadEntry> {
        self.entries.get(package_id)
    }
}

fn map_uad_removal(raw: &str) -> Option<ClassificationTier> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "recommended" => Some(ClassificationTier::Recommended),
        "advanced" => Some(ClassificationTier::Advanced),
        "expert" => Some(ClassificationTier::Expert),
        "unsafe" => Some(ClassificationTier::Unsafe),
        _ => None,
    }
}
