//! Layered offline Classification Engine enforcing strict safety-first precedence.
//!
//! Precedence order (highest to lowest):
//! 1. Live Dynamic Protection (`DynamicProtectionSnapshot` — Active Launcher/IME/WebView/MDM)
//! 2. Immutable Hard Blocklist (`appdock_safety::hard_block_reason`)
//! 3. AppDock Clean-Room Catalog (`Apache-2.0`, OEM + ROM + SDK specificity)
//! 4. Optional user-imported External UAD-NG Feed (GPL-3.0; if both Layer 3 & 4 match
//!    without a higher-specificity OEM/SDK override, the more conservative tier wins)
//! 5. Fallback `Unknown` (NEVER treated as safe)

use crate::catalog::{CleanRoomCatalog, load_cleanroom_baseline};
use crate::error::ClassifyResult;
use crate::external::ExternalUadFeed;
use crate::types::{
    ClassificationConfidence, ClassificationResult, ClassificationSource, ClassificationTier,
};
use appdock_android::{DeviceFingerprint, PackageId};
use appdock_safety::{DynamicProtectionSnapshot, hard_block_reason};

#[derive(Debug, Clone)]
pub struct ClassificationEngine {
    baseline: CleanRoomCatalog,
    external_feed: Option<ExternalUadFeed>,
}

impl ClassificationEngine {
    /// Creates an offline engine initialized with the embedded Apache-2.0 clean-room baseline.
    pub fn with_cleanroom_baseline() -> ClassifyResult<Self> {
        Ok(Self {
            baseline: load_cleanroom_baseline()?,
            external_feed: None,
        })
    }

    pub fn from_catalog(baseline: CleanRoomCatalog) -> Self {
        Self {
            baseline,
            external_feed: None,
        }
    }

    pub fn set_external_feed(&mut self, feed: Option<ExternalUadFeed>) {
        self.external_feed = feed;
    }

    pub fn baseline_len(&self) -> usize {
        self.baseline.len()
    }

    pub fn baseline_version(&self) -> &str {
        &self.baseline.catalog_version
    }

    pub fn external_feed_len(&self) -> usize {
        self.external_feed.as_ref().map_or(0, ExternalUadFeed::len)
    }

    /// Evaluates a single package against all layers on `(device, dynamic)`.
    pub fn classify(
        &self,
        package_id: &PackageId,
        device: &DeviceFingerprint,
        dynamic: Option<&DynamicProtectionSnapshot>,
    ) -> ClassificationResult {
        // LAYER 1: Live Dynamic Protection ALWAYS overrides every catalog rule!
        if let Some(dyn_snap) = dynamic
            && let Some((en_reason, vi_reason)) = dynamic_lock_reason(package_id, dyn_snap)
        {
            return ClassificationResult {
                package_id: package_id.clone(),
                tier: ClassificationTier::Unsafe,
                confidence: ClassificationConfidence::EnforcedSafety,
                source: ClassificationSource::DynamicProtection,
                safety_locked: true,
                lock_reason: Some(en_reason.clone()),
                summary_en: en_reason.clone(),
                summary_vi: vi_reason.clone(),
                impact_en: en_reason,
                impact_vi: vi_reason,
                dependencies: Vec::new(),
                needed_by: Vec::new(),
            };
        }

        // LAYER 2: Immutable Hard Blocklist ALWAYS overrides every catalog rule!
        if let Some(reason) = hard_block_reason(package_id, device.rom_family) {
            return ClassificationResult {
                package_id: package_id.clone(),
                tier: ClassificationTier::Unsafe,
                confidence: ClassificationConfidence::EnforcedSafety,
                source: ClassificationSource::HardBlocklist,
                safety_locked: true,
                lock_reason: Some(reason.to_string()),
                summary_en: reason.to_string(),
                summary_vi: format!("Gói hệ thống cốt lõi bị chặn cứng: {reason}"),
                impact_en: reason.to_string(),
                impact_vi: "Không được phép vô hiệu hóa hoặc gỡ bỏ (nguy cơ treo máy/bootloop)."
                    .to_string(),
                dependencies: Vec::new(),
                needed_by: Vec::new(),
            };
        }

        // LAYER 3: Clean-Room AppDock Catalog (OEM + ROM + SDK contextual rules)
        let baseline_hit = self.baseline.get(package_id.as_str()).map(|rule| {
            let best_cond = rule
                .conditions
                .iter()
                .filter_map(|c| c.match_specificity(device).map(|score| (score, c)))
                .max_by_key(|(score, _)| *score);

            let (tier, matched_cond, note_en, note_vi) = match best_cond {
                Some((_, cond)) => (
                    cond.override_tier,
                    true,
                    (!cond.note_en.is_empty()).then(|| cond.note_en.clone()),
                    (!cond.note_vi.is_empty()).then(|| cond.note_vi.clone()),
                ),
                None => (rule.default_tier, false, None, None),
            };

            let impact_en = match note_en {
                Some(n) if !rule.impact_en.is_empty() => format!("{} ({n})", rule.impact_en),
                Some(n) => n,
                None => rule.impact_en.clone(),
            };
            let impact_vi = match note_vi {
                Some(n) if !rule.impact_vi.is_empty() => format!("{} ({n})", rule.impact_vi),
                Some(n) => n,
                None => rule.impact_vi.clone(),
            };

            (rule, tier, matched_cond, impact_en, impact_vi)
        });

        // LAYER 4: Optional user-imported External UAD-NG Feed (GPL-3.0)
        let external_hit = self
            .external_feed
            .as_ref()
            .and_then(|feed| feed.get(package_id.as_str()).map(|e| (feed, e)));

        match (baseline_hit, external_hit) {
            (Some((rule, base_tier, matched_cond, impact_en, impact_vi)), ext_opt) => {
                // If an external feed is also loaded and there is no more specific OEM/SDK override,
                // apply conservative conflict resolution (higher risk tier wins).
                let (final_tier, final_source, final_conf) = match ext_opt {
                    Some((feed, ext))
                        if !matched_cond
                            && ext.tier.conservatism_rank() > base_tier.conservatism_rank() =>
                    {
                        (
                            ext.tier,
                            ClassificationSource::ExternalUadNgFeed {
                                source_label: feed.source_label.clone(),
                                license: feed.license.clone(),
                            },
                            ClassificationConfidence::Community,
                        )
                    }
                    _ => (
                        base_tier,
                        ClassificationSource::AppDockCatalog {
                            catalog_id: self.baseline.catalog_id.clone(),
                            license: self.baseline.license.clone(),
                            matched_oem_sdk_rule: matched_cond,
                        },
                        rule.confidence,
                    ),
                };

                ClassificationResult {
                    package_id: package_id.clone(),
                    tier: final_tier,
                    confidence: final_conf,
                    source: final_source,
                    safety_locked: false,
                    lock_reason: None,
                    summary_en: rule.summary_en.clone(),
                    summary_vi: rule.summary_vi.clone(),
                    impact_en,
                    impact_vi,
                    dependencies: rule.dependencies.clone(),
                    needed_by: rule.needed_by.clone(),
                }
            }
            (None, Some((feed, ext))) => ClassificationResult {
                package_id: package_id.clone(),
                tier: ext.tier,
                confidence: ClassificationConfidence::Community,
                source: ClassificationSource::ExternalUadNgFeed {
                    source_label: feed.source_label.clone(),
                    license: feed.license.clone(),
                },
                safety_locked: false,
                lock_reason: None,
                summary_en: ext.description.clone(),
                summary_vi: ext.description.clone(),
                impact_en: format!("External community list category: {}.", ext.list),
                impact_vi: format!("Danh mục cộng đồng ngoài: {}.", ext.list),
                dependencies: ext.dependencies.clone(),
                needed_by: ext.needed_by.clone(),
            },
            // LAYER 5: Unknown — NEVER assumed safe!
            (None, None) => ClassificationResult {
                package_id: package_id.clone(),
                tier: ClassificationTier::Unknown,
                confidence: ClassificationConfidence::Unverified,
                source: ClassificationSource::Uncataloged,
                safety_locked: false,
                lock_reason: None,
                summary_en: "Not listed in active catalogs. Unknown packages are NOT assumed safe."
                    .to_string(),
                summary_vi:
                    "Chưa có trong danh mục phân loại. Gói chưa rõ KHÔNG mặc định là an toàn."
                        .to_string(),
                impact_en: "Inspect package details and verify purpose before modifying."
                    .to_string(),
                impact_vi: "Kiểm tra thông tin gói và mục đích sử dụng trước khi thao tác."
                    .to_string(),
                dependencies: Vec::new(),
                needed_by: Vec::new(),
            },
        }
    }
}

fn dynamic_lock_reason(
    pkg: &PackageId,
    dyn_snap: &DynamicProtectionSnapshot,
) -> Option<(String, String)> {
    if dyn_snap.is_mdm_owner(pkg) {
        return Some((
            "Locked by Dynamic Protection: active Device Owner / Profile Owner (MDM).".into(),
            "Khóa bởi Bảo vệ động: đang là Device Owner / Profile Owner (MDM).".into(),
        ));
    }
    if dyn_snap.active_launcher.as_ref() == Some(pkg) {
        return Some((
            "Locked by Dynamic Protection: active Home Launcher on this user profile.".into(),
            "Khóa bởi Bảo vệ động: đang là Launcher màn hình chính mặc định.".into(),
        ));
    }
    if dyn_snap.all_launchers.contains(pkg) && dyn_snap.all_launchers.len() <= 1 {
        return Some((
            "Locked by Dynamic Protection: last remaining Home Launcher.".into(),
            "Khóa bởi Bảo vệ động: là Launcher duy nhất còn lại trên máy.".into(),
        ));
    }
    if dyn_snap.active_ime.as_ref() == Some(pkg) {
        return Some((
            "Locked by Dynamic Protection: active default keyboard (IME).".into(),
            "Khóa bởi Bảo vệ động: đang là bàn phím mặc định (IME).".into(),
        ));
    }
    if dyn_snap.enabled_imes.contains(pkg) && dyn_snap.enabled_imes.len() <= 1 {
        return Some((
            "Locked by Dynamic Protection: last remaining enabled keyboard (IME).".into(),
            "Khóa bởi Bảo vệ động: là bàn phím duy nhất đang bật trên máy.".into(),
        ));
    }
    if dyn_snap.active_webview.as_ref() == Some(pkg) {
        return Some((
            "Locked by Dynamic Protection: active system WebView provider.".into(),
            "Khóa bởi Bảo vệ động: đang là nhà cung cấp WebView hệ thống.".into(),
        ));
    }
    if dyn_snap.valid_webviews.contains(pkg) && dyn_snap.valid_webviews.len() <= 1 {
        return Some((
            "Locked by Dynamic Protection: last remaining valid WebView provider.".into(),
            "Khóa bởi Bảo vệ động: là nhà cung cấp WebView hợp lệ duy nhất.".into(),
        ));
    }
    None
}
