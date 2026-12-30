//! APK installation & export, app launch/force-stop/app-info, and curated/custom profile workflows.

use super::DesktopActor;
use super::icon_store::LABEL_PREFERRED_LOCALE;
use crate::dto::{
    ActiveTaskDto, ApkInstallStatusDto, ApkPreInstallCheckDto, DryRunReportDto, DryRunRequestInput,
    ExportApkInput, ExportProfileInput, NoticeDto, PackageStoppedDto, ProfileEvalDto,
    notice_from_export, parse_export_format,
};
use appdock_android::{PackageId, PackageInstallState, inspect_package_details};
use appdock_core::{
    ApkExporter, ApkInstallOptions, ApkInstallOutcome, ApkInstaller, ProfileEngine,
    force_stop_package, launch_package, open_app_info_settings, resolve_curated_profile_candidates,
};
use appdock_safety::PackageAction;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use tokio_util::sync::CancellationToken;

impl DesktopActor {
    pub(super) async fn cmd_preview_curated_profile(
        &mut self,
        profile_id: &str,
        mode: &str,
        downgrade_system_uninstall: bool,
    ) -> Result<DryRunReportDto, String> {
        let cands = resolve_curated_profile_candidates(profile_id, &self.last_packages)?;
        if cands.is_empty() {
            return Err(
                "No matching enabled apps from this profile were found on this device.".into(),
            );
        }
        let items = cands
            .into_iter()
            .map(|(pid, act)| crate::dto::ActionItemInput {
                package_id: pid.as_str().to_string(),
                action: match act {
                    PackageAction::Enable => "enable",
                    PackageAction::UninstallForUser { keep_data: true } => "removeKeepData",
                    PackageAction::UninstallForUser { keep_data: false } => "remove",
                    PackageAction::RestoreExisting => "restore",
                    PackageAction::UninstallSystemUpdate => "resetUpdates",
                    PackageAction::Disable => "disable",
                }
                .to_string(),
            })
            .collect();
        self.cmd_build_dry_run(DryRunRequestInput {
            items,
            mode: mode.to_string(),
            downgrade_system_uninstall,
        })
        .await
    }

    pub(super) async fn cmd_open_app_info(&mut self, package_id: &PackageId) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        let display = self.resolve_display_name(package_id.as_str());
        match open_app_info_settings(
            self.transport.as_ref(),
            &dev.transport_serial,
            package_id,
            uid,
            dev.sdk_int,
            self.view_cancel.clone(),
        )
        .await
        {
            Ok(()) => self.emit(
                "appdock://notice",
                &NoticeDto::info(
                    format!("Opened {display} settings on device."),
                    format!("Đã mở cài đặt của {display} trên thiết bị."),
                ),
            ),
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error(
                    format!("Could not open app settings: {e}"),
                    format!("Không thể mở cài đặt ứng dụng: {e}"),
                ),
            ),
        }
    }

    pub(super) async fn cmd_inspect_apk_for_install(
        &mut self,
        paths: &[PathBuf],
    ) -> Result<ApkPreInstallCheckDto, String> {
        let paths_owned = paths.to_vec();
        let info = tokio::task::spawn_blocking(move || {
            ApkInstaller::inspect_inputs(&paths_owned, LABEL_PREFERRED_LOCALE)
        })
        .await
        .map_err(|e| format!("APK inspection task failed: {e}"))?
        .map_err(|e| e.to_string())?;

        let raw_paths: Vec<String> = paths
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();

        let existing = info.package_id.as_deref().and_then(|pid| {
            self.last_packages
                .iter()
                .find(|p| {
                    p.package_id.as_str() == pid
                        && p.state != PackageInstallState::UninstalledForUser
                })
                .cloned()
        });

        let already_installed = existing.is_some();
        let installed_state = existing.as_ref().map(|p| match p.state {
            PackageInstallState::Enabled => "enabled",
            PackageInstallState::Disabled => "disabled",
            PackageInstallState::UninstalledForUser => "uninstalled",
        });
        let installed_label = existing
            .as_ref()
            .map(|p| self.resolve_display_name(p.package_id.as_str()));

        let mut installed_version_code: Option<u64> = None;
        let mut installed_version_name: Option<String> = None;

        if let (Some(pkg), Some(dev), Some(uid)) = (
            existing.as_ref(),
            self.selected_device.clone(),
            self.selected_user_id,
        ) && let Ok(details) = inspect_package_details(
            self.transport.as_ref(),
            &dev.transport_serial,
            &pkg.package_id,
            uid,
            dev.sdk_int,
            self.view_cancel.clone(),
        )
        .await
        {
            installed_version_code = details.version_code.and_then(|v| u64::try_from(v).ok());
            installed_version_name = details.version_name;
        }

        let comparison = if !already_installed {
            "new_install"
        } else if let (Some(apk_vc), Some(inst_vc)) = (info.version_code, installed_version_code) {
            match apk_vc.cmp(&inst_vc) {
                std::cmp::Ordering::Greater => "upgrade",
                std::cmp::Ordering::Equal => "reinstall",
                std::cmp::Ordering::Less => "downgrade",
            }
        } else {
            "already_installed_unknown_version"
        };

        Ok(ApkPreInstallCheckDto {
            paths: raw_paths,
            source_label: info.source_label,
            split_count: info.split_count,
            total_bytes: info.total_bytes,
            package_id: info.package_id,
            app_label: info.app_label,
            apk_version_code: info.version_code,
            apk_version_name: info.version_name,
            already_installed,
            installed_label,
            installed_state,
            installed_version_code,
            installed_version_name,
            comparison,
        })
    }

    pub(super) async fn cmd_install_apks(
        &mut self,
        paths: &[PathBuf],
        allow_downgrade: bool,
        grant_runtime_permissions: bool,
    ) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        let bundle = match ApkInstaller::prepare_and_validate(paths) {
            Ok(b) => b,
            Err(e) => {
                self.emit(
                    "appdock://notice",
                    &NoticeDto::error(
                        format!("APK validation failed: {e}"),
                        format!("Kiểm tra tệp APK thất bại: {e}"),
                    ),
                );
                return;
            }
        };

        let source_label = bundle.source_label.clone();
        let split_count = bundle.splits.len();
        self.emit(
            "appdock://apk-install",
            &ApkInstallStatusDto::started(source_label.clone(), split_count),
        );
        let cancel = CancellationToken::new();
        self.set_active_batch_cancel(Some(cancel.clone()));
        let res = ApkInstaller::install(
            self.transport.as_ref(),
            &mut self.store,
            &self.locks,
            &dev,
            uid,
            &bundle,
            ApkInstallOptions {
                allow_downgrade,
                grant_runtime_permissions,
                ..ApkInstallOptions::default()
            },
            cancel,
        )
        .await;
        self.set_active_batch_cancel(None);

        match res {
            Ok(rep) => {
                let ok = rep.outcome == ApkInstallOutcome::Succeeded;
                self.emit(
                    "appdock://apk-install",
                    &ApkInstallStatusDto::finished(&rep),
                );
                self.cmd_refresh_history();
                if ok {
                    let view_gen = self.bump_view_generation();
                    self.load_packages_for_current_view(view_gen, uid).await;
                }
            }
            Err(e) => {
                // Emit ONLY `appdock://apk-install` (frontend `onApkInstall` surfaces a single
                // localized error toast; never emit a duplicate `appdock://notice`).
                self.emit(
                    "appdock://apk-install",
                    &ApkInstallStatusDto {
                        running: false,
                        label: Some(source_label),
                        split_count,
                        outcome: Some("failed"),
                        detail: Some(e.to_string()),
                    },
                );
            }
        }
    }

    pub(super) async fn cmd_export_apk(&mut self, input: ExportApkInput) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        let Ok(package_id) = PackageId::parse(&input.package_id) else {
            return;
        };
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "exportingApk",
                subject: Some(package_id.as_str().to_string()),
                busy: true,
            },
        );
        let res = ApkExporter::export_package(
            self.transport.as_ref(),
            &dev,
            uid,
            &package_id,
            Path::new(&input.dest_dir),
            parse_export_format(input.split_folder),
            self.view_cancel.clone(),
        )
        .await;
        self.emit(
            "appdock://task-busy",
            &ActiveTaskDto {
                kind: "exportingApk",
                subject: None,
                busy: false,
            },
        );
        match res {
            Ok(rep) => {
                let display = self.resolve_display_name(&rep.package_id);
                self.emit("appdock://notice", &notice_from_export(&rep, &display));
            }
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error(
                    format!("APK export failed: {e}"),
                    format!("Xuất APK thất bại: {e}"),
                ),
            ),
        }
    }

    pub(super) async fn cmd_launch_package(&mut self, package_id: &PackageId) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        let display = self.resolve_display_name(package_id.as_str());
        match launch_package(
            self.transport.as_ref(),
            &dev,
            uid,
            package_id,
            self.view_cancel.clone(),
        )
        .await
        {
            Ok(_raw_stdout) => self.emit(
                "appdock://notice",
                &NoticeDto::success(
                    format!("Opened {display} on device."),
                    format!("Đã mở {display} trên thiết bị."),
                ),
            ),
            Err(e) => {
                let msg = e.to_string();
                let no_launcher = msg.contains("No launcher")
                    || msg.contains("no launchable")
                    || msg.contains("resolve-activity");
                if no_launcher {
                    self.emit(
                        "appdock://notice",
                        &NoticeDto::info(
                            format!("{display} runs in the background and has no screen to open."),
                            format!("{display} chạy nền và không có giao diện để mở."),
                        ),
                    );
                } else {
                    self.emit(
                        "appdock://notice",
                        &NoticeDto::error(
                            format!("Could not open {display}."),
                            format!("Không thể mở {display} trên điện thoại."),
                        ),
                    );
                }
            }
        }
    }

    pub(super) async fn cmd_force_stop_package(&mut self, package_id: &PackageId) {
        let (Some(dev), Some(uid)) = (self.selected_device.clone(), self.selected_user_id) else {
            return;
        };
        let display = self.resolve_display_name(package_id.as_str());
        match force_stop_package(
            self.transport.as_ref(),
            &dev,
            uid,
            package_id,
            self.view_cancel.clone(),
        )
        .await
        {
            Ok(()) => {
                let view_gen = self.active_view_gen.load(Ordering::SeqCst);
                self.emit(
                    "appdock://package-stopped",
                    &PackageStoppedDto {
                        view_gen,
                        package_id: package_id.as_str().to_string(),
                    },
                );
                self.emit(
                    "appdock://notice",
                    &NoticeDto::success(
                        format!("Stopped {display}."),
                        format!("Đã buộc dừng {display}."),
                    ),
                );
            }
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error(
                    format!("Could not stop {display}: {e}"),
                    format!("Không thể buộc dừng {display}: {e}"),
                ),
            ),
        }
    }

    pub(super) fn cmd_export_profile(&self, input: ExportProfileInput) {
        let Some(dev) = self.selected_device.as_ref() else {
            return;
        };
        let selected_set: Option<BTreeSet<PackageId>> = input.selected_only.map(|list| {
            list.into_iter()
                .filter_map(|s| PackageId::parse(&s).ok())
                .collect()
        });
        let dest = PathBuf::from(&input.dest_path);
        match ProfileEngine::export_from_device_packages(
            &input.name,
            &input.description,
            dev,
            &self.last_packages,
            selected_set.as_ref(),
            PackageAction::Disable,
        )
        .and_then(|profile| {
            let count = profile.entries.len();
            ProfileEngine::save_to_file(&dest, &profile)?;
            Ok(count)
        }) {
            Ok(count) => self.emit(
                "appdock://notice",
                &NoticeDto::success(
                    format!("Saved profile '{}' ({count} apps).", input.name),
                    format!("Đã lưu cấu hình '{}' ({count} ứng dụng).", input.name),
                ),
            ),
            Err(e) => self.emit(
                "appdock://notice",
                &NoticeDto::error(
                    format!("Profile save failed: {e}"),
                    format!("Lưu cấu hình thất bại: {e}"),
                ),
            ),
        }
    }

    pub(super) fn cmd_load_profile(&self, path: &Path) -> Result<ProfileEvalDto, String> {
        let Some(dev) = self.selected_device.as_ref() else {
            return Err("Connect a device first.".into());
        };
        let eval = ProfileEngine::load_from_file(path)
            .and_then(|p| ProfileEngine::evaluate_for_device(&p, dev, &self.last_packages))
            .map_err(|e| format!("Profile load failed: {e}"))?;
        Ok(ProfileEvalDto::from(&eval))
    }
}
