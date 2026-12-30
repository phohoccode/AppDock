//! Clean-room Apache-2.0 AppDock catalog schema and validated loader.

use crate::error::{ClassifyError, ClassifyResult};
use crate::types::{ClassificationConfidence, ClassificationTier};
use appdock_android::{DeviceFingerprint, DeviceFormFactor, PackageId, RomFamily};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

pub const MAX_CATALOG_BYTES: u64 = 8 * 1024 * 1024;
const BASELINE_JSON: &str = include_str!("../../../catalog/rules/baseline_v1.json");
const TV_CATALOG_JSON: &str = include_str!("../../../catalog/rules/tv_v1.json");

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogCondition {
    #[serde(default)]
    pub oem: Vec<String>,
    #[serde(default)]
    pub rom_family: Vec<RomFamily>,
    #[serde(default)]
    pub form_factors: Vec<DeviceFormFactor>,
    pub min_sdk: Option<u32>,
    pub max_sdk: Option<u32>,
    pub override_tier: ClassificationTier,
    #[serde(default)]
    pub note_en: String,
    #[serde(default)]
    pub note_vi: String,
}

impl CatalogCondition {
    /// Returns a specificity score if this condition matches `device`, or `None` if it does not match.
    pub fn match_specificity(&self, device: &DeviceFingerprint) -> Option<u8> {
        let mut score = 0u8;

        if !self.oem.is_empty() {
            let mfr = device.manufacturer.to_ascii_lowercase();
            let brand = device.brand.to_ascii_lowercase();
            let matched = self
                .oem
                .iter()
                .any(|o| mfr.contains(&o.to_ascii_lowercase()) || brand == o.to_ascii_lowercase());
            if !matched {
                return None;
            }
            score += 2;
        }

        if !self.rom_family.is_empty() {
            if !self.rom_family.contains(&device.rom_family) {
                return None;
            }
            score += 2;
        }

        if !self.form_factors.is_empty() {
            if !self.form_factors.contains(&device.form_factor) {
                return None;
            }
            score += 2;
        }

        if let Some(min_sdk) = self.min_sdk {
            if device.sdk_int == 0 || device.sdk_int < min_sdk {
                return None;
            }
            score += 1;
        }

        if let Some(max_sdk) = self.max_sdk {
            if device.sdk_int == 0 || device.sdk_int > max_sdk {
                return None;
            }
            score += 1;
        }

        Some(score)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogRule {
    pub package_id: String,
    pub category: String,
    pub default_tier: ClassificationTier,
    pub confidence: ClassificationConfidence,
    pub summary_en: String,
    pub summary_vi: String,
    #[serde(default)]
    pub impact_en: String,
    #[serde(default)]
    pub impact_vi: String,
    #[serde(default)]
    pub dependencies: Vec<String>,
    #[serde(default)]
    pub needed_by: Vec<String>,
    #[serde(default)]
    pub conditions: Vec<CatalogCondition>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogFile {
    pub schema_version: u32,
    pub catalog_id: String,
    pub catalog_version: String,
    pub license: String,
    pub rules: Vec<CatalogRule>,
}

/// Validated, case-sensitive in-memory index of clean-room catalog rules.
#[derive(Debug, Clone)]
pub struct CleanRoomCatalog {
    pub catalog_id: String,
    pub catalog_version: String,
    pub license: String,
    rules: HashMap<String, CatalogRule>,
}

impl CleanRoomCatalog {
    pub fn from_json_str(raw: &str) -> ClassifyResult<Self> {
        let parsed: CatalogFile = serde_json::from_str(raw)?;
        if parsed.schema_version != 1 {
            return Err(ClassifyError::ValidationFailed(format!(
                "unsupported catalog schema_version {}",
                parsed.schema_version
            )));
        }
        if parsed.catalog_id.trim().is_empty() {
            return Err(ClassifyError::ValidationFailed(
                "catalog_id must not be empty".to_string(),
            ));
        }
        let mut rules = HashMap::with_capacity(parsed.rules.len());
        for rule in parsed.rules {
            if PackageId::parse(&rule.package_id).is_err() {
                return Err(ClassifyError::ValidationFailed(format!(
                    "invalid package_id '{}' in catalog",
                    rule.package_id
                )));
            }
            if rule.summary_en.trim().is_empty() {
                return Err(ClassifyError::ValidationFailed(format!(
                    "rule '{}' has empty summary_en",
                    rule.package_id
                )));
            }
            rules.insert(rule.package_id.clone(), rule);
        }
        Ok(Self {
            catalog_id: parsed.catalog_id,
            catalog_version: parsed.catalog_version,
            license: parsed.license,
            rules,
        })
    }

    pub fn from_file(path: &Path) -> ClassifyResult<Self> {
        let meta = std::fs::metadata(path).map_err(|source| ClassifyError::Io {
            path: path.display().to_string(),
            source,
        })?;
        if meta.len() > MAX_CATALOG_BYTES {
            return Err(ClassifyError::FileTooLarge {
                path: path.display().to_string(),
                limit_bytes: MAX_CATALOG_BYTES,
            });
        }
        let raw = std::fs::read_to_string(path).map_err(|source| ClassifyError::Io {
            path: path.display().to_string(),
            source,
        })?;
        Self::from_json_str(&raw)
    }

    pub fn len(&self) -> usize {
        self.rules.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    pub fn get(&self, package_id: &str) -> Option<&CatalogRule> {
        self.rules.get(package_id)
    }

    /// Merges supplementary clean-room rules (such as the dedicated Android TV / Google TV catalog)
    /// without overwriting existing rules already present in the primary index.
    pub fn merge_supplementary(&mut self, other: Self) {
        for (pkg_id, rule) in other.rules {
            self.rules.entry(pkg_id).or_insert(rule);
        }
    }
}

/// Loads the embedded Apache-2.0 clean-room baseline catalog merged with the dedicated
/// Apache-2.0 Android TV & Google TV catalog (`tv_v1.json`).
pub fn load_cleanroom_baseline() -> ClassifyResult<CleanRoomCatalog> {
    let mut base = CleanRoomCatalog::from_json_str(BASELINE_JSON)?;
    let tv = CleanRoomCatalog::from_json_str(TV_CATALOG_JSON)?;
    base.merge_supplementary(tv);
    Ok(base)
}

/// Loads only the embedded Apache-2.0 Android TV & Google TV clean-room catalog.
pub fn load_cleanroom_tv_catalog() -> ClassifyResult<CleanRoomCatalog> {
    CleanRoomCatalog::from_json_str(TV_CATALOG_JSON)
}
