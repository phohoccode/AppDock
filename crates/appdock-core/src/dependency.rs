//! Lazy Dependency Analyzer distinguishing Confirmed Dependency, Potential Dependency,
//! and Unknown edges. Explicitly treats `sharedUserId` as PotentialDependency ONLY.

use appdock_android::{PackageDetails, ScannedPackage};
use appdock_safety::{DynamicProtectionSnapshot, PlanItemRequest};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogDependencyHint {
    pub needed_by: Vec<String>,
    pub verified_source: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DependencyConfidence {
    ConfirmedDependency,
    PotentialDependency,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DependencyDirection {
    DependsOn,
    NeededBy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyEdge {
    pub target_package: String,
    pub direction: DependencyDirection,
    pub confidence: DependencyConfidence,
    pub evidence_kind: String,
    pub reason_en: String,
    pub reason_vi: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageDependencyReport {
    pub package_id: String,
    pub edges: Vec<DependencyEdge>,
}

impl PackageDependencyReport {
    pub fn confirmed_needed_by(&self) -> Vec<String> {
        self.edges
            .iter()
            .filter(|e| {
                e.direction == DependencyDirection::NeededBy
                    && e.confidence == DependencyConfidence::ConfirmedDependency
            })
            .map(|e| e.target_package.clone())
            .collect()
    }
}

/// Analyzes dependencies for `target_pkg` using observed `PackageDetails` (current + any cached
/// peers), scanned device packages, dynamic protection state, and optional catalog hint.
#[allow(clippy::implicit_hasher)]
pub fn analyze_package_dependencies(
    target_pkg: &str,
    target_details: Option<&PackageDetails>,
    peer_details: &HashMap<String, PackageDetails>,
    live_packages: &[ScannedPackage],
    dynamic: Option<&DynamicProtectionSnapshot>,
    catalog_hint: Option<&CatalogDependencyHint>,
) -> PackageDependencyReport {
    let mut edges: Vec<DependencyEdge> = Vec::new();
    let mut seen: BTreeSet<(String, &'static str, &'static str)> = BTreeSet::new();
    let installed_set: BTreeSet<&str> = live_packages
        .iter()
        .map(|p| p.package_id.as_str())
        .collect();

    let mut push_edge = |edge: DependencyEdge| {
        let dir = match edge.direction {
            DependencyDirection::DependsOn => "on",
            DependencyDirection::NeededBy => "by",
        };
        let conf = match edge.confidence {
            DependencyConfidence::ConfirmedDependency => "c",
            DependencyConfidence::PotentialDependency => "p",
            DependencyConfidence::Unknown => "u",
        };
        if seen.insert((edge.target_package.clone(), dir, conf)) {
            edges.push(edge);
        }
    };

    if let Some(det) = target_details {
        // 1. Confirmed: Runtime Resource Overlay (RRO) targetPackage / overlayTarget.
        if let Some(ref ov_target) = det.overlay_target {
            push_edge(DependencyEdge {
                target_package: ov_target.clone(),
                direction: DependencyDirection::DependsOn,
                confidence: DependencyConfidence::ConfirmedDependency,
                evidence_kind: "overlay_target".into(),
                reason_en: format!("Resource overlay targeting '{ov_target}'."),
                reason_vi: format!("Gói giao diện (overlay) gắn trực tiếp vào '{ov_target}'."),
            });
        }

        // 2. Static & required `<uses-library>`: Confirmed if provider package exists, else Unknown.
        for lib in det
            .uses_static_libraries
            .iter()
            .chain(det.uses_libraries.iter())
        {
            if installed_set.contains(lib.as_str()) {
                push_edge(DependencyEdge {
                    target_package: lib.clone(),
                    direction: DependencyDirection::DependsOn,
                    confidence: DependencyConfidence::ConfirmedDependency,
                    evidence_kind: "uses_library".into(),
                    reason_en: format!("Declares required library '{lib}' installed on device."),
                    reason_vi: format!("Khai báo phụ thuộc thư viện '{lib}' đang cài trên máy."),
                });
            } else {
                push_edge(DependencyEdge {
                    target_package: lib.clone(),
                    direction: DependencyDirection::DependsOn,
                    confidence: DependencyConfidence::Unknown,
                    evidence_kind: "unresolved_library".into(),
                    reason_en: format!(
                        "Declares library '{lib}', but its providing package could not be mapped."
                    ),
                    reason_vi: format!(
                        "Khai báo thư viện '{lib}' nhưng chưa xác định được gói cung cấp cụ thể."
                    ),
                });
            }
        }

        // 3. Optional `<uses-library>`: PotentialDependency only.
        for lib in &det.uses_optional_libraries {
            push_edge(DependencyEdge {
                target_package: lib.clone(),
                direction: DependencyDirection::DependsOn,
                confidence: DependencyConfidence::PotentialDependency,
                evidence_kind: "uses_optional_library".into(),
                reason_en: format!("Declares optional library '{lib}'."),
                reason_vi: format!("Khai báo thư viện tùy chọn '{lib}'."),
            });
        }

        // 4. sharedUserId: STRICTLY PotentialDependency (NEVER ConfirmedDependency).
        if let Some(ref suid) = det.shared_user_id {
            for (peer_id, peer_det) in peer_details {
                if peer_id == target_pkg {
                    continue;
                }
                if peer_det.shared_user_id.as_deref() == Some(suid.as_str()) {
                    push_edge(DependencyEdge {
                        target_package: peer_id.clone(),
                        direction: DependencyDirection::NeededBy,
                        confidence: DependencyConfidence::PotentialDependency,
                        evidence_kind: "shared_user_id".into(),
                        reason_en: format!(
                            "Shares Android sharedUserId '{suid}'. Sharing a UID does NOT prove direct runtime dependency, though coupled OEM apps may interact."
                        ),
                        reason_vi: format!(
                            "Dùng chung sharedUserId '{suid}'. Chung UID KHÔNG phải bằng chứng phụ thuộc trực tiếp, nhưng các app cùng bộ của hãng có thể liên kết dữ liệu."
                        ),
                    });
                }
            }
        }
    }

    // 5. Reverse lookup from inspected peer packages (overlayTarget / uses_libraries).
    for (peer_id, peer_det) in peer_details {
        if peer_id == target_pkg {
            continue;
        }
        if peer_det.overlay_target.as_deref() == Some(target_pkg) {
            push_edge(DependencyEdge {
                target_package: peer_id.clone(),
                direction: DependencyDirection::NeededBy,
                confidence: DependencyConfidence::ConfirmedDependency,
                evidence_kind: "overlay_target".into(),
                reason_en: format!("Overlay '{peer_id}' targets this package."),
                reason_vi: format!("Gói overlay '{peer_id}' phụ thuộc vào gói này."),
            });
        }
        if peer_det
            .uses_static_libraries
            .iter()
            .any(|l| l == target_pkg)
            || peer_det.uses_libraries.iter().any(|l| l == target_pkg)
        {
            push_edge(DependencyEdge {
                target_package: peer_id.clone(),
                direction: DependencyDirection::NeededBy,
                confidence: DependencyConfidence::ConfirmedDependency,
                evidence_kind: "uses_library".into(),
                reason_en: format!("Package '{peer_id}' declares library '{target_pkg}'."),
                reason_vi: format!("Ứng dụng '{peer_id}' khai báo dùng thư viện '{target_pkg}'."),
            });
        }
    }

    // 6. Verified catalog `needed_by` hints (Confirmed for clean-room verified/enforced, Potential for community).
    if let Some(hint) = catalog_hint {
        for dep in &hint.needed_by {
            let conf = if hint.verified_source {
                DependencyConfidence::ConfirmedDependency
            } else {
                DependencyConfidence::PotentialDependency
            };
            push_edge(DependencyEdge {
                target_package: dep.clone(),
                direction: DependencyDirection::NeededBy,
                confidence: conf,
                evidence_kind: if hint.verified_source {
                    "verified_catalog".into()
                } else {
                    "community_catalog".into()
                },
                reason_en: "Catalog dependency reference.".into(),
                reason_vi: "Tham chiếu phụ thuộc từ từ điển phân loại.".into(),
            });
        }
    }

    drop(push_edge);

    // 7. Active dynamic system role signal if `target_details` was absent.
    if target_details.is_none() && edges.is_empty() {
        let is_dynamic_role = dynamic.is_some_and(|d| {
            d.active_launcher
                .as_ref()
                .map(appdock_android::PackageId::as_str)
                == Some(target_pkg)
                || d.active_ime
                    .as_ref()
                    .map(appdock_android::PackageId::as_str)
                    == Some(target_pkg)
                || d.active_webview
                    .as_ref()
                    .map(appdock_android::PackageId::as_str)
                    == Some(target_pkg)
        });
        if !is_dynamic_role {
            edges.push(DependencyEdge {
                target_package: target_pkg.to_string(),
                direction: DependencyDirection::DependsOn,
                confidence: DependencyConfidence::Unknown,
                evidence_kind: "uninspected".into(),
                reason_en: "Package manifest dependencies have not been inspected yet.".into(),
                reason_vi: "Chưa kiểm tra chi tiết phụ thuộc trong manifest của gói này.".into(),
            });
        }
    }

    PackageDependencyReport {
        package_id: target_pkg.to_string(),
        edges,
    }
}

/// Populates `PlanItemRequest.known_needed_by` strictly from `ConfirmedDependency` edges
/// (never treating `sharedUserId` / `PotentialDependency` as a confirmed direct dependency).
#[allow(clippy::implicit_hasher)]
pub fn enrich_plan_requests_with_dependencies(
    items: &mut [PlanItemRequest],
    peer_details: &HashMap<String, PackageDetails>,
    live_packages: &[ScannedPackage],
    dynamic: Option<&DynamicProtectionSnapshot>,
    catalog_hints: &HashMap<String, CatalogDependencyHint>,
) {
    for item in items {
        let pid = item.package_id.as_str();
        let report = analyze_package_dependencies(
            pid,
            peer_details.get(pid),
            peer_details,
            live_packages,
            dynamic,
            catalog_hints.get(pid),
        );
        for dep in report.confirmed_needed_by() {
            if !item.known_needed_by.iter().any(|d| d == &dep) {
                item.known_needed_by.push(dep);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use appdock_android::{PackageId, PackageInstallState, PackageOrigin, parse_dumpsys_package};

    #[test]
    fn shared_user_id_is_potential_only_while_overlay_is_confirmed() {
        let ov_pid = PackageId::parse("com.vendor.overlay").unwrap();
        let sys_pid = PackageId::parse("com.android.systemui").unwrap();
        let peer_pid = PackageId::parse("com.vendor.sibling").unwrap();

        let ov_det = parse_dumpsys_package(
            &ov_pid,
            0,
            "Packages:\n  Package [com.vendor.overlay] (1):\n    overlayTarget=com.android.systemui\n    sharedUser=SharedUserSetting{1 com.vendor.uid/1000}\n",
            vec![],
        );
        let peer_det = parse_dumpsys_package(
            &peer_pid,
            0,
            "Packages:\n  Package [com.vendor.sibling] (2):\n    sharedUser=SharedUserSetting{1 com.vendor.uid/1000}\n",
            vec![],
        );

        let mut peers = HashMap::new();
        peers.insert(ov_pid.as_str().to_string(), ov_det.clone());
        peers.insert(peer_pid.as_str().to_string(), peer_det);

        let live = vec![
            ScannedPackage {
                package_id: ov_pid.clone(),
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk_path: "/system/app/ov.apk".into(),
                has_launcher: false,
                has_leanback_launcher: false,
                apk_size_bytes: None,
            },
            ScannedPackage {
                package_id: sys_pid.clone(),
                origin: PackageOrigin::System,
                state: PackageInstallState::Enabled,
                base_apk_path: "/system/priv-app/sys.apk".into(),
                has_launcher: false,
                has_leanback_launcher: false,
                apk_size_bytes: None,
            },
        ];

        let ov_rep =
            analyze_package_dependencies(ov_pid.as_str(), Some(&ov_det), &peers, &live, None, None);
        let overlay_edge = ov_rep
            .edges
            .iter()
            .find(|e| e.target_package == "com.android.systemui")
            .unwrap();
        assert_eq!(
            overlay_edge.confidence,
            DependencyConfidence::ConfirmedDependency
        );

        let suid_edge = ov_rep
            .edges
            .iter()
            .find(|e| e.target_package == "com.vendor.sibling")
            .unwrap();
        assert_eq!(
            suid_edge.confidence,
            DependencyConfidence::PotentialDependency
        );
        assert_eq!(ov_rep.confirmed_needed_by(), Vec::<String>::new());
    }
}
