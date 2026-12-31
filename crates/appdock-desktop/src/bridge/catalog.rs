//! Clean-room & optional external UAD-NG catalog management and in-memory reclassification.

use super::DesktopActor;
use crate::dto::{CatalogInfoDto, CatalogStatusDto, CoverageDto, NoticeDto, PackageRowDto};
use appdock_classify::{CatalogManager, ClassificationEngine, OFFICIAL_UAD_NG_JSON_URL};
use std::path::Path;
use std::sync::atomic::Ordering;

impl DesktopActor {
    pub(super) fn current_catalog_status(&self, updating: bool) -> CatalogStatusDto {
        let installed = self
            .catalog_mgr
            .as_ref()
            .map(CatalogManager::installed_catalogs)
            .unwrap_or_default()
            .iter()
            .map(CatalogInfoDto::from)
            .collect();
        CatalogStatusDto {
            installed_catalogs: installed,
            updating,
        }
    }

    pub(super) fn emit_catalog_status(&self, updating: bool) {
        self.emit(
            "appdock://catalog-status",
            &self.current_catalog_status(updating),
        );
    }

    fn reclassify_in_memory(&self) {
        let Some(dev) = self.selected_device.as_ref() else {
            return;
        };
        if self.last_packages.is_empty() {
            return;
        }
        let view_gen = self.active_view_gen.load(Ordering::SeqCst);
        let mut rows = Vec::with_capacity(self.last_packages.len());
        let mut cls_only = Vec::with_capacity(self.last_packages.len());
        for pkg in &self.last_packages {
            let cls = self
                .classify
                .classify(&pkg.package_id, dev, self.last_dynamic.as_ref());
            let cached_lbl = self
                .cached_labels
                .get(pkg.package_id.as_str())
                .map(String::as_str);
            rows.push(PackageRowDto::from_scanned_with_label(
                pkg, &cls, cached_lbl,
            ));
            cls_only.push(cls);
        }
        let coverage = ClassificationEngine::summarize_coverage(&cls_only, dev.rom_family);
        self.emit(
            "appdock://packages-reclassified",
            &serde_json::json!({
                "viewGen": view_gen,
                "rows": rows,
                "coverage": CoverageDto::from(&coverage),
            }),
        );
    }

    pub(super) async fn cmd_download_external_uad(&mut self, consent_acknowledged: bool) {
        let Some(ref mgr) = self.catalog_mgr else {
            return;
        };
        let root_dir = mgr.root_dir().to_path_buf();
        self.emit_catalog_status(true);
        let res = tokio::task::spawn_blocking(move || {
            let mut m = CatalogManager::open(root_dir)?;
            let info =
                m.download_external_uad_https(OFFICIAL_UAD_NG_JSON_URL, consent_acknowledged)?;
            Ok::<_, appdock_classify::ClassifyError>((m, info))
        })
        .await;
        match res {
            Ok(Ok((updated, info))) => {
                self.classify = updated.build_engine();
                self.catalog_mgr = Some(updated);
                self.emit_catalog_status(false);
                self.reclassify_in_memory();
                self.emit(
                    "appdock://notice",
                    &NoticeDto::success(
                        format!("Updated community database ({} apps).", info.entry_count),
                        format!(
                            "Đã cập nhật cơ sở dữ liệu cộng đồng ({} ứng dụng).",
                            info.entry_count
                        ),
                    ),
                );
            }
            Ok(Err(e)) => {
                self.emit_catalog_status(false);
                self.emit(
                    "appdock://notice",
                    &NoticeDto::error_for_action(
                        "Could not download the community database",
                        "Không thể tải cơ sở dữ liệu cộng đồng",
                        e,
                    ),
                );
            }
            Err(e) => {
                self.emit_catalog_status(false);
                self.emit(
                    "appdock://notice",
                    &NoticeDto::error_for_action(
                        "Could not finish updating the community database",
                        "Không thể hoàn tất cập nhật cơ sở dữ liệu cộng đồng",
                        e,
                    ),
                );
            }
        }
    }

    pub(super) fn cmd_import_external_uad(&mut self, path: &Path, license_acknowledged: bool) {
        let Some(ref mut mgr) = self.catalog_mgr else {
            return;
        };
        match mgr.import_external_uad_file(path, license_acknowledged) {
            Ok(info) => {
                self.classify = mgr.build_engine();
                self.emit_catalog_status(false);
                self.reclassify_in_memory();
                self.emit(
                    "appdock://notice",
                    &NoticeDto::success(
                        format!("Imported community database ({} apps).", info.entry_count),
                        format!(
                            "Đã nhập cơ sở dữ liệu cộng đồng ({} ứng dụng).",
                            info.entry_count
                        ),
                    ),
                );
            }
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error_for_action(
                    "Could not import database file",
                    "Không thể nhập tệp dữ liệu",
                    e,
                ),
            ),
        }
    }

    pub(super) fn cmd_set_external_enabled(&mut self, enabled: bool) {
        if let Some(ref mut mgr) = self.catalog_mgr {
            if let Err(e) = mgr.set_external_enabled(enabled) {
                self.emit(
                    "appdock://notice",
                    &NoticeDto::error_for_action(
                        "Could not update community database setting",
                        "Không thể cập nhật tùy chọn cơ sở dữ liệu cộng đồng",
                        e,
                    ),
                );
                return;
            }
            self.classify = mgr.build_engine();
        } else {
            self.classify.set_external_enabled(enabled);
        }
        self.emit_catalog_status(false);
        self.reclassify_in_memory();
    }

    pub(super) fn cmd_rollback_external(&mut self) {
        let Some(ref mut mgr) = self.catalog_mgr else {
            return;
        };
        match mgr.rollback_external_uad() {
            Ok(info) => {
                self.classify = mgr.build_engine();
                self.emit_catalog_status(false);
                self.reclassify_in_memory();
                self.emit(
                    "appdock://notice",
                    &NoticeDto::success(
                        format!("Rolled back database ({} apps).", info.entry_count),
                        format!(
                            "Đã quay lại phiên bản trước ({} ứng dụng).",
                            info.entry_count
                        ),
                    ),
                );
            }
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error_for_action(
                    "Could not roll back to the previous version",
                    "Không thể quay lại phiên bản trước",
                    e,
                ),
            ),
        }
    }

    pub(super) fn cmd_remove_external(&mut self) {
        let Some(ref mut mgr) = self.catalog_mgr else {
            return;
        };
        match mgr.remove_external_uad() {
            Ok(()) => {
                self.classify = mgr.build_engine();
                self.emit_catalog_status(false);
                self.reclassify_in_memory();
                self.emit(
                    "appdock://notice",
                    &NoticeDto::info(
                        "Removed community database; using built-in database only.",
                        "Đã xóa cơ sở dữ liệu cộng đồng; chỉ dùng cơ sở dữ liệu mặc định.",
                    ),
                );
            }
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error_for_action(
                    "Could not remove the community database",
                    "Không thể xóa cơ sở dữ liệu cộng đồng",
                    e,
                ),
            ),
        }
    }
}
