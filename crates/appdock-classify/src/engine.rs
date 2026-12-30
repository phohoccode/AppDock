//! Layered offline Classification Engine enforcing strict safety-first precedence
//! and explicit cross-layer conflict reporting.
//!
//! Precedence order (highest to lowest):
//! 1. Live Dynamic Protection (`DynamicProtectionSnapshot` — Active Launcher/IME/WebView/MDM)
//! 2. Immutable Hard Blocklist (`appdock_safety::hard_block_reason`)
//! 3. AppDock Clean-Room Catalog (`Apache-2.0`, OEM + ROM + SDK specificity)
//! 4. Optional user-imported External UAD-NG Feed (`GPL-3.0`; when enabled, if both Layer 3 & 4
//!    match without a higher-specificity OEM/SDK override, the more conservative tier wins)
//! 5. Fallback `Unknown` (NEVER treated as safe)

use crate::catalog::{CleanRoomCatalog, load_cleanroom_baseline};
use crate::error::ClassifyResult;
use crate::external::ExternalUadFeed;
use crate::types::{
    ClassificationConfidence, ClassificationConflict, ClassificationResult, ClassificationSource,
    ClassificationTier, CoverageSummary,
};
use appdock_android::{DeviceFingerprint, PackageId, RomFamily};
use appdock_safety::{DynamicProtectionSnapshot, hard_block_reason_for_device};

#[derive(Debug, Clone)]
pub struct ClassificationEngine {
    baseline: CleanRoomCatalog,
    external_feed: Option<ExternalUadFeed>,
    external_enabled: bool,
}

impl ClassificationEngine {
    /// Creates an offline engine initialized with the embedded Apache-2.0 clean-room baseline.
    pub fn with_cleanroom_baseline() -> ClassifyResult<Self> {
        Ok(Self {
            baseline: load_cleanroom_baseline()?,
            external_feed: None,
            external_enabled: true,
        })
    }

    pub fn from_catalog(baseline: CleanRoomCatalog) -> Self {
        Self {
            baseline,
            external_feed: None,
            external_enabled: true,
        }
    }

    pub fn set_baseline(&mut self, baseline: CleanRoomCatalog) {
        self.baseline = baseline;
    }

    pub fn set_external_feed(&mut self, feed: Option<ExternalUadFeed>) {
        self.external_feed = feed;
    }

    pub fn set_external_enabled(&mut self, enabled: bool) {
        self.external_enabled = enabled;
    }

    pub fn external_enabled(&self) -> bool {
        self.external_enabled
    }

    pub fn baseline_len(&self) -> usize {
        self.baseline.len()
    }

    pub fn baseline_version(&self) -> &str {
        &self.baseline.catalog_version
    }

    pub fn external_feed_len(&self) -> usize {
        if self.external_enabled {
            self.external_feed.as_ref().map_or(0, ExternalUadFeed::len)
        } else {
            0
        }
    }

    pub fn active_external_feed(&self) -> Option<&ExternalUadFeed> {
        if self.external_enabled {
            self.external_feed.as_ref()
        } else {
            None
        }
    }

    /// Evaluates a single package against all active layers on `(device, dynamic)` and
    /// records any cross-layer classification conflicts transparently.
    pub fn classify(
        &self,
        package_id: &PackageId,
        device: &DeviceFingerprint,
        dynamic: Option<&DynamicProtectionSnapshot>,
    ) -> ClassificationResult {
        let external_hit = self
            .active_external_feed()
            .and_then(|feed| feed.get(package_id.as_str()).map(|e| (feed, e)));

        // LAYER 1: Live Dynamic Protection ALWAYS overrides every catalog rule!
        if let Some(dyn_snap) = dynamic
            && let Some((en_reason, vi_reason)) =
                dynamic_lock_reason(package_id, dyn_snap, device.is_tv_environment())
        {
            let mut conflicts = Vec::new();
            if let Some((feed, ext)) = external_hit
                && ext.tier != ClassificationTier::Unsafe
            {
                conflicts.push(ClassificationConflict {
                    winner_tier: ClassificationTier::Unsafe,
                    winner_source: "Safety Engine (Dynamic Protection)".into(),
                    overridden_tier: ext.tier,
                    overridden_source: format!("{} ({})", feed.source_label, feed.license),
                    resolution_en: "Safety Engine live Dynamic Protection ALWAYS overrides external catalog recommendations.".into(),
                    resolution_vi: "Bảo vệ động trực tiếp của Safety Engine LUÔN ưu tiên cao hơn khuyến nghị từ danh mục ngoài.".into(),
                });
            }
            if let Some(rule) = self.baseline.get(package_id.as_str())
                && rule.default_tier != ClassificationTier::Unsafe
            {
                conflicts.push(ClassificationConflict {
                    winner_tier: ClassificationTier::Unsafe,
                    winner_source: "Safety Engine (Dynamic Protection)".into(),
                    overridden_tier: rule.default_tier,
                    overridden_source: format!("{} ({})", self.baseline.catalog_id, self.baseline.license),
                    resolution_en: "Safety Engine live Dynamic Protection overrides static catalog classification.".into(),
                    resolution_vi: "Bảo vệ động trực tiếp của Safety Engine ghi đè phân loại tĩnh trong danh mục.".into(),
                });
            }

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
                conflicts,
            };
        }

        // LAYER 2: Immutable Hard Blocklist ALWAYS overrides every catalog rule!
        if let Some(reason) = hard_block_reason_for_device(package_id, device) {
            let mut conflicts = Vec::new();
            if let Some((feed, ext)) = external_hit
                && ext.tier != ClassificationTier::Unsafe
            {
                conflicts.push(ClassificationConflict {
                    winner_tier: ClassificationTier::Unsafe,
                    winner_source: "Safety Engine (Immutable Hard Blocklist)".into(),
                    overridden_tier: ext.tier,
                    overridden_source: format!("{} ({})", feed.source_label, feed.license),
                    resolution_en: "Immutable Hard Blocklist ALWAYS overrides external catalog recommendations.".into(),
                    resolution_vi: "Danh sách chặn cứng LUÔN ưu tiên cao hơn khuyến nghị từ danh mục ngoài.".into(),
                });
            }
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
                conflicts,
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
        match (baseline_hit, external_hit) {
            (Some((rule, base_tier, matched_cond, impact_en, impact_vi)), ext_opt) => {
                let mut conflicts = Vec::new();
                let (final_tier, final_source, final_conf) = match ext_opt {
                    Some((feed, ext)) if ext.tier != base_tier => {
                        let base_src =
                            format!("{} ({})", self.baseline.catalog_id, self.baseline.license);
                        let ext_src = format!("{} ({})", feed.source_label, feed.license);
                        if !matched_cond
                            && ext.tier.conservatism_rank() > base_tier.conservatism_rank()
                        {
                            conflicts.push(ClassificationConflict {
                                winner_tier: ext.tier,
                                winner_source: ext_src,
                                overridden_tier: base_tier,
                                overridden_source: base_src,
                                resolution_en: "Conservative conflict resolution: higher-risk external tier won (no OEM/SDK override).".into(),
                                resolution_vi: "Giải quyết xung đột theo hướng bảo thủ: mức rủi ro cao hơn từ danh mục ngoài được chọn.".into(),
                            });
                            (
                                ext.tier,
                                ClassificationSource::ExternalUadNgFeed {
                                    source_label: feed.source_label.clone(),
                                    license: feed.license.clone(),
                                },
                                ClassificationConfidence::Community,
                            )
                        } else {
                            let (res_en, res_vi) = if matched_cond {
                                (
                                    "Device-specific OEM/ROM/SDK clean-room rule took precedence over generic external feed.".into(),
                                    "Luật clean-room đặc thù OEM/ROM/SDK được ưu tiên hơn nguồn cộng đồng chung.".into(),
                                )
                            } else {
                                (
                                    "Conservative conflict resolution: higher-risk clean-room baseline tier preserved.".into(),
                                    "Giải quyết xung đột theo hướng bảo thủ: giữ mức rủi ro cao hơn từ danh mục clean-room.".into(),
                                )
                            };
                            conflicts.push(ClassificationConflict {
                                winner_tier: base_tier,
                                winner_source: base_src,
                                overridden_tier: ext.tier,
                                overridden_source: ext_src,
                                resolution_en: res_en,
                                resolution_vi: res_vi,
                            });
                            (
                                base_tier,
                                ClassificationSource::AppDockCatalog {
                                    catalog_id: self.baseline.catalog_id.clone(),
                                    license: self.baseline.license.clone(),
                                    matched_oem_sdk_rule: matched_cond,
                                },
                                rule.confidence,
                            )
                        }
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
                    conflicts,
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
                impact_en: format!(
                    "Community recommendation (category: {}). Verify before modifying; not a Safety Engine guarantee.",
                    ext.list
                ),
                impact_vi: format!(
                    "Khuyến nghị cộng đồng (nhóm: {}). Kiểm tra kỹ trước khi thao tác; không phải bảo đảm an toàn tuyệt đối.",
                    ext.list
                ),
                dependencies: ext.dependencies.clone(),
                needed_by: ext.needed_by.clone(),
                conflicts: Vec::new(),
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
                conflicts: Vec::new(),
            },
        }
    }

    /// Computes consistent coverage statistics over a slice of already-classified results.
    pub fn summarize_coverage(
        results: &[ClassificationResult],
        rom_family: RomFamily,
    ) -> CoverageSummary {
        let mut s = CoverageSummary {
            total_packages: results.len(),
            ..CoverageSummary::default()
        };
        for r in results {
            let is_oem = is_oem_namespace(r.package_id.as_str(), rom_family);
            if is_oem {
                s.oem_packages_total += 1;
            }
            if r.tier == ClassificationTier::Unknown {
                s.unknown_packages += 1;
            } else {
                s.classified_packages += 1;
                if is_oem {
                    s.oem_packages_classified += 1;
                }
            }
            if r.safety_locked {
                s.safety_locked_packages += 1;
            }
            if !r.conflicts.is_empty() {
                s.conflict_count += 1;
            }
            match r.tier {
                ClassificationTier::Recommended => s.recommended += 1,
                ClassificationTier::Optional => s.optional += 1,
                ClassificationTier::Advanced => s.advanced += 1,
                ClassificationTier::Expert => s.expert += 1,
                ClassificationTier::Unsafe => s.unsafe_tier += 1,
                ClassificationTier::Unknown => {}
            }
            match &r.source {
                ClassificationSource::DynamicProtection => s.dynamic_protection_count += 1,
                ClassificationSource::HardBlocklist => s.hard_blocklist_count += 1,
                ClassificationSource::AppDockCatalog {
                    matched_oem_sdk_rule,
                    ..
                } => {
                    s.cleanroom_match_count += 1;
                    if *matched_oem_sdk_rule {
                        s.cleanroom_oem_sdk_rule_count += 1;
                    }
                }
                ClassificationSource::ExternalUadNgFeed { .. } => s.external_match_count += 1,
                ClassificationSource::Uncataloged => {}
            }
        }
        s
    }
}

pub fn is_oem_namespace(pid: &str, rom: RomFamily) -> bool {
    match rom {
        RomFamily::ColorOs | RomFamily::OxygenOs | RomFamily::RealmeUi => {
            pid.starts_with("com.oppo.")
                || pid.starts_with("com.oplus.")
                || pid.starts_with("com.coloros.")
                || pid.starts_with("com.heytap.")
                || pid.starts_with("com.nearme.")
                || pid.starts_with("com.oneplus.")
                || pid.starts_with("com.realme.")
                || pid == "oplus"
        }
        RomFamily::OneUi => {
            pid.starts_with("com.samsung.")
                || pid.starts_with("com.sec.")
                || pid.starts_with("com.osp.")
        }
        RomFamily::Miui | RomFamily::HyperOs => {
            pid.starts_with("com.miui.")
                || pid.starts_with("com.xiaomi.")
                || pid.starts_with("com.mi.")
                || pid == "miui"
        }
        _ => {
            pid.starts_with("com.oppo.")
                || pid.starts_with("com.oplus.")
                || pid.starts_with("com.coloros.")
                || pid.starts_with("com.heytap.")
                || pid.starts_with("com.samsung.")
                || pid.starts_with("com.miui.")
                || pid.starts_with("com.xiaomi.")
                || pid.starts_with("com.vivo.")
                || pid.starts_with("com.huawei.")
                || pid.starts_with("com.hihonor.")
        }
    }
}

fn dynamic_lock_reason(
    pkg: &PackageId,
    dyn_snap: &DynamicProtectionSnapshot,
    is_tv_env: bool,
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
    if dyn_snap.active_settings.as_ref() == Some(pkg) {
        return Some((
            "Locked by Dynamic Protection: active System Settings app.".into(),
            "Khóa bởi Bảo vệ động: đang là ứng dụng Cài đặt hệ thống.".into(),
        ));
    }
    if is_tv_env {
        if dyn_snap.bluetooth_remote_services.contains(pkg) {
            return Some((
                "Locked by TV Dynamic Protection: Bluetooth / remote control host service.".into(),
                "Khóa bởi Bảo vệ động TV: dịch vụ Bluetooth / điều khiển từ xa thiết yếu.".into(),
            ));
        }
        if dyn_snap.tv_input_services.contains(pkg) {
            return Some((
                "Locked by TV Dynamic Protection: TV Input Framework / HDMI input service.".into(),
                "Khóa bởi Bảo vệ động TV: dịch vụ ngõ vào HDMI / TV Input Framework thiết yếu."
                    .into(),
            ));
        }
        if dyn_snap.setup_wizard_packages.contains(pkg) {
            return Some((
                "Locked by TV Dynamic Protection: Android TV / Google TV Setup Wizard.".into(),
                "Khóa bởi Bảo vệ động TV: trình thiết lập hệ thống Android TV / Google TV.".into(),
            ));
        }
    }
    None
}
