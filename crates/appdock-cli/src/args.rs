//! Command-line argument definitions for `appdock-cli`.

use appdock_classify::OFFICIAL_UAD_NG_JSON_URL;
use appdock_core::ApkExportFormat;
use appdock_safety::PackageAction;
use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "appdock-cli",
    version,
    about = "AppDock CLI — Safe, offline-first Android package management (MIT OR Apache-2.0)"
)]
pub struct Cli {
    /// Override ADB server address (default: 127.0.0.1:5037 or ANDROID_ADB_SERVER_PORT).
    #[arg(long, global = true)]
    pub adb_addr: Option<String>,

    /// Override isolated catalogs root directory.
    #[arg(long, global = true)]
    pub catalogs_dir: Option<PathBuf>,

    /// Override SQLite database path.
    #[arg(long, global = true)]
    pub db_path: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliAction {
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
pub enum CliExportFormat {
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
pub enum Command {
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
pub enum CatalogCmd {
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
