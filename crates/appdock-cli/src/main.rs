//! Companion CLI for AppDock sharing 100% of `appdock-core`, `appdock-safety`,
//! `appdock-classify`, `appdock-store`, `appdock-adb`, and `appdock-android`.
//!
//! Safety guarantees:
//! - Every package mutation goes strictly through `DryRunPlanner` -> `SafetyEngine` ->
//!   `ValidatedExecutionPlan` -> `BatchExecutor` (zero bypass paths).
//! - Expert Mode NEVER bypasses Hard Blocklist or Live Dynamic Protections.
//! - Never kills or restarts an existing host ADB server.

use appdock_adb::{AdbClient, AdbDeviceState, AdbLimits};
use appdock_android::{
    DeviceFingerprint, PackageId, deduplicate_devices, discover_users, probe_device_fingerprint,
    scan_packages_for_user,
};
use appdock_classify::{CatalogManager, ClassificationEngine, OFFICIAL_UAD_NG_JSON_URL};
use appdock_core::{
    ApkExportFormat, ApkExporter, ApkInstallOptions, ApkInstaller, BatchExecutor,
    DeviceLockRegistry, DryRunPlanner, ExecutionOptions, RecoveryEngine, SnapshotEngine,
};
use appdock_safety::{
    OperationTarget, PackageAction, PlanItemRequest, PlanRequest, SafetyMode, UserAcknowledgments,
    probe_dynamic_protections,
};
use appdock_store::AppDockStore;
use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
use std::process::ExitCode;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Parser)]
#[command(
    name = "appdock-cli",
    version,
    about = "AppDock CLI — Safe, offline-first Android package management (MIT OR Apache-2.0)"
)]
struct Cli {
    /// Override ADB server address (default: 127.0.0.1:5037 or ANDROID_ADB_SERVER_PORT).
    #[arg(long, global = true)]
    adb_addr: Option<String>,

    /// Override isolated catalogs root directory.
    #[arg(long, global = true)]
    catalogs_dir: Option<PathBuf>,

    /// Override SQLite database path.
    #[arg(long, global = true)]
    db_path: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliAction {
    Disable,
    Enable,
    Uninstall,
    UninstallKeepData,
    Restore,
    ResetUpdates,
}

impl From<CliAction> for PackageAction {
    fn from(a: CliAction) -> Self {
        match a {
            CliAction::Disable => Self::Disable,
            CliAction::Enable => Self::Enable,
            CliAction::Uninstall => Self::UninstallForUser { keep_data: false },
            CliAction::UninstallKeepData => Self::UninstallForUser { keep_data: true },
            CliAction::Restore => Self::RestoreExisting,
            CliAction::ResetUpdates => Self::UninstallSystemUpdate,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliExportFormat {
    Auto,
    Apks,
    Dir,
}

impl From<CliExportFormat> for ApkExportFormat {
    fn from(f: CliExportFormat) -> Self {
        match f {
            CliExportFormat::Auto => Self::AutoSingleOrApks,
            CliExportFormat::Apks => Self::ApksBundle,
            CliExportFormat::Dir => Self::SplitDirectory,
        }
    }
}

#[derive(Debug, Subcommand)]
enum Command {
    /// List connected USB & Wireless Android devices (deduplicated by physical serial).
    Devices {
        #[arg(long)]
        json: bool,
    },
    /// Read-only scan of packages for a device and Android user.
    Scan {
        #[arg(long)]
        serial: Option<String>,
        #[arg(long)]
        user: Option<u32>,
        #[arg(long)]
        json: bool,
    },
    /// Read-only 6-tier classification & coverage summary for a device and Android user.
    Classify {
        #[arg(long)]
        serial: Option<String>,
        #[arg(long)]
        user: Option<u32>,
        #[arg(long)]
        json: bool,
    },
    /// Capture a Package State Snapshot (state only — NOT full application data backup).
    Snapshot {
        #[arg(long)]
        serial: Option<String>,
        #[arg(long)]
        user: Option<u32>,
        #[arg(long, default_value = "CLI Snapshot")]
        label: String,
    },
    /// Zero-mutation Dry-Run preview validated by Safety Engine.
    Plan {
        #[arg(long)]
        serial: Option<String>,
        #[arg(long)]
        user: Option<u32>,
        #[arg(long, value_enum)]
        action: CliAction,
        #[arg(long)]
        expert: bool,
        #[arg(long)]
        no_downgrade_system: bool,
        #[arg(required = true)]
        packages: Vec<String>,
    },
    /// Execute a Safety-Engine-validated operation (requires --confirm; never bypasses SafetyEngine).
    Apply {
        #[arg(long)]
        serial: Option<String>,
        #[arg(long)]
        user: Option<u32>,
        #[arg(long, value_enum)]
        action: CliAction,
        /// Mandatory explicit execution confirmation flag.
        #[arg(long)]
        confirm: bool,
        #[arg(long)]
        expert: bool,
        #[arg(long)]
        ack_expert: bool,
        #[arg(long)]
        ack_user_data_loss: bool,
        #[arg(long)]
        ack_system_uninstall: bool,
        #[arg(long)]
        no_snapshot: bool,
        #[arg(required = true)]
        packages: Vec<String>,
    },
    /// Reconcile unresolved/interrupted WAL journal items against live device state.
    Reconcile {
        #[arg(long)]
        serial: Option<String>,
    },
    /// Install single APK, multiple split APKs, or `.apks`/`.xapk`/`.apkm` bundle.
    Install {
        #[arg(long)]
        serial: Option<String>,
        #[arg(long)]
        user: Option<u32>,
        #[arg(long)]
        allow_downgrade: bool,
        #[arg(long)]
        grant_permissions: bool,
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
    /// Export APK or Split APKs from device (install packages ONLY — excludes app data).
    Export {
        #[arg(long)]
        serial: Option<String>,
        #[arg(long)]
        user: Option<u32>,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, value_enum, default_value = "auto")]
        format: CliExportFormat,
        package: String,
    },
    /// Manage installed offline & isolated external catalogs (no ADB mutations).
    Catalog {
        #[command(subcommand)]
        action: CatalogCmd,
    },
}

#[derive(Debug, Subcommand)]
enum CatalogCmd {
    /// List installed catalogs, versions, licenses, SHA-256 digests, and signature status.
    List {
        #[arg(long)]
        json: bool,
    },
    /// Import a local UAD-NG `uad_lists.json` into isolated external storage (offline).
    ImportUad {
        path: PathBuf,
        /// Acknowledge that upstream UAD-NG data is licensed under GNU GPL-3.0.
        #[arg(long)]
        ack_gpl: bool,
    },
    /// Download official upstream UAD-NG JSON over HTTPS (requires explicit user consent).
    DownloadUad {
        #[arg(long, default_value = OFFICIAL_UAD_NG_JSON_URL)]
        url: String,
        /// Explicit user consent to download external GPL-3.0 community catalog over HTTPS.
        #[arg(long)]
        consent_gpl: bool,
    },
    /// Enable the installed external UAD-NG catalog.
    EnableExternal,
    /// Disable the installed external UAD-NG catalog without deleting it.
    DisableExternal,
    /// Roll back external UAD-NG catalog to its previous known-good version.
    RollbackExternal,
    /// Remove the isolated external UAD-NG catalog completely.
    RemoveExternal,
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();

    let cli = Cli::parse();
    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<(), String> {
    let mut catalog_mgr = match cli.catalogs_dir {
        Some(dir) => CatalogManager::open(dir),
        None => CatalogManager::open_default(),
    }
    .map_err(|e| format!("Failed to open catalog manager: {e}"))?;

    if let Command::Catalog { action } = cli.command {
        return handle_catalog_cmd(&mut catalog_mgr, action);
    }

    let client = match cli.adb_addr {
        Some(addr) => AdbClient::new(addr, None, AdbLimits::default()),
        None => AdbClient::default(),
    };
    let db_path = cli.db_path.unwrap_or_else(appdock_store::default_db_path);

    match cli.command {
        Command::Devices { json } => {
            let srv = client
                .ensure_server_ready()
                .await
                .map_err(|e| e.to_string())?;
            let devs = discover_logical_devices(&client).await?;
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&devs).map_err(|e| e.to_string())?
                );
            } else {
                println!(
                    "ADB Server: {} (v{}, {:?})",
                    srv.addr, srv.protocol_version, srv.ownership
                );
                for d in &devs {
                    println!(
                        "  {} | {} | Android {} (SDK {}) | {:?} | serial={} transport={}",
                        d.primary.display_name,
                        d.primary.model,
                        d.primary.android_release,
                        d.primary.sdk_int,
                        d.primary.rom_family,
                        d.primary.physical_serial,
                        d.primary.transport_serial
                    );
                }
            }
        }
        Command::Scan { serial, user, json } => {
            let dev = resolve_device(&client, serial.as_deref()).await?;
            let uid = resolve_user(&client, &dev, user).await?;
            let scan = scan_packages_for_user(
                &client,
                &dev.transport_serial,
                uid,
                dev.sdk_int,
                false,
                CancellationToken::new(),
            )
            .await
            .map_err(|e| e.to_string())?;
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&scan).map_err(|e| e.to_string())?
                );
            } else {
                println!(
                    "{} (User {uid}): {} packages ({} User, {} System, {} UpdatedSys, {} Disabled, {} Uninstalled) in {} ms ({} RT)",
                    dev.display_name,
                    scan.counts.total,
                    scan.counts.user,
                    scan.counts.system,
                    scan.counts.updated_system,
                    scan.counts.disabled,
                    scan.counts.uninstalled_for_user,
                    scan.elapsed_ms,
                    scan.round_trips
                );
            }
        }
        Command::Classify { serial, user, json } => {
            let dev = resolve_device(&client, serial.as_deref()).await?;
            let uid = resolve_user(&client, &dev, user).await?;
            let scan = scan_packages_for_user(
                &client,
                &dev.transport_serial,
                uid,
                dev.sdk_int,
                false,
                CancellationToken::new(),
            )
            .await
            .map_err(|e| e.to_string())?;
            let dyn_snap = probe_dynamic_protections(
                &client,
                &dev.transport_serial,
                uid,
                dev.sdk_int,
                CancellationToken::new(),
            )
            .await
            .map_err(|e| e.to_string())?;
            let engine = catalog_mgr.build_engine();
            let results: Vec<_> = scan
                .packages
                .iter()
                .map(|p| engine.classify(&p.package_id, &dev, Some(&dyn_snap)))
                .collect();
            let cov = ClassificationEngine::summarize_coverage(&results, dev.rom_family);
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&cov).map_err(|e| e.to_string())?
                );
            } else {
                println!(
                    "{} (User {uid}, {:?}, SDK {}): Classified {}/{} ({:.1}%) | Unknown {} | Safety-Locked {} ({} HardBlock + {} Dynamic)",
                    dev.display_name,
                    dev.rom_family,
                    dev.sdk_int,
                    cov.classified_packages,
                    cov.total_packages,
                    cov.classified_percent(),
                    cov.unknown_packages,
                    cov.safety_locked_packages,
                    cov.hard_blocklist_count,
                    cov.dynamic_protection_count
                );
                println!(
                    "  Catalog Match: {}/{} ({:.1}%) [clean-room={}, external={}, conflicts={}] | OEM Match: {}/{} ({:.1}%)",
                    cov.catalog_match_count(),
                    cov.total_packages,
                    cov.catalog_match_percent(),
                    cov.cleanroom_match_count,
                    cov.external_match_count,
                    cov.conflict_count,
                    cov.oem_packages_classified,
                    cov.oem_packages_total,
                    cov.oem_match_percent()
                );
                println!(
                    "  6-Tier: Recommended={} Optional={} Advanced={} Expert={} Unsafe={} Unknown={}",
                    cov.recommended,
                    cov.optional,
                    cov.advanced,
                    cov.expert,
                    cov.unsafe_tier,
                    cov.unknown_packages
                );
            }
        }
        Command::Snapshot {
            serial,
            user,
            label,
        } => {
            let dev = resolve_device(&client, serial.as_deref()).await?;
            let uid = resolve_user(&client, &dev, user).await?;
            let mut store = AppDockStore::open(&db_path).map_err(|e| e.to_string())?;
            let snap = SnapshotEngine::capture_snapshot(
                &client,
                &mut store,
                &dev,
                uid,
                label,
                CancellationToken::new(),
            )
            .await
            .map_err(|e| e.to_string())?;
            println!(
                "Captured Package State Snapshot '{}' ({} packages, User {uid}). NOTE: Package State ONLY — does NOT back up /data/data app data.",
                snap.snapshot_id,
                snap.packages.len()
            );
        }
        Command::Plan {
            serial,
            user,
            action,
            expert,
            no_downgrade_system,
            packages,
        } => {
            let dev = resolve_device(&client, serial.as_deref()).await?;
            let uid = resolve_user(&client, &dev, user).await?;
            let items = parse_plan_items(&packages, action.into())?;
            let mode = if expert {
                SafetyMode::Expert
            } else {
                SafetyMode::Safe
            };
            let req = PlanRequest {
                target: OperationTarget {
                    physical_serial: dev.physical_serial.clone(),
                    transport_serial: dev.transport_serial.clone(),
                    session_generation: 1,
                    user_id: uid,
                },
                mode,
                downgrade_system_uninstall_to_disable: !no_downgrade_system && !expert,
                max_plan_age_secs: Some(300),
                items,
            };
            let out = DryRunPlanner::build_plan(&client, &dev, &req, CancellationToken::new())
                .await
                .map_err(|e| e.to_string())?;
            println!(
                "Dry-Run Plan {} (ZERO mutations performed) | Device={} | User={uid} | Mode={mode:?}",
                out.report.plan_id, dev.display_name
            );
            println!(
                "  Executable steps: {} | Blocked items: {}",
                out.report.executable_steps.len(),
                out.report.blocked_items.len()
            );
            for s in &out.report.executable_steps {
                println!(
                    "  [EXEC] {} -> {:?} (reversibility={:?}) cmds={:?}",
                    s.step.package_id.as_str(),
                    s.step.effective_action,
                    s.step.reversibility,
                    s.adb_commands
                );
            }
            for b in &out.report.blocked_items {
                println!("  [BLOCKED] {} — {:?}", b.package_id.as_str(), b.reason);
            }
        }
        Command::Apply {
            serial,
            user,
            action,
            confirm,
            expert,
            ack_expert,
            ack_user_data_loss,
            ack_system_uninstall,
            no_snapshot,
            packages,
        } => {
            if !confirm {
                return Err(
                    "Refusing to mutate without explicit --confirm flag. Run `appdock-cli plan` first."
                        .into(),
                );
            }
            let dev = resolve_device(&client, serial.as_deref()).await?;
            let uid = resolve_user(&client, &dev, user).await?;
            let items = parse_plan_items(&packages, action.into())?;
            let mode = if expert {
                SafetyMode::Expert
            } else {
                SafetyMode::Safe
            };
            let req = PlanRequest {
                target: OperationTarget {
                    physical_serial: dev.physical_serial.clone(),
                    transport_serial: dev.transport_serial.clone(),
                    session_generation: 1,
                    user_id: uid,
                },
                mode,
                downgrade_system_uninstall_to_disable: !expert,
                max_plan_age_secs: Some(300),
                items,
            };
            let dry = DryRunPlanner::build_plan(&client, &dev, &req, CancellationToken::new())
                .await
                .map_err(|e| e.to_string())?;
            if dry.plan.steps().is_empty() {
                return Err(format!(
                    "Safety Engine blocked all {} item(s); zero executable steps.",
                    dry.report.blocked_items.len()
                ));
            }
            let mut store = AppDockStore::open(&db_path).map_err(|e| e.to_string())?;
            let snapshot_id = if no_snapshot {
                None
            } else {
                let snap = SnapshotEngine::capture_snapshot(
                    &client,
                    &mut store,
                    &dev,
                    uid,
                    format!("CLI pre-op ({})", dry.plan.plan_id()),
                    CancellationToken::new(),
                )
                .await
                .map_err(|e| e.to_string())?;
                Some(snap.snapshot_id)
            };
            let locks = DeviceLockRegistry::default();
            let ack = UserAcknowledgments {
                expert_mode_acknowledged: ack_expert,
                user_data_loss_acknowledged: ack_user_data_loss,
                system_uninstall_acknowledged: ack_system_uninstall,
            };
            let report = BatchExecutor::execute(
                &client,
                &mut store,
                &locks,
                &dry.plan,
                ack,
                ExecutionOptions {
                    snapshot_id,
                    ..ExecutionOptions::default()
                },
                || 1,
                CancellationToken::new(),
            )
            .await
            .map_err(|e| e.to_string())?;
            println!(
                "Operation {} finished: {:?} ({} record(s))",
                report.op_id,
                report.status,
                report.records.len()
            );
            for r in &report.records {
                println!(
                    "  {} -> {:?} (after={:?}) {}",
                    r.package_id,
                    r.outcome,
                    r.observed_after_state,
                    r.detail.as_deref().unwrap_or("")
                );
            }
        }
        Command::Reconcile { serial } => {
            let dev = resolve_device(&client, serial.as_deref()).await?;
            let mut store = AppDockStore::open(&db_path).map_err(|e| e.to_string())?;
            let rep = RecoveryEngine::reconcile_device_journal(
                &client,
                &mut store,
                &dev,
                CancellationToken::new(),
            )
            .await
            .map_err(|e| e.to_string())?;
            println!(
                "Reconciled {} item(s) across {} operation(s) for {}.",
                rep.reconciled_items.len(),
                rep.updated_operations.len(),
                dev.physical_serial
            );
        }
        Command::Install {
            serial,
            user,
            allow_downgrade,
            grant_permissions,
            files,
        } => {
            let bundle = ApkInstaller::prepare_and_validate(&files).map_err(|e| e.to_string())?;
            let dev = resolve_device(&client, serial.as_deref()).await?;
            let uid = resolve_user(&client, &dev, user).await?;
            let mut store = AppDockStore::open(&db_path).map_err(|e| e.to_string())?;
            let locks = DeviceLockRegistry::default();
            let rep = ApkInstaller::install(
                &client,
                &mut store,
                &locks,
                &dev,
                uid,
                &bundle,
                ApkInstallOptions {
                    allow_downgrade,
                    grant_runtime_permissions: grant_permissions,
                    ..ApkInstallOptions::default()
                },
                CancellationToken::new(),
            )
            .await
            .map_err(|e| e.to_string())?;
            println!(
                "Install {} ({} split(s), user {uid}): {:?} — {}",
                rep.source_label, rep.split_count, rep.outcome, rep.detail
            );
        }
        Command::Export {
            serial,
            user,
            out,
            format,
            package,
        } => {
            let pkg = PackageId::parse(&package).map_err(|e| e.to_string())?;
            let dev = resolve_device(&client, serial.as_deref()).await?;
            let uid = resolve_user(&client, &dev, user).await?;
            let rep = ApkExporter::export_package(
                &client,
                &dev,
                uid,
                &pkg,
                &out,
                format.into(),
                CancellationToken::new(),
            )
            .await
            .map_err(|e| e.to_string())?;
            println!(
                "Exported {} ({} file(s), {} bytes, includes_app_data={}) -> {}",
                rep.package_id,
                rep.files.len(),
                rep.total_bytes,
                rep.includes_app_data,
                rep.output_path.display()
            );
        }
        Command::Catalog { .. } => {}
    }

    Ok(())
}

fn handle_catalog_cmd(mgr: &mut CatalogManager, action: CatalogCmd) -> Result<(), String> {
    match action {
        CatalogCmd::List { json } => {
            let list = mgr.installed_catalogs();
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?
                );
            } else {
                for c in &list {
                    println!(
                        "• {} [{}] v{} | license={} | entries={} | enabled={} | rollback={} | sig={} | sha256={}",
                        c.display_name,
                        c.catalog_id,
                        c.version,
                        c.license,
                        c.entry_count,
                        c.enabled,
                        c.has_rollback,
                        c.signature_status.label_en(),
                        &c.sha256[..16.min(c.sha256.len())]
                    );
                }
            }
        }
        CatalogCmd::ImportUad { path, ack_gpl } => {
            let info = mgr
                .import_external_uad_file(&path, ack_gpl)
                .map_err(|e| e.to_string())?;
            println!(
                "Imported external UAD-NG catalog '{}' ({} entries, {}, sha256={}). Zero device mutations performed.",
                info.version, info.entry_count, info.license, info.sha256
            );
        }
        CatalogCmd::DownloadUad { url, consent_gpl } => {
            let info = mgr
                .download_external_uad_https(&url, consent_gpl)
                .map_err(|e| e.to_string())?;
            println!(
                "Downloaded external UAD-NG catalog '{}' ({} entries, {}, sig={}, sha256={}).",
                info.version,
                info.entry_count,
                info.license,
                info.signature_status.label_en(),
                info.sha256
            );
        }
        CatalogCmd::EnableExternal => {
            mgr.set_external_enabled(true).map_err(|e| e.to_string())?;
            println!("External UAD-NG catalog enabled.");
        }
        CatalogCmd::DisableExternal => {
            mgr.set_external_enabled(false).map_err(|e| e.to_string())?;
            println!("External UAD-NG catalog disabled (still stored locally for re-enabling).");
        }
        CatalogCmd::RollbackExternal => {
            let info = mgr.rollback_external_uad().map_err(|e| e.to_string())?;
            println!(
                "Rolled back external UAD-NG catalog to '{}' ({} entries).",
                info.version, info.entry_count
            );
        }
        CatalogCmd::RemoveExternal => {
            mgr.remove_external_uad().map_err(|e| e.to_string())?;
            println!("Removed external UAD-NG catalog; using AppDock Clean-Room baseline only.");
        }
    }
    Ok(())
}

async fn discover_logical_devices(
    client: &AdbClient,
) -> Result<Vec<appdock_android::LogicalDevice>, String> {
    let entries = client.list_devices().await.map_err(|e| e.to_string())?;
    let mut probed = Vec::new();
    for entry in entries.iter().filter(|e| e.state == AdbDeviceState::Device) {
        if let Ok(fp) = probe_device_fingerprint(client, entry, CancellationToken::new()).await {
            probed.push(fp);
        }
    }
    Ok(deduplicate_devices(probed))
}

async fn resolve_device(
    client: &AdbClient,
    serial: Option<&str>,
) -> Result<DeviceFingerprint, String> {
    let _ = client
        .ensure_server_ready()
        .await
        .map_err(|e| e.to_string())?;
    let devs = discover_logical_devices(client).await?;
    if devs.is_empty() {
        return Err("No online Android device detected via ADB.".into());
    }
    if let Some(s) = serial {
        devs.into_iter()
            .find(|d| d.primary.physical_serial == s || d.primary.transport_serial == s)
            .map(|d| d.primary)
            .ok_or_else(|| format!("Device '{s}' not found."))
    } else if devs.len() == 1 {
        Ok(devs[0].primary.clone())
    } else {
        Err("Multiple devices connected; specify --serial <PHYSICAL_OR_TRANSPORT_SERIAL>.".into())
    }
}

async fn resolve_user(
    client: &AdbClient,
    dev: &DeviceFingerprint,
    explicit: Option<u32>,
) -> Result<u32, String> {
    if let Some(u) = explicit {
        return Ok(u);
    }
    let rep = discover_users(
        client,
        &dev.transport_serial,
        dev.sdk_int,
        CancellationToken::new(),
    )
    .await
    .map_err(|e| e.to_string())?;
    rep.preferred_user()
        .map(|u| u.id)
        .ok_or_else(|| "No accessible Android user profile found.".into())
}

fn parse_plan_items(
    packages: &[String],
    action: PackageAction,
) -> Result<Vec<PlanItemRequest>, String> {
    packages
        .iter()
        .map(|raw| {
            let package_id = PackageId::parse(raw).map_err(|e| e.to_string())?;
            Ok(PlanItemRequest {
                package_id,
                action,
                known_needed_by: Vec::new(),
            })
        })
        .collect()
}
