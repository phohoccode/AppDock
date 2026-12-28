use appdock_android::PackageId;
use serde::{Deserialize, Serialize};

/// 6-tier safety/debloat classification taxonomy ordered from lowest risk to highest risk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ClassificationTier {
    /// Bloatware, OEM ads, telemetry, or partner preload stubs with negligible impact.
    Recommended = 0,
    /// User-facing utility/media/browser app that is safe to remove if replaced or unused.
    Optional = 1,
    /// Deep OEM/Google ecosystem service; disabling may remove secondary features.
    Advanced = 2,
    /// Sensitive system-adjacent package; technician understanding required.
    Expert = 3,
    /// Uncataloged package. NEVER assumed safe!
    Unknown = 4,
    /// Critical OS / OEM / dynamically protected component; disabling risks bootloop or lockout.
    Unsafe = 5,
}

impl ClassificationTier {
    pub const ALL: [Self; 6] = [
        Self::Recommended,
        Self::Optional,
        Self::Advanced,
        Self::Expert,
        Self::Unsafe,
        Self::Unknown,
    ];

    pub const fn as_en(self) -> &'static str {
        match self {
            Self::Recommended => "Recommended",
            Self::Optional => "Optional",
            Self::Advanced => "Advanced",
            Self::Expert => "Expert",
            Self::Unsafe => "Unsafe",
            Self::Unknown => "Unknown",
        }
    }

    pub const fn as_vi(self) -> &'static str {
        match self {
            Self::Recommended => "Khuyến nghị",
            Self::Optional => "Tùy chọn",
            Self::Advanced => "Nâng cao",
            Self::Expert => "Chuyên sâu",
            Self::Unsafe => "Không an toàn",
            Self::Unknown => "Chưa rõ",
        }
    }

    /// Risk severity rank used when resolving conflicts between catalog layers
    /// (higher = more conservative/restrictive; `Unsafe` always dominates).
    pub const fn conservatism_rank(self) -> u8 {
        match self {
            Self::Recommended => 1,
            Self::Optional => 2,
            Self::Advanced => 3,
            Self::Expert => 4,
            Self::Unknown => 5,
            Self::Unsafe => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ClassificationConfidence {
    /// Enforced live by Safety Engine (Dynamic Protection or Hard Blocklist).
    EnforcedSafety,
    /// Verified clean-room rule in AppDock catalog.
    Verified,
    /// High-confidence clean-room rule.
    High,
    /// Medium-confidence rule.
    Medium,
    /// Community-contributed external feed (e.g. user-imported UAD-NG).
    Community,
    /// Package is unknown / uncataloged.
    Unverified,
}

impl ClassificationConfidence {
    pub const fn as_en(self) -> &'static str {
        match self {
            Self::EnforcedSafety => "Enforced (Live Safety)",
            Self::Verified => "Verified",
            Self::High => "High",
            Self::Medium => "Medium",
            Self::Community => "Community Feed",
            Self::Unverified => "Unverified",
        }
    }

    pub const fn as_vi(self) -> &'static str {
        match self {
            Self::EnforcedSafety => "Bắt buộc (Bảo vệ trực tiếp)",
            Self::Verified => "Đã kiểm chứng",
            Self::High => "Tin cậy cao",
            Self::Medium => "Trung bình",
            Self::Community => "Nguồn cộng đồng",
            Self::Unverified => "Chưa kiểm chứng",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClassificationSource {
    DynamicProtection,
    HardBlocklist,
    AppDockCatalog {
        catalog_id: String,
        license: String,
        matched_oem_sdk_rule: bool,
    },
    ExternalUadNgFeed {
        source_label: String,
        license: String,
    },
    Uncataloged,
}

impl ClassificationSource {
    pub fn label_en(&self) -> String {
        match self {
            Self::DynamicProtection => "AppDock Safety Engine (Live Dynamic Protection)".into(),
            Self::HardBlocklist => "AppDock Safety Engine (Immutable Hard Blocklist)".into(),
            Self::AppDockCatalog {
                catalog_id,
                license,
                matched_oem_sdk_rule,
            } => {
                if *matched_oem_sdk_rule {
                    format!("{catalog_id} ({license}, OEM/SDK rule)")
                } else {
                    format!("{catalog_id} ({license})")
                }
            }
            Self::ExternalUadNgFeed {
                source_label,
                license,
            } => format!("{source_label} ({license}, user-imported)"),
            Self::Uncataloged => "Not in any active catalog".into(),
        }
    }

    pub fn label_vi(&self) -> String {
        match self {
            Self::DynamicProtection => "AppDock Safety Engine (Bảo vệ động trực tiếp)".into(),
            Self::HardBlocklist => "AppDock Safety Engine (Danh sách chặn cứng)".into(),
            Self::AppDockCatalog {
                catalog_id,
                license,
                matched_oem_sdk_rule,
            } => {
                if *matched_oem_sdk_rule {
                    format!("{catalog_id} ({license}, luật OEM/SDK)")
                } else {
                    format!("{catalog_id} ({license})")
                }
            }
            Self::ExternalUadNgFeed {
                source_label,
                license,
            } => format!("{source_label} ({license}, người dùng nạp)"),
            Self::Uncataloged => "Chưa có trong cơ sở dữ liệu".into(),
        }
    }
}

/// Records a disagreement between two classification layers (e.g. Safety Engine vs External
/// Community Feed, or Clean-Room Catalog vs External Community Feed) so users can audit how
/// AppDock resolved it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassificationConflict {
    pub winner_tier: ClassificationTier,
    pub winner_source: String,
    pub overridden_tier: ClassificationTier,
    pub overridden_source: String,
    pub resolution_en: String,
    pub resolution_vi: String,
}

/// Complete explainable classification verdict for a single package on a specific device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassificationResult {
    pub package_id: PackageId,
    pub tier: ClassificationTier,
    pub confidence: ClassificationConfidence,
    pub source: ClassificationSource,
    /// `true` when locked by Dynamic Protection or Immutable Hard Blocklist (never removable).
    pub safety_locked: bool,
    pub lock_reason: Option<String>,
    pub summary_en: String,
    pub summary_vi: String,
    pub impact_en: String,
    pub impact_vi: String,
    pub dependencies: Vec<String>,
    pub needed_by: Vec<String>,
    /// Disagreements between active layers (empty when all layers agree or only one matches).
    #[serde(default)]
    pub conflicts: Vec<ClassificationConflict>,
}

/// Aggregated classification coverage metrics for a scanned package list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverageSummary {
    pub total_packages: usize,
    pub classified_packages: usize,
    pub unknown_packages: usize,
    pub safety_locked_packages: usize,
    pub hard_blocklist_count: usize,
    pub dynamic_protection_count: usize,
    pub cleanroom_match_count: usize,
    pub cleanroom_oem_sdk_rule_count: usize,
    pub external_match_count: usize,
    pub conflict_count: usize,
    pub oem_packages_total: usize,
    pub oem_packages_classified: usize,
    pub recommended: usize,
    pub optional: usize,
    pub advanced: usize,
    pub expert: usize,
    pub unsafe_tier: usize,
}

impl CoverageSummary {
    pub fn classified_percent(&self) -> f64 {
        pct(self.classified_packages, self.total_packages)
    }

    pub fn catalog_match_count(&self) -> usize {
        self.cleanroom_match_count + self.external_match_count
    }

    pub fn catalog_match_percent(&self) -> f64 {
        pct(self.catalog_match_count(), self.total_packages)
    }

    pub fn oem_match_percent(&self) -> f64 {
        pct(self.oem_packages_classified, self.oem_packages_total)
    }
}

fn pct(part: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        (part as f64 / total as f64) * 100.0
    }
}
