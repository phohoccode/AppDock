//! Built-in curated, clean-room (`Apache-2.0`) cleanup profile templates.
//!
//! Selecting a curated profile NEVER mutates the device automatically: it produces
//! candidate requests that MUST pass through `DryRunPlanner` -> `SafetyEngine` ->
//! `ReviewChangesModal` -> explicit user confirmation.

use appdock_android::{DeviceFingerprint, PackageId, RomFamily, ScannedPackage};
use appdock_safety::PackageAction;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CuratedProfileSummary {
    pub id: &'static str,
    pub version: &'static str,
    pub name_en: &'static str,
    pub name_vi: &'static str,
    pub description_en: &'static str,
    pub description_vi: &'static str,
    pub risk_note_en: &'static str,
    pub risk_note_vi: &'static str,
    pub provenance: &'static str,
    pub target_rom: Option<&'static str>,
    pub candidate_count: usize,
    pub matched_on_device: usize,
    pub matched_packages: Vec<String>,
}

struct CuratedTemplate {
    id: &'static str,
    name_en: &'static str,
    name_vi: &'static str,
    description_en: &'static str,
    description_vi: &'static str,
    risk_note_en: &'static str,
    risk_note_vi: &'static str,
    target_rom: Option<RomFamily>,
    packages: &'static [&'static str],
}

const TEMPLATES: &[CuratedTemplate] = &[
    CuratedTemplate {
        id: "minimal-cleanup",
        name_en: "Minimal Cleanup",
        name_vi: "Dọn gọn cơ bản",
        description_en: "Low-risk diagnostic, easter egg, and unused partner preload stubs.",
        description_vi: "Các gói chẩn đoán ít dùng, Easter Egg và gói cài sẵn đối tác rủi ro thấp.",
        risk_note_en: "Low risk (Disable preferred). Always verify the Dry Run list.",
        risk_note_vi: "Rủi ro thấp (ưu tiên Tắt). Luôn xem lại danh sách trước khi chạy.",
        target_rom: None,
        packages: &[
            "com.android.egg",
            "com.android.dreams.basic",
            "com.android.dreams.phototable",
            "com.android.traceur",
            "com.android.providers.partnerbookmarks",
            "com.facebook.system",
            "com.facebook.appmanager",
            "com.facebook.services",
            "com.netflix.partner.activation",
            "com.google.android.feedback",
            "com.google.android.printservice.recommendation",
        ],
    },
    CuratedTemplate {
        id: "ads-and-tracking",
        name_en: "Ads & Tracking",
        name_vi: "Quảng cáo & Theo dõi",
        description_en: "Common preinstalled advertising, analytics, and telemetry services across OEMs.",
        description_vi: "Các dịch vụ quảng cáo, thống kê và theo dõi cài sẵn phổ biến trên nhiều hãng.",
        risk_note_en: "Low-Moderate risk. Always check OEM system dependencies before applying.",
        risk_note_vi: "Rủi ro thấp-trung bình. Kiểm tra kỹ trước khi áp dụng.",
        target_rom: None,
        packages: &[
            "com.miui.msa.global",
            "com.miui.analytics",
            "com.miui.daemon",
            "com.xiaomi.joyose",
            "com.samsung.android.rubin.app",
            "com.samsung.android.mapsagent",
            "com.heytap.pictorial",
            "com.oplus.statistics.rom",
            "com.coloros.gamespace",
            "com.oplus.logkit",
            "com.oplus.crashbox",
            "com.oppo.logkit",
            "com.qualcomm.qti.telemetry",
            "com.google.android.adservices.api",
            "com.android.adservices.api",
            "com.aura.oobe.dish",
            "com.ironsource.appcloud.oobe",
        ],
    },
    CuratedTemplate {
        id: "preinstalled-social",
        name_en: "Preinstalled Social Apps",
        name_vi: "Mạng xã hội cài sẵn",
        description_en: "Optional social & partner stub apps often preloaded by manufacturers.",
        description_vi: "Ứng dụng mạng xã hội và đối tác cài sẵn không bắt buộc.",
        risk_note_en: "Disable or uninstall only apps you do not actively use.",
        risk_note_vi: "Chỉ tắt hoặc gỡ những ứng dụng bạn không dùng.",
        target_rom: None,
        packages: &[
            "com.facebook.system",
            "com.facebook.appmanager",
            "com.facebook.services",
            "com.facebook.katana",
            "com.instagram.android",
            "com.zhiliaoapp.musically",
            "com.ss.android.ugc.trill",
            "com.netflix.mediaclient",
            "com.netflix.partner.activation",
            "com.linkedin.android",
            "com.spotify.music",
        ],
    },
    CuratedTemplate {
        id: "carrier-apps",
        name_en: "Carrier Apps",
        name_vi: "Ứng dụng nhà mạng",
        description_en: "Carrier bloatware, promotional hubs, and installer stubs.",
        description_vi: "Ứng dụng quảng bá, tiện ích và gói cài thêm từ nhà mạng.",
        risk_note_en: "Skip any app needed for your carrier account, billing, or VoWiFi.",
        risk_note_vi: "Bỏ qua nếu bạn cần ứng dụng đó để quản lý SIM hoặc gói cước.",
        target_rom: None,
        packages: &[
            "com.vzw.hss.myverizon",
            "com.verizon.mips.services",
            "com.att.dh",
            "com.att.iqi",
            "com.tmobile.pr.adapt",
            "com.tmobile.services.nameid",
            "com.orange.aura.oobe",
            "com.sfr.android.sfrjeux",
            "com.vodafone.mcare",
            "de.telekom.tsc",
        ],
    },
    CuratedTemplate {
        id: "oem-optional",
        name_en: "OEM Optional Apps",
        name_vi: "Ứng dụng hãng không bắt buộc",
        description_en: "Optional duplicate OEM utilities (stores, browsers, games, feedback apps).",
        description_vi: "Các ứng dụng trùng lặp không bắt buộc của hãng (cửa hàng, trình duyệt, trò chơi).",
        risk_note_en: "Keep any OEM store/cloud/theme app you personally rely on.",
        risk_note_vi: "Giữ lại nếu bạn vẫn dùng cửa hàng, đám mây hoặc chủ đề của hãng.",
        target_rom: None,
        packages: &[
            "com.heytap.market",
            "com.heytap.browser",
            "com.heytap.mall",
            "com.nearme.gamecenter",
            "com.oplus.games",
            "com.oplus.themestore",
            "com.samsung.android.bixby.agent",
            "com.samsung.android.app.tips",
            "com.samsung.android.game.gamehome",
            "com.miui.videoplayer",
            "com.miui.player",
            "com.mi.globalbrowser",
            "com.vivo.appstore",
            "com.vivo.browser",
        ],
    },
    CuratedTemplate {
        id: "coloros-minimal",
        name_en: "ColorOS / Realme UI Minimal",
        name_vi: "ColorOS / Realme UI Tối giản",
        description_en: "Conservative cleanup list tailored for OPPO ColorOS, Realme UI & OxygenOS.",
        description_vi: "Danh sách dọn nhẹ an toàn cho OPPO ColorOS, Realme UI & OxygenOS.",
        risk_note_en: "Validated read-only ruleset; always review Disable preview carefully.",
        risk_note_vi: "Luôn kiểm tra kỹ danh sách xem trước trước khi tắt.",
        target_rom: Some(RomFamily::ColorOs),
        packages: &[
            "com.heytap.pictorial",
            "com.oplus.statistics.rom",
            "com.oplus.crashbox",
            "com.oplus.logkit",
            "com.oppo.logkit",
            "com.nearme.gamecenter",
            "com.heytap.mall",
            "com.coloros.smartdrive",
            "com.coloros.karaoke",
            "com.coloros.floatassistant",
            "com.oplus.eid",
            "com.oplus.postmanservice",
            "com.facebook.system",
            "com.facebook.appmanager",
            "com.facebook.services",
        ],
    },
    CuratedTemplate {
        id: "oneui-minimal",
        name_en: "Samsung One UI Minimal",
        name_vi: "Samsung One UI Tối giản",
        description_en: "Conservative cleanup list for optional Samsung One UI telemetry & promo apps.",
        description_vi: "Danh sách dọn nhẹ các gói thống kê và gợi ý không bắt buộc trên Samsung One UI.",
        risk_note_en: "Never touches Knox core, Samsung Account, Wallet, or Dialer.",
        risk_note_vi: "Không động đến Knox lõi, Tài khoản Samsung, Ví hoặc Cuộc gọi.",
        target_rom: Some(RomFamily::OneUi),
        packages: &[
            "com.samsung.android.rubin.app",
            "com.samsung.android.mapsagent",
            "com.samsung.android.app.tips",
            "com.samsung.android.kidsinstaller",
            "com.samsung.android.aremoji",
            "com.samsung.android.ardrawing",
            "com.samsung.android.arzone",
            "com.samsung.android.game.gametools",
            "com.samsung.android.game.gamehome",
            "com.samsung.android.app.spage",
            "com.samsung.android.bixby.wakeup",
            "com.facebook.system",
            "com.facebook.appmanager",
            "com.facebook.services",
        ],
    },
    CuratedTemplate {
        id: "hyperos-minimal",
        name_en: "Xiaomi MIUI / HyperOS Minimal",
        name_vi: "Xiaomi MIUI / HyperOS Tối giản",
        description_en: "Common Xiaomi ad/analytics daemons and optional media apps.",
        description_vi: "Các dịch vụ quảng cáo, thống kê và app giải trí phụ phổ biến trên Xiaomi.",
        risk_note_en: "Never touches MiuiHome, Security Center, or SystemUI.",
        risk_note_vi: "Không động đến Màn hình chính, Bảo mật hoặc SystemUI.",
        target_rom: Some(RomFamily::HyperOs),
        packages: &[
            "com.miui.msa.global",
            "com.miui.analytics",
            "com.miui.daemon",
            "com.xiaomi.joyose",
            "com.miui.bugreport",
            "com.miui.yellowpage",
            "com.miui.videoplayer",
            "com.miui.player",
            "com.mi.globalbrowser",
            "com.xiaomi.glgm",
            "com.xiaomi.mipicks",
            "com.miui.android.fashiongallery",
        ],
    },
    CuratedTemplate {
        id: "pixel-aosp-minimal",
        name_en: "Pixel / AOSP Minimal",
        name_vi: "Pixel / AOSP Tối giản",
        description_en: "Light cleanup for stock Android & Pixel devices.",
        description_vi: "Dọn nhẹ cho máy Google Pixel và Android gốc (AOSP).",
        risk_note_en: "Preserves Google Play Services, Pixel Launcher, and emergency services.",
        risk_note_vi: "Giữ nguyên Dịch vụ Google Play, Launcher và cảnh báo khẩn cấp.",
        target_rom: Some(RomFamily::Pixel),
        packages: &[
            "com.android.egg",
            "com.android.dreams.basic",
            "com.android.dreams.phototable",
            "com.android.traceur",
            "com.android.bookmarkprovider",
            "com.google.android.feedback",
            "com.google.android.apps.wellbeing",
            "com.google.android.apps.tips",
            "com.google.android.apps.podcasts",
            "com.google.android.apps.magazines",
        ],
    },
];

/// Lists curated clean-room cleanup profiles with live matched counts on the active device.
pub fn list_curated_profiles(
    device: Option<&DeviceFingerprint>,
    live_packages: &[ScannedPackage],
) -> Vec<CuratedProfileSummary> {
    let installed: HashSet<&str> = live_packages
        .iter()
        .filter(|p| p.state == appdock_android::PackageInstallState::Enabled)
        .map(|p| p.package_id.as_str())
        .collect();

    let _dev_rom = device.map(|d| d.rom_family);

    TEMPLATES
        .iter()
        .map(|tpl| {
            let matched: Vec<String> = tpl
                .packages
                .iter()
                .copied()
                .filter(|p| installed.contains(p))
                .map(ToString::to_string)
                .collect();
            let target_rom = tpl.target_rom.map(|r| match r {
                RomFamily::ColorOs | RomFamily::RealmeUi | RomFamily::OxygenOs => {
                    "ColorOS / Realme UI"
                }
                RomFamily::OneUi => "One UI",
                RomFamily::Miui | RomFamily::HyperOs => "MIUI / HyperOS",
                RomFamily::Pixel => "Pixel / AOSP",
                _ => "Generic",
            });
            CuratedProfileSummary {
                id: tpl.id,
                version: "2026.12.1",
                name_en: tpl.name_en,
                name_vi: tpl.name_vi,
                description_en: tpl.description_en,
                description_vi: tpl.description_vi,
                risk_note_en: tpl.risk_note_en,
                risk_note_vi: tpl.risk_note_vi,
                provenance: "AppDock Clean-Room (Apache-2.0)",
                target_rom,
                candidate_count: tpl.packages.len(),
                matched_on_device: matched.len(),
                matched_packages: matched,
            }
        })
        .collect()
}

/// Returns candidate `(PackageId, PackageAction::Disable)` pairs for a curated profile ID.
/// Always defaults to conservative `Disable`; callers MUST run `DryRunPlanner`.
pub fn resolve_curated_profile_candidates(
    profile_id: &str,
    live_packages: &[ScannedPackage],
) -> Result<Vec<(PackageId, PackageAction)>, String> {
    let tpl = TEMPLATES
        .iter()
        .find(|t| t.id == profile_id)
        .ok_or_else(|| format!("Unknown curated profile '{profile_id}'"))?;
    let enabled: HashSet<&str> = live_packages
        .iter()
        .filter(|p| p.state == appdock_android::PackageInstallState::Enabled)
        .map(|p| p.package_id.as_str())
        .collect();
    Ok(tpl
        .packages
        .iter()
        .filter(|p| enabled.contains(**p))
        .filter_map(|p| {
            PackageId::parse(p)
                .ok()
                .map(|pid| (pid, PackageAction::Disable))
        })
        .collect())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use appdock_android::{PackageInstallState, PackageOrigin};

    #[test]
    fn lists_all_nine_curated_profiles_and_matches_enabled_packages() {
        let live = vec![ScannedPackage {
            package_id: PackageId::parse("com.android.egg").unwrap(),
            origin: PackageOrigin::System,
            state: PackageInstallState::Enabled,
            base_apk_path: "/system/app/Egg/Egg.apk".into(),
            apk_size_bytes: None,
            has_launcher: false,
            has_leanback_launcher: false,
        }];
        let list = list_curated_profiles(None, &live);
        assert_eq!(list.len(), 9);
        let minimal = list.iter().find(|p| p.id == "minimal-cleanup").unwrap();
        assert_eq!(minimal.matched_on_device, 1);
        assert_eq!(minimal.matched_packages, vec!["com.android.egg"]);

        let cands = resolve_curated_profile_candidates("minimal-cleanup", &live).unwrap();
        assert_eq!(cands.len(), 1);
        assert_eq!(cands[0].1, PackageAction::Disable);
    }
}
