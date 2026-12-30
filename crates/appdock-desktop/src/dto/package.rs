//! Package inventory, details, classification coverage, catalog status, and icon event DTOs.

use super::device::DynamicProtectionDto;
use super::formatting::{
    confidence_str, humanize_package_id, origin_str, source_kind_str, split_summary_urls,
    state_str, tier_str,
};
use appdock_android::{
    AppOpEntry, PackageDetails, PackageStateCounts, PackageStorageBytes, RuntimePermissionState,
    ScannedPackage, StandbyBucket,
};
use appdock_classify::{ClassificationResult, CoverageSummary, InstalledCatalogInfo};
use appdock_core::{AppRiskReport, PackageDependencyReport};
use serde::Serialize;
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CountsDto {
    pub total: usize,
    pub user: usize,
    pub system: usize,
    pub updated_system: usize,
    pub enabled: usize,
    pub disabled: usize,
    pub uninstalled_for_user: usize,
}

impl From<&PackageStateCounts> for CountsDto {
    fn from(c: &PackageStateCounts) -> Self {
        Self {
            total: c.total,
            user: c.user,
            system: c.system,
            updated_system: c.updated_system,
            enabled: c.enabled,
            disabled: c.disabled,
            uninstalled_for_user: c.uninstalled_for_user,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictDto {
    pub resolution_en: String,
    pub resolution_vi: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageRowDto {
    pub package_id: String,
    pub friendly_name: String,
    pub origin: &'static str,
    pub state: &'static str,
    pub has_launcher: bool,
    pub has_leanback_launcher: bool,
    pub base_apk_path: String,
    pub tier: &'static str,
    pub confidence: &'static str,
    pub source_kind: &'static str,
    pub safety_locked: bool,
    pub lock_reason: Option<String>,
    pub summary_en: String,
    pub summary_vi: String,
    pub summary_urls: Vec<String>,
    pub impact_en: String,
    pub impact_vi: String,
    pub needed_by: Vec<String>,
    pub source_label_en: String,
    pub source_label_vi: String,
    pub conflicts: Vec<ConflictDto>,
}

impl PackageRowDto {
    pub fn from_scanned(pkg: &ScannedPackage, cls: &ClassificationResult) -> Self {
        Self::from_scanned_with_label(pkg, cls, None)
    }

    pub fn from_scanned_with_label(
        pkg: &ScannedPackage,
        cls: &ClassificationResult,
        cached_label: Option<&str>,
    ) -> Self {
        let (clean_en, urls_en) = split_summary_urls(&cls.summary_en);
        let (clean_vi, _) = split_summary_urls(&cls.summary_vi);
        let friendly_name = cached_label
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map_or_else(
                || humanize_package_id(pkg.package_id.as_str()),
                ToString::to_string,
            );
        Self {
            package_id: pkg.package_id.as_str().to_string(),
            friendly_name,
            origin: origin_str(pkg.origin),
            state: state_str(pkg.state),
            has_launcher: pkg.has_launcher,
            has_leanback_launcher: pkg.has_leanback_launcher,
            base_apk_path: pkg.base_apk_path.clone(),
            tier: tier_str(cls.tier),
            confidence: confidence_str(cls.confidence),
            source_kind: source_kind_str(&cls.source),
            safety_locked: cls.safety_locked,
            lock_reason: cls.lock_reason.clone(),
            summary_en: clean_en,
            summary_vi: clean_vi,
            summary_urls: urls_en,
            impact_en: cls.impact_en.trim().to_string(),
            impact_vi: cls.impact_vi.trim().to_string(),
            needed_by: cls.needed_by.clone(),
            source_label_en: cls.source.label_en(),
            source_label_vi: cls.source.label_vi(),
            conflicts: cls
                .conflicts
                .iter()
                .map(|c| ConflictDto {
                    resolution_en: c.resolution_en.clone(),
                    resolution_vi: c.resolution_vi.clone(),
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageDetailsDto {
    pub package_id: String,
    pub version_name: Option<String>,
    pub version_code: Option<i64>,
    pub min_sdk: Option<u32>,
    pub target_sdk: Option<u32>,
    pub first_install_time: Option<String>,
    pub total_apk_size_bytes: Option<u64>,
    pub installer_package: Option<String>,
    pub last_update_time: Option<String>,
    pub granted_permissions: Vec<String>,
    pub declared_permissions: Vec<String>,
    pub install_permissions: Vec<String>,
    pub runtime_permissions: Vec<RuntimePermissionState>,
    pub denied_permissions: Vec<String>,
    pub app_ops: Vec<AppOpEntry>,
    pub standby_bucket: Option<StandbyBucket>,
    pub storage_bytes: Option<PackageStorageBytes>,
    pub clear_cache_supported: bool,
    pub deep_sleeping: bool,
    pub disabled_caller: Option<String>,
    pub risk: Option<AppRiskReport>,
    pub tame_level: Option<String>,
    pub dependencies: Option<PackageDependencyReport>,
}

impl PackageDetailsDto {
    pub fn from_details(d: &PackageDetails, sdk_int: u32, risk: Option<AppRiskReport>) -> Self {
        Self::from_details_with_deps(d, sdk_int, risk, None, None)
    }

    pub fn from_details_with_deps(
        d: &PackageDetails,
        sdk_int: u32,
        risk: Option<AppRiskReport>,
        tame_level: Option<String>,
        dependencies: Option<PackageDependencyReport>,
    ) -> Self {
        Self {
            package_id: d.package_id.as_str().to_string(),
            version_name: d.version_name.clone(),
            version_code: d.version_code,
            min_sdk: d.min_sdk,
            target_sdk: d.target_sdk,
            first_install_time: d.first_install_time.clone(),
            total_apk_size_bytes: d.total_apk_size_bytes,
            installer_package: d.installer_package.clone(),
            last_update_time: d.last_update_time.clone(),
            granted_permissions: d.granted_permissions.clone(),
            declared_permissions: d.declared_permissions.clone(),
            install_permissions: d.install_permissions.clone(),
            runtime_permissions: d.runtime_permissions.clone(),
            denied_permissions: d.denied_permissions.clone(),
            app_ops: d.app_ops.clone(),
            standby_bucket: d.standby_bucket,
            storage_bytes: d.storage_bytes,
            clear_cache_supported: sdk_int == 0 || sdk_int >= 33,
            deep_sleeping: d.deep_sleeping,
            disabled_caller: d.disabled_caller.clone(),
            risk,
            tame_level,
            dependencies,
        }
    }
}

impl From<&PackageDetails> for PackageDetailsDto {
    fn from(d: &PackageDetails) -> Self {
        Self::from_details(d, 0, None)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoverageDto {
    pub total_packages: usize,
    pub classified_packages: usize,
    pub unknown_packages: usize,
    pub classified_percent: f64,
    pub recommended: usize,
    pub optional: usize,
    pub advanced: usize,
    pub expert: usize,
    pub unsafe_tier: usize,
    pub conflict_count: usize,
}

impl From<&CoverageSummary> for CoverageDto {
    fn from(c: &CoverageSummary) -> Self {
        Self {
            total_packages: c.total_packages,
            classified_packages: c.classified_packages,
            unknown_packages: c.unknown_packages,
            classified_percent: c.classified_percent(),
            recommended: c.recommended,
            optional: c.optional,
            advanced: c.advanced,
            expert: c.expert,
            unsafe_tier: c.unsafe_tier,
            conflict_count: c.conflict_count,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogInfoDto {
    pub kind: &'static str,
    pub display_name: String,
    pub version: String,
    pub license: String,
    pub entry_count: usize,
    pub enabled: bool,
    pub has_rollback: bool,
    pub sha256_short: String,
    pub signature_en: String,
    pub signature_vi: String,
}

impl From<&InstalledCatalogInfo> for CatalogInfoDto {
    fn from(c: &InstalledCatalogInfo) -> Self {
        let kind = match c.kind {
            appdock_classify::CatalogKind::AppDockCleanRoom => "cleanRoom",
            appdock_classify::CatalogKind::ExternalCommunityUadNg => "externalUadNg",
        };
        Self {
            kind,
            display_name: c.display_name.clone(),
            version: c.version.clone(),
            license: c.license.clone(),
            entry_count: c.entry_count,
            enabled: c.enabled,
            has_rollback: c.has_rollback,
            sha256_short: c.sha256.chars().take(16).collect(),
            signature_en: c.signature_status.label_en(),
            signature_vi: c.signature_status.label_vi(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageStoppedDto {
    pub view_gen: u64,
    pub package_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IconEventDto {
    pub view_gen: u64,
    pub package_id: String,
    pub status: &'static str,
    pub cache_key: Option<String>,
    pub size_bytes: Option<u64>,
    pub app_label: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackagesLoadedDto {
    pub view_gen: u64,
    pub user_id: u32,
    pub rows: Vec<PackageRowDto>,
    pub counts: CountsDto,
    pub dynamic: DynamicProtectionDto,
    pub coverage: CoverageDto,
    pub elapsed_ms: u64,
    pub round_trips: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageDeltaDto {
    pub view_gen: u64,
    pub package_id: String,
    pub present: bool,
    pub origin: Option<&'static str>,
    pub state: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogStatusDto {
    pub installed_catalogs: Vec<CatalogInfoDto>,
    pub updating: bool,
}
