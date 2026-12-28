//! UI view state, precomputed filter/sort index (never clones full list per frame),
//! and event reducer enforcing stale `view_gen` filtering.

use crate::backend::{OperationHistoryEntry, PackageRowView, UiEvent};
use crate::i18n::Language;
use crate::theme::ThemeMode;
use appdock_adb::AdbServerInfo;
use appdock_android::{
    AndroidUser, DeviceFingerprint, LogicalDevice, PackageDetails, PackageId, PackageInstallState,
    PackageOrigin, PackageStateCounts,
};
use appdock_classify::{
    ClassificationEngine, ClassificationTier, CoverageSummary, InstalledCatalogInfo,
};
use appdock_core::{
    ApkExportReport, ApkInstallReport, BatchExecutionReport, DryRunReport, ProfileEvaluation,
    SinglePackageLiveState, SnapshotDiff, UndoPlanProposal,
};
use appdock_safety::{DynamicProtectionSnapshot, SafetyMode, UserAcknowledgments};
use appdock_store::PackageStateSnapshot;
use std::collections::{BTreeSet, HashMap};

/// 4 clean Apple-style top-level navigation spaces.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NavTab {
    #[default]
    Apps,
    Recovery,
    Profiles,
    Settings,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CategoryFilter {
    #[default]
    All,
    SafeToClean,
    User,
    System,
    UpdatedSystem,
    Disabled,
    UninstalledForUser,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SortColumn {
    #[default]
    PackageId,
    Origin,
    State,
    Tier,
}

#[derive(Debug, Clone, Default)]
pub struct DryRunModalState {
    pub report: Option<DryRunReport>,
    pub ack: UserAcknowledgments,
    pub capture_snapshot_first: bool,
    pub show_adb_commands: bool,
}

/// Debug-safe wrapper around `egui::TextureHandle` so `AppState` keeps `#[derive(Debug)]`.
#[derive(Clone)]
pub struct CachedIconTexture(pub egui::TextureHandle);

impl std::fmt::Debug for CachedIconTexture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("CachedIconTexture")
            .field(&self.0.resolution())
            .finish()
    }
}

#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)]
pub struct AppState {
    pub lang: Language,
    pub theme: ThemeMode,
    pub active_tab: NavTab,
    pub safety_mode: SafetyMode,
    pub downgrade_system_uninstall_in_safe: bool,

    // Server & device state
    pub server_info: Option<AdbServerInfo>,
    pub devices: Vec<LogicalDevice>,
    pub unauthorized_serials: Vec<String>,
    pub active_device: Option<DeviceFingerprint>,
    pub users: Vec<AndroidUser>,
    pub active_user_id: Option<u32>,
    pub active_view_gen: u64,
    pub active_session_gen: u64,
    pub unresolved_journal_count: usize,

    // Package list + cached filtered/sorted indices (O(visible) virtualized rendering)
    pub rows: Vec<PackageRowView>,
    pub filtered_indices: Vec<usize>,
    pub filter_dirty: bool,
    pub counts: PackageStateCounts,
    pub dynamic_protections: Option<DynamicProtectionSnapshot>,
    pub last_scan_ms: Option<u64>,
    pub last_scan_round_trips: Option<u32>,
    pub loading_packages: bool,

    // Search / Filter / Sort
    pub search_query: String,
    pub category_filter: CategoryFilter,
    pub tier_filters: [bool; 6],
    pub show_advanced_filters: bool,
    pub sort_col: SortColumn,
    pub sort_asc: bool,

    // Selection, Inspector & Hybrid App Icons (LRU cached on disk, lazy GPU textures)
    pub selected_packages: BTreeSet<PackageId>,
    pub focused_package: Option<PackageId>,
    pub details_cache: HashMap<PackageId, PackageDetails>,
    pub inspecting_packages: BTreeSet<PackageId>,
    pub inspector_open: bool,
    pub icon_textures: HashMap<PackageId, CachedIconTexture>,
    pub pending_icon_uploads: Vec<(PackageId, u32, u32, Vec<u8>)>,
    pub requested_icons: BTreeSet<PackageId>,
    pub unavailable_icons: BTreeSet<PackageId>,
    pub too_large_icons: HashMap<PackageId, u64>,

    // Dry Run, Batch execution, APK Install/Export, Profiles, History & Recovery Center
    pub dry_run_loading: bool,
    pub dry_run_modal: DryRunModalState,
    pub batch_running: bool,
    pub batch_total_steps: usize,
    pub last_batch_report: Option<BatchExecutionReport>,
    pub apk_install_running: bool,
    pub last_install_report: Option<ApkInstallReport>,
    pub last_export_report: Option<ApkExportReport>,
    pub active_profile_eval: Option<ProfileEvaluation>,
    pub profile_name_input: String,
    pub profile_desc_input: String,
    pub active_snapshot_diff: Option<SnapshotDiff>,
    pub active_undo_proposal: Option<UndoPlanProposal>,
    pub history_operations: Vec<OperationHistoryEntry>,
    pub snapshots: Vec<PackageStateSnapshot>,

    // Catalog & Wireless inputs
    pub baseline_rules: usize,
    pub baseline_version: String,
    pub external_rules: usize,
    pub external_label: Option<String>,
    pub installed_catalogs: Vec<InstalledCatalogInfo>,
    pub coverage: CoverageSummary,
    pub catalog_updating: bool,
    pub external_license_ack: bool,
    pub wifi_connect_input: String,
    pub wifi_pair_endpoint: String,
    pub wifi_pair_code: String,

    // Banners
    pub status_banner: Option<String>,
    pub error_banner: Option<String>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            lang: Language::English,
            theme: ThemeMode::Light,
            active_tab: NavTab::Apps,
            safety_mode: SafetyMode::Safe,
            downgrade_system_uninstall_in_safe: true,
            server_info: None,
            devices: Vec::new(),
            unauthorized_serials: Vec::new(),
            active_device: None,
            users: Vec::new(),
            active_user_id: None,
            active_view_gen: 0,
            active_session_gen: 0,
            unresolved_journal_count: 0,
            rows: Vec::new(),
            filtered_indices: Vec::new(),
            filter_dirty: true,
            counts: PackageStateCounts::default(),
            dynamic_protections: None,
            last_scan_ms: None,
            last_scan_round_trips: None,
            loading_packages: false,
            search_query: String::new(),
            category_filter: CategoryFilter::All,
            tier_filters: [true; 6],
            show_advanced_filters: false,
            sort_col: SortColumn::PackageId,
            sort_asc: true,
            selected_packages: BTreeSet::new(),
            focused_package: None,
            details_cache: HashMap::new(),
            inspecting_packages: BTreeSet::new(),
            inspector_open: true,
            icon_textures: HashMap::new(),
            pending_icon_uploads: Vec::new(),
            requested_icons: BTreeSet::new(),
            unavailable_icons: BTreeSet::new(),
            too_large_icons: HashMap::new(),
            dry_run_loading: false,
            dry_run_modal: DryRunModalState {
                capture_snapshot_first: true,
                ..DryRunModalState::default()
            },
            batch_running: false,
            batch_total_steps: 0,
            last_batch_report: None,
            apk_install_running: false,
            last_install_report: None,
            last_export_report: None,
            active_profile_eval: None,
            profile_name_input: "My App Cleanup".into(),
            profile_desc_input: String::new(),
            active_snapshot_diff: None,
            active_undo_proposal: None,
            history_operations: Vec::new(),
            snapshots: Vec::new(),
            baseline_rules: 0,
            baseline_version: String::new(),
            external_rules: 0,
            external_label: None,
            installed_catalogs: Vec::new(),
            coverage: CoverageSummary::default(),
            catalog_updating: false,
            external_license_ack: false,
            wifi_connect_input: String::new(),
            wifi_pair_endpoint: String::new(),
            wifi_pair_code: String::new(),
            status_banner: None,
            error_banner: None,
        }
    }
}

impl AppState {
    /// Applies a backend event while strictly dropping stale `view_gen` responses.
    pub fn apply_event(&mut self, ev: UiEvent) {
        match ev {
            UiEvent::ServerReady(info) => {
                self.server_info = Some(info);
            }
            UiEvent::DevicesUpdated {
                devices,
                unauthorized_serials,
            } => {
                self.devices = devices;
                self.unauthorized_serials = unauthorized_serials;
            }
            UiEvent::DeviceDisconnected => {
                self.active_device = None;
                self.users.clear();
                self.active_user_id = None;
                self.rows.clear();
                self.filtered_indices.clear();
                self.counts = PackageStateCounts::default();
                self.dynamic_protections = None;
                self.selected_packages.clear();
                self.focused_package = None;
                self.details_cache.clear();
                self.inspecting_packages.clear();
                self.clear_icon_memory_state();
                self.dry_run_loading = false;
                self.dry_run_modal.report = None;
                self.loading_packages = false;
                self.filter_dirty = true;
            }
            UiEvent::DeviceSelected {
                view_gen,
                session_gen,
                device,
                users,
                preferred_user_id,
                unresolved_journal_count,
            } => {
                if view_gen < self.active_view_gen {
                    return;
                }
                self.active_view_gen = view_gen;
                self.active_session_gen = session_gen;
                self.active_device = Some(device);
                self.users = users;
                self.active_user_id = preferred_user_id;
                self.unresolved_journal_count = unresolved_journal_count;
                self.rows.clear();
                self.filtered_indices.clear();
                self.selected_packages.clear();
                self.focused_package = None;
                self.details_cache.clear();
                self.inspecting_packages.clear();
                self.clear_icon_memory_state();
                self.dry_run_modal.report = None;
                self.active_profile_eval = None;
                self.active_snapshot_diff = None;
                self.active_undo_proposal = None;
                self.loading_packages = preferred_user_id.is_some();
                self.dry_run_loading = false;
                self.filter_dirty = true;
            }
            UiEvent::PackagesLoaded {
                view_gen,
                user_id,
                rows,
                counts,
                dynamic,
                elapsed_ms,
                round_trips,
            } => {
                if view_gen < self.active_view_gen {
                    return;
                }
                self.active_view_gen = view_gen;
                self.active_user_id = Some(user_id);
                self.rows = rows;
                self.counts = counts;
                self.dynamic_protections = Some(dynamic);
                self.last_scan_ms = Some(elapsed_ms);
                self.last_scan_round_trips = Some(round_trips);
                self.loading_packages = false;
                self.recompute_coverage();
                self.selected_packages
                    .retain(|id| self.rows.iter().any(|r| &r.package.package_id == id));
                if self.focused_package.is_none() {
                    // Focus a user-friendly or recommended app first, falling back to first row
                    self.focused_package = self
                        .rows
                        .iter()
                        .find(|r| {
                            !r.classification.safety_locked
                                && r.classification.tier == ClassificationTier::Recommended
                        })
                        .or_else(|| self.rows.first())
                        .map(|r| r.package.package_id.clone());
                }
                self.filter_dirty = true;
            }
            UiEvent::PackageDetailsLoaded { view_gen, details } => {
                if view_gen != self.active_view_gen {
                    return;
                }
                self.inspecting_packages.remove(&details.package_id);
                self.details_cache
                    .insert(details.package_id.clone(), details);
            }
            UiEvent::PackageIconLoaded {
                view_gen,
                package_id,
                width,
                height,
                rgba,
            } => {
                if view_gen != self.active_view_gen {
                    return;
                }
                self.too_large_icons.remove(&package_id);
                self.unavailable_icons.remove(&package_id);
                self.pending_icon_uploads
                    .push((package_id, width, height, rgba));
            }
            UiEvent::PackageIconTooLarge {
                view_gen,
                package_id,
                size_bytes,
            } => {
                if view_gen != self.active_view_gen {
                    return;
                }
                self.too_large_icons.insert(package_id, size_bytes);
            }
            UiEvent::PackageIconUnavailable {
                view_gen,
                package_id,
            } => {
                if view_gen != self.active_view_gen {
                    return;
                }
                self.unavailable_icons.insert(package_id);
            }
            UiEvent::IconCacheCleared => {
                self.clear_icon_memory_state();
            }
            UiEvent::PackageDeltaUpdated {
                view_gen,
                package_id,
                live_state,
            } => {
                if view_gen != self.active_view_gen {
                    return;
                }
                match live_state {
                    SinglePackageLiveState::Absent => {
                        self.rows.retain(|r| r.package.package_id != package_id);
                        self.selected_packages.remove(&package_id);
                    }
                    SinglePackageLiveState::Present { origin, state, .. } => {
                        if let Some(row) = self
                            .rows
                            .iter_mut()
                            .find(|r| r.package.package_id == package_id)
                        {
                            row.package.origin = origin;
                            row.package.state = state;
                        }
                    }
                }
                self.recompute_counts();
                self.filter_dirty = true;
            }
            UiEvent::DryRunReady { view_gen, report } => {
                self.dry_run_loading = false;
                if view_gen != self.active_view_gen {
                    return;
                }
                self.dry_run_modal = DryRunModalState {
                    report: Some(report),
                    ack: UserAcknowledgments::default(),
                    capture_snapshot_first: true,
                    show_adb_commands: false,
                };
            }
            UiEvent::BatchStarted { total_steps, .. } => {
                self.batch_running = true;
                self.batch_total_steps = total_steps;
                self.dry_run_modal.report = None;
            }
            UiEvent::BatchFinished { report } => {
                self.batch_running = false;
                self.status_banner = Some(format!(
                    "Finished {} change(s): {:?}",
                    report.records.len(),
                    report.status,
                ));
                self.last_batch_report = Some(report);
                self.selected_packages.clear();
            }
            UiEvent::SnapshotCaptured(snap) => {
                self.status_banner = Some(format!(
                    "State saved for {} apps (app data is not included).",
                    snap.packages.len()
                ));
            }
            UiEvent::SnapshotDiffReady { view_gen, diff } => {
                if view_gen != self.active_view_gen {
                    return;
                }
                self.status_banner = Some(format!(
                    "Found {} app state change(s) since this snapshot.",
                    diff.state_changes.len(),
                ));
                self.active_snapshot_diff = Some(diff);
            }
            UiEvent::RecoveryScriptsWritten(w) => {
                self.status_banner = Some(format!(
                    "Saved emergency recovery scripts ({} apps) to {}.",
                    w.restorable_package_count,
                    w.bat_path.parent().map_or_else(
                        || w.bat_path.display().to_string(),
                        |p| p.display().to_string()
                    )
                ));
            }
            UiEvent::ApkInstallStarted {
                source_label,
                split_count,
            } => {
                self.apk_install_running = true;
                self.status_banner = Some(format!(
                    "Installing {source_label} ({split_count} file(s))..."
                ));
            }
            UiEvent::ApkInstallFinished(rep) => {
                self.apk_install_running = false;
                self.status_banner = Some(format!(
                    "Install {} — {:?}: {}",
                    rep.source_label, rep.outcome, rep.detail
                ));
                self.last_install_report = Some(rep);
            }
            UiEvent::ApkExportFinished(rep) => {
                self.status_banner = Some(format!(
                    "Exported {} ({} file(s)) to {}",
                    rep.package_id,
                    rep.files.len(),
                    rep.output_path.display()
                ));
                self.last_export_report = Some(rep);
            }
            UiEvent::ProfileEvaluated {
                view_gen,
                evaluation,
            } => {
                if view_gen != self.active_view_gen {
                    return;
                }
                self.status_banner = Some(format!(
                    "Profile '{}' ready: {} app(s) can be updated.",
                    evaluation.profile_name,
                    evaluation.plan_requests.len(),
                ));
                self.active_profile_eval = Some(evaluation);
            }
            UiEvent::JournalReconciled(rep) => {
                self.unresolved_journal_count = 0;
                self.status_banner = Some(format!(
                    "Synced {} interrupted item(s) with your device.",
                    rep.reconciled_items.len()
                ));
            }
            UiEvent::UndoProposalReady(prop) => {
                self.status_banner = Some(format!(
                    "Undo ready for {} app(s).",
                    prop.reversible_requests.len(),
                ));
                self.active_undo_proposal = Some(prop);
            }
            UiEvent::HistoryLoaded {
                operations,
                snapshots,
            } => {
                self.history_operations = operations;
                self.snapshots = snapshots;
            }
            UiEvent::CatalogStatusChanged {
                baseline_rules,
                baseline_version,
                external_rules,
                external_label,
                installed_catalogs,
            } => {
                self.baseline_rules = baseline_rules;
                self.baseline_version = baseline_version;
                self.external_rules = external_rules;
                self.external_label = external_label;
                self.installed_catalogs = installed_catalogs;
            }
            UiEvent::CatalogUpdateBusy(busy) => {
                self.catalog_updating = busy;
            }
            UiEvent::PackagesReclassified {
                view_gen,
                rows,
                coverage,
            } => {
                if view_gen != self.active_view_gen {
                    return;
                }
                self.rows = rows;
                self.coverage = coverage;
                self.filter_dirty = true;
            }
            UiEvent::StatusNotice(msg) => {
                self.status_banner = Some(msg);
                self.error_banner = None;
            }
            UiEvent::ErrorNotice(msg) => {
                self.loading_packages = false;
                self.dry_run_loading = false;
                self.batch_running = false;
                self.apk_install_running = false;
                self.error_banner = Some(msg);
            }
        }
    }

    /// Uploads any decoded RGBA icon payloads onto the GPU once per frame.
    pub fn flush_pending_icon_uploads(&mut self, ctx: &egui::Context) {
        if self.pending_icon_uploads.is_empty() {
            return;
        }
        for (pid, width, height, rgba) in self.pending_icon_uploads.drain(..) {
            let expected = (width as usize)
                .saturating_mul(height as usize)
                .saturating_mul(4);
            if rgba.len() != expected {
                continue;
            }
            let image =
                egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &rgba);
            let handle = ctx.load_texture(
                format!("app_icon_{}", pid.as_str()),
                image,
                egui::TextureOptions::LINEAR,
            );
            self.icon_textures.insert(pid, CachedIconTexture(handle));
        }
    }

    pub fn icon_texture(&self, pid: &PackageId) -> Option<&egui::TextureHandle> {
        self.icon_textures.get(pid).map(|t| &t.0)
    }

    pub fn clear_icon_memory_state(&mut self) {
        self.icon_textures.clear();
        self.pending_icon_uploads.clear();
        self.requested_icons.clear();
        self.unavailable_icons.clear();
        self.too_large_icons.clear();
    }

    /// Count of enabled, non-locked `Recommended` apps ready for one-click safe cleanup.
    pub fn safe_to_clean_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| {
                !r.classification.safety_locked
                    && r.classification.tier == ClassificationTier::Recommended
                    && r.package.state == PackageInstallState::Enabled
            })
            .count()
    }

    pub fn ensure_filtered(&mut self) {
        if !self.filter_dirty {
            return;
        }
        let q = self.search_query.trim().to_ascii_lowercase();

        let mut indices: Vec<usize> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                let cat_ok = match self.category_filter {
                    CategoryFilter::All => true,
                    CategoryFilter::SafeToClean => {
                        !r.classification.safety_locked
                            && r.classification.tier == ClassificationTier::Recommended
                            && r.package.state == PackageInstallState::Enabled
                    }
                    CategoryFilter::User => r.package.origin == PackageOrigin::User,
                    CategoryFilter::System => {
                        r.package.origin == PackageOrigin::System
                            || r.package.origin == PackageOrigin::UpdatedSystem
                    }
                    CategoryFilter::UpdatedSystem => {
                        r.package.origin == PackageOrigin::UpdatedSystem
                    }
                    CategoryFilter::Disabled => r.package.state == PackageInstallState::Disabled,
                    CategoryFilter::UninstalledForUser => {
                        r.package.state == PackageInstallState::UninstalledForUser
                    }
                };
                if !cat_ok {
                    return false;
                }
                if self.category_filter != CategoryFilter::SafeToClean {
                    let tier_idx = tier_filter_index(r.classification.tier);
                    if !self.tier_filters[tier_idx] {
                        return false;
                    }
                }
                q.is_empty() || r.search_haystack.contains(&q)
            })
            .map(|(i, _)| i)
            .collect();

        indices.sort_by(|&a, &b| {
            let ra = &self.rows[a];
            let rb = &self.rows[b];
            let ord = match self.sort_col {
                SortColumn::PackageId => ra.package.package_id.cmp(&rb.package.package_id),
                SortColumn::Origin => origin_rank(ra.package.origin)
                    .cmp(&origin_rank(rb.package.origin))
                    .then_with(|| ra.package.package_id.cmp(&rb.package.package_id)),
                SortColumn::State => state_rank(ra.package.state)
                    .cmp(&state_rank(rb.package.state))
                    .then_with(|| ra.package.package_id.cmp(&rb.package.package_id)),
                SortColumn::Tier => ra
                    .classification
                    .tier
                    .cmp(&rb.classification.tier)
                    .then_with(|| ra.package.package_id.cmp(&rb.package.package_id)),
            };
            if self.sort_asc { ord } else { ord.reverse() }
        });

        self.filtered_indices = indices;
        self.filter_dirty = false;
    }

    fn recompute_counts(&mut self) {
        let mut c = PackageStateCounts {
            total: self.rows.len(),
            ..PackageStateCounts::default()
        };
        for r in &self.rows {
            match r.package.origin {
                PackageOrigin::User => c.user += 1,
                PackageOrigin::System => c.system += 1,
                PackageOrigin::UpdatedSystem => c.updated_system += 1,
            }
            match r.package.state {
                PackageInstallState::Enabled => c.enabled += 1,
                PackageInstallState::Disabled => c.disabled += 1,
                PackageInstallState::UninstalledForUser => c.uninstalled_for_user += 1,
            }
        }
        self.counts = c;
    }

    fn recompute_coverage(&mut self) {
        let rom = self
            .active_device
            .as_ref()
            .map_or(appdock_android::RomFamily::GenericAosp, |d| d.rom_family);
        let cls: Vec<_> = self.rows.iter().map(|r| r.classification.clone()).collect();
        self.coverage = ClassificationEngine::summarize_coverage(&cls, rom);
    }
}

pub const fn tier_filter_index(tier: ClassificationTier) -> usize {
    match tier {
        ClassificationTier::Recommended => 0,
        ClassificationTier::Optional => 1,
        ClassificationTier::Advanced => 2,
        ClassificationTier::Expert => 3,
        ClassificationTier::Unsafe => 4,
        ClassificationTier::Unknown => 5,
    }
}

const fn origin_rank(o: PackageOrigin) -> u8 {
    match o {
        PackageOrigin::User => 0,
        PackageOrigin::UpdatedSystem => 1,
        PackageOrigin::System => 2,
    }
}

const fn state_rank(s: PackageInstallState) -> u8 {
    match s {
        PackageInstallState::Enabled => 0,
        PackageInstallState::Disabled => 1,
        PackageInstallState::UninstalledForUser => 2,
    }
}
