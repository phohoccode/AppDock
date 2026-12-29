//! Safe Catalog Updater, isolated storage, cryptographic verification, atomic swap,
//! rollback, and last-known-good offline fallback for AppDock.
//!
//! Architectural & legal guarantees:
//! - AppDock clean-room catalogs (`Apache-2.0`) and External Community feeds (`GPL-3.0`)
//!   are stored in strictly separate directories under `<app_data>/catalogs/`.
//! - External UAD-NG data is NEVER bundled in the AppDock repository or binary.
//! - Every catalog import/update enforces size caps (`8 MiB`), full JSON schema validation,
//!   SHA-256 integrity checks, and atomic writes (`atomic_write_file`).
//! - AppDock-owned catalog updates support **Ed25519 signature verification** (`ed25519-dalek`).
//! - External UAD-NG feeds are explicitly marked `SignatureStatus::NotProvidedByUpstream`
//!   (AppDock NEVER falsely claims upstream UAD-NG JSON is Ed25519-signed).
//! - Any download requires explicit user consent (`explicit_consent = true`) and HTTPS-only URLs.
//! - Previous known-good versions are preserved (`previous.json`) for 1-click rollback and
//!   automatic offline recovery if `current.json` is damaged or interrupted.

use crate::catalog::{CleanRoomCatalog, MAX_CATALOG_BYTES, load_cleanroom_baseline};
use crate::engine::ClassificationEngine;
use crate::error::{ClassifyError, ClassifyResult};
use crate::external::{ExternalUadFeed, MAX_EXTERNAL_FEED_BYTES};
use appdock_store::{atomic_write_file, read_bounded_json};
use jiff::Timestamp;
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tracing::{info, warn};

/// Official upstream Universal Android Debloater Next Generation (UAD-NG) community JSON URL.
/// Upstream repository license: GNU GPL-3.0 (never modified by AppDock).
pub const OFFICIAL_UAD_NG_JSON_URL: &str = "https://raw.githubusercontent.com/Universal-Debloater-Alliance/universal-android-debloater-next-generation/main/resources/assets/uad_lists.json";

/// Official upstream UAD-NG repository provenance URL.
pub const OFFICIAL_UAD_NG_REPO_URL: &str =
    "https://github.com/Universal-Debloater-Alliance/universal-android-debloater-next-generation";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CatalogKind {
    AppDockCleanRoom,
    ExternalCommunityUadNg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CatalogSourceOrigin {
    EmbeddedBaseline,
    LocalImport,
    HttpsDownload,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SignatureStatus {
    /// Embedded directly in the compiled AppDock binary (Apache-2.0 clean-room baseline).
    EmbeddedInBinary,
    /// Verified with Ed25519 signature against a trusted AppDock public verifying key.
    VerifiedEd25519 { key_fingerprint: String },
    /// Upstream community source does not publish Ed25519 signatures; verified via HTTPS TLS,
    /// size cap, SHA-256 digest, and strict JSON schema validation only.
    NotProvidedByUpstream,
    /// Imported from a local file without detached cryptographic signature; verified via
    /// size cap, SHA-256 digest, and strict JSON schema validation.
    LocalUnverified,
}

impl SignatureStatus {
    pub fn label_en(&self) -> String {
        match self {
            Self::EmbeddedInBinary => "Embedded Clean-Room Baseline".into(),
            Self::VerifiedEd25519 { key_fingerprint } => {
                format!("Ed25519 Verified (key {key_fingerprint})")
            }
            Self::NotProvidedByUpstream => {
                "TLS + Schema Checked · Local SHA-256 Cache Guard Only (No upstream Ed25519 signature)"
                    .into()
            }
            Self::LocalUnverified => {
                "Local Import · Schema Checked & Local SHA-256 Cache Guard Only (Unverified source)"
                    .into()
            }
        }
    }

    pub fn label_vi(&self) -> String {
        match self {
            Self::EmbeddedInBinary => "Tích hợp sẵn (Clean-Room)".into(),
            Self::VerifiedEd25519 { key_fingerprint } => {
                format!("Đã xác thực Ed25519 (khóa {key_fingerprint})")
            }
            Self::NotProvidedByUpstream => {
                "Kiểm tra TLS & Schema · SHA-256 chỉ bảo vệ cache cục bộ (Upstream không ký Ed25519)"
                    .into()
            }
            Self::LocalUnverified => {
                "Nạp cục bộ · Kiểm tra Schema & SHA-256 cache (Nguồn chưa ký xác thực)".into()
            }
        }
    }
}

/// Signed envelope format for AppDock-owned clean-room catalog updates (`Apache-2.0`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedAppDockCatalogEnvelope {
    pub schema_version: u32,
    pub catalog_version: String,
    pub payload_sha256: String,
    /// Hex-encoded 64-byte Ed25519 signature over the exact UTF-8 bytes of `payload_json`.
    pub ed25519_signature_hex: String,
    pub payload_json: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledCatalogInfo {
    pub catalog_id: String,
    pub display_name: String,
    pub kind: CatalogKind,
    pub version: String,
    pub license: String,
    pub provenance_url: String,
    pub source_origin: CatalogSourceOrigin,
    pub sha256: String,
    pub entry_count: usize,
    pub skipped_entries: usize,
    pub signature_status: SignatureStatus,
    pub enabled: bool,
    pub installed_at: String,
    pub has_rollback: bool,
    pub previous_version: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PersistedSlotState {
    current: Option<InstalledCatalogInfo>,
    previous: Option<InstalledCatalogInfo>,
}

/// Persistent, crash-safe manager for isolated AppDock Clean-Room and External Community catalogs.
#[derive(Debug, Clone)]
pub struct CatalogManager {
    root_dir: PathBuf,
    appdock_state: PersistedSlotState,
    external_state: PersistedSlotState,
    loaded_baseline: CleanRoomCatalog,
    loaded_external: Option<ExternalUadFeed>,
    last_recovery_note: Option<String>,
}

impl CatalogManager {
    /// Opens `<app_data_dir>/catalogs/` as the default user catalog store.
    pub fn open_default() -> ClassifyResult<Self> {
        Self::open(appdock_store::app_data_dir().join("catalogs"))
    }

    /// Opens an isolated catalog manager rooted at `root_dir`, automatically recovering from
    /// any damaged/interrupted `current.json` by falling back to `previous.json` or the
    /// embedded Apache-2.0 clean-room baseline.
    pub fn open(root_dir: PathBuf) -> ClassifyResult<Self> {
        let embedded = load_cleanroom_baseline()?;
        let mut recovery_notes = Vec::new();

        // 1. Load AppDock clean-room slot (isolated in `<root>/appdock/`).
        let appdock_dir = root_dir.join("appdock");
        let mut appdock_state = load_slot_state(&appdock_dir);
        let loaded_baseline = match load_verified_cleanroom_slot(&appdock_dir, &mut appdock_state) {
            Ok(Some(cat)) => cat,
            Ok(None) => embedded,
            Err(note) => {
                warn!("{note}");
                recovery_notes.push(note);
                embedded
            }
        };

        // 2. Load External UAD-NG slot (strictly isolated in `<root>/external/uad-ng/`).
        let ext_dir = root_dir.join("external").join("uad-ng");
        let mut external_state = load_slot_state(&ext_dir);
        let loaded_external = match load_verified_external_slot(&ext_dir, &mut external_state) {
            Ok(feed_opt) => feed_opt,
            Err(note) => {
                warn!("{note}");
                recovery_notes.push(note);
                None
            }
        };

        Ok(Self {
            root_dir,
            appdock_state,
            external_state,
            loaded_baseline,
            loaded_external,
            last_recovery_note: (!recovery_notes.is_empty()).then(|| recovery_notes.join(" | ")),
        })
    }

    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    pub fn last_recovery_note(&self) -> Option<&str> {
        self.last_recovery_note.as_deref()
    }

    /// Returns metadata for all installed catalogs (AppDock Clean-Room + optional External UAD-NG).
    pub fn installed_catalogs(&self) -> Vec<InstalledCatalogInfo> {
        let mut out = Vec::with_capacity(2);
        let appdock_info =
            self.appdock_state
                .current
                .clone()
                .unwrap_or_else(|| InstalledCatalogInfo {
                    catalog_id: self.loaded_baseline.catalog_id.clone(),
                    display_name: "AppDock Clean-Room Baseline".into(),
                    kind: CatalogKind::AppDockCleanRoom,
                    version: self.loaded_baseline.catalog_version.clone(),
                    license: self.loaded_baseline.license.clone(),
                    provenance_url: "https://github.com/phohoccode/appdock".into(),
                    source_origin: CatalogSourceOrigin::EmbeddedBaseline,
                    sha256: "embedded".into(),
                    entry_count: self.loaded_baseline.len(),
                    skipped_entries: 0,
                    signature_status: SignatureStatus::EmbeddedInBinary,
                    enabled: true,
                    installed_at: "bundled".into(),
                    has_rollback: self.appdock_state.previous.is_some(),
                    previous_version: self
                        .appdock_state
                        .previous
                        .as_ref()
                        .map(|p| p.version.clone()),
                });
        out.push(appdock_info);

        if let Some(ext) = &self.external_state.current {
            out.push(ext.clone());
        }
        out
    }

    /// Builds a [`ClassificationEngine`] reflecting the active installed catalogs and enable flags.
    pub fn build_engine(&self) -> ClassificationEngine {
        let mut engine = ClassificationEngine::from_catalog(self.loaded_baseline.clone());
        if let Some(ref ext) = self.loaded_external {
            engine.set_external_feed(Some(ext.clone()));
            let enabled = self
                .external_state
                .current
                .as_ref()
                .is_none_or(|m| m.enabled);
            engine.set_external_enabled(enabled);
        }
        engine
    }

    /// Imports an external UAD-NG JSON file from local disk (100% offline), validates it,
    /// verifies size & schema, preserves the previous version for rollback, and writes atomically
    /// into `<root>/external/uad-ng/`.
    pub fn import_external_uad_file(
        &mut self,
        path: &Path,
        license_acknowledged: bool,
    ) -> ClassifyResult<InstalledCatalogInfo> {
        if !license_acknowledged {
            return Err(ClassifyError::ExternalFeedLicenseNotAcknowledged);
        }
        let meta = std::fs::metadata(path).map_err(|source| ClassifyError::Io {
            path: path.display().to_string(),
            source,
        })?;
        if meta.len() > MAX_EXTERNAL_FEED_BYTES {
            return Err(ClassifyError::FileTooLarge {
                path: path.display().to_string(),
                limit_bytes: MAX_EXTERNAL_FEED_BYTES,
            });
        }
        let bytes = std::fs::read(path).map_err(|source| ClassifyError::Io {
            path: path.display().to_string(),
            source,
        })?;
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("uad_lists.json");
        let version = format!("local-{file_name}");
        self.install_external_uad_bytes(
            &bytes,
            &version,
            CatalogSourceOrigin::LocalImport,
            OFFICIAL_UAD_NG_REPO_URL,
            None,
            SignatureStatus::LocalUnverified,
            true,
        )
    }

    /// Downloads an external UAD-NG community JSON feed over HTTPS (strictly requires
    /// `explicit_consent_and_gpl_ack == true` and an `https://` URL), enforces the `8 MiB`
    /// streaming cap, validates schema, computes SHA-256, and swaps atomically.
    ///
    /// Explicitly marks `SignatureStatus::NotProvidedByUpstream` because upstream UAD-NG
    /// does not publish Ed25519 signatures.
    pub fn download_external_uad_https(
        &mut self,
        url: &str,
        explicit_consent_and_gpl_ack: bool,
    ) -> ClassifyResult<InstalledCatalogInfo> {
        if !explicit_consent_and_gpl_ack {
            return Err(ClassifyError::DownloadConsentRequired);
        }
        if !url.starts_with("https://") {
            return Err(ClassifyError::InsecureUrl(url.to_string()));
        }

        let bytes = fetch_bounded_https(url, MAX_EXTERNAL_FEED_BYTES)?;
        let version = format!(
            "uad-ng-{}",
            &Timestamp::now().to_string()[..10.min(Timestamp::now().to_string().len())]
        );
        self.install_external_uad_bytes(
            &bytes,
            &version,
            CatalogSourceOrigin::HttpsDownload,
            url,
            None,
            SignatureStatus::NotProvidedByUpstream,
            true,
        )
    }

    /// Core validated, atomic installer for external UAD-NG feed bytes (used by local import,
    /// HTTPS download, and deterministic checksum/interruption tests).
    #[allow(clippy::too_many_arguments)]
    pub fn install_external_uad_bytes(
        &mut self,
        bytes: &[u8],
        version: &str,
        source_origin: CatalogSourceOrigin,
        provenance_url: &str,
        expected_sha256: Option<&str>,
        signature_status: SignatureStatus,
        license_acknowledged: bool,
    ) -> ClassifyResult<InstalledCatalogInfo> {
        if !license_acknowledged {
            return Err(ClassifyError::ExternalFeedLicenseNotAcknowledged);
        }
        if bytes.len() as u64 > MAX_EXTERNAL_FEED_BYTES {
            return Err(ClassifyError::FileTooLarge {
                path: version.to_string(),
                limit_bytes: MAX_EXTERNAL_FEED_BYTES,
            });
        }

        let actual_sha = sha256_hex(bytes);
        if let Some(exp) = expected_sha256
            && !exp.eq_ignore_ascii_case(&actual_sha)
        {
            return Err(ClassifyError::ChecksumMismatch {
                expected: exp.to_string(),
                actual: actual_sha,
            });
        }

        let raw_str = std::str::from_utf8(bytes)
            .map_err(|e| ClassifyError::ValidationFailed(format!("Catalog is not UTF-8: {e}")))?;
        let source_label = format!("UAD-NG ({version})");
        let parsed = ExternalUadFeed::from_json_str(raw_str, source_label, true)?;

        let ext_dir = self.root_dir.join("external").join("uad-ng");
        let current_path = ext_dir.join("current.json");
        let previous_path = ext_dir.join("previous.json");

        // Preserve existing last-known-good file for rollback before swapping `current.json`.
        let mut prev_meta = self.external_state.previous.clone();
        if current_path.exists()
            && let Some(old_cur) = self.external_state.current.clone()
            && let Ok(old_bytes) = std::fs::read(&current_path)
        {
            atomic_write_file(&previous_path, &old_bytes)?;
            prev_meta = Some(old_cur);
        }

        atomic_write_file(&current_path, bytes)?;

        let info = InstalledCatalogInfo {
            catalog_id: "external-uad-ng".into(),
            display_name: "UAD-NG Community Package List".into(),
            kind: CatalogKind::ExternalCommunityUadNg,
            version: version.to_string(),
            license: "GPL-3.0".into(),
            provenance_url: provenance_url.to_string(),
            source_origin,
            sha256: actual_sha,
            entry_count: parsed.len(),
            skipped_entries: parsed.skipped_invalid_entries,
            signature_status,
            enabled: true,
            installed_at: Timestamp::now().to_string(),
            has_rollback: prev_meta.is_some(),
            previous_version: prev_meta.as_ref().map(|p| p.version.clone()),
        };

        self.external_state = PersistedSlotState {
            current: Some(info.clone()),
            previous: prev_meta,
        };
        save_slot_state(&ext_dir, &self.external_state)?;
        self.loaded_external = Some(parsed);

        info!(
            version = %info.version,
            entries = info.entry_count,
            sha256 = %info.sha256,
            "Installed isolated external UAD-NG catalog"
        );
        Ok(info)
    }

    /// Toggles Enable/Disable on the installed external UAD-NG catalog without deleting it.
    pub fn set_external_enabled(&mut self, enabled: bool) -> ClassifyResult<bool> {
        let Some(ref mut cur) = self.external_state.current else {
            return Ok(false);
        };
        cur.enabled = enabled;
        let ext_dir = self.root_dir.join("external").join("uad-ng");
        save_slot_state(&ext_dir, &self.external_state)?;
        Ok(enabled)
    }

    /// Rolls back the external UAD-NG catalog to its previous known-good version atomically.
    pub fn rollback_external_uad(&mut self) -> ClassifyResult<InstalledCatalogInfo> {
        let ext_dir = self.root_dir.join("external").join("uad-ng");
        let previous_path = ext_dir.join("previous.json");
        let current_path = ext_dir.join("current.json");

        let Some(prev_info) = self.external_state.previous.clone() else {
            return Err(ClassifyError::NoRollbackAvailable("external-uad-ng".into()));
        };
        let prev_bytes = std::fs::read(&previous_path).map_err(|source| ClassifyError::Io {
            path: previous_path.display().to_string(),
            source,
        })?;
        let actual_sha = sha256_hex(&prev_bytes);
        if !actual_sha.eq_ignore_ascii_case(&prev_info.sha256) {
            return Err(ClassifyError::ChecksumMismatch {
                expected: prev_info.sha256,
                actual: actual_sha,
            });
        }
        let raw_str = std::str::from_utf8(&prev_bytes).map_err(|e| {
            ClassifyError::ValidationFailed(format!("Rollback catalog is not UTF-8: {e}"))
        })?;
        let parsed = ExternalUadFeed::from_json_str(
            raw_str,
            format!("UAD-NG ({})", prev_info.version),
            true,
        )?;

        atomic_write_file(&current_path, &prev_bytes)?;
        let _ = std::fs::remove_file(&previous_path);

        let restored = InstalledCatalogInfo {
            has_rollback: false,
            previous_version: None,
            ..prev_info
        };
        self.external_state = PersistedSlotState {
            current: Some(restored.clone()),
            previous: None,
        };
        save_slot_state(&ext_dir, &self.external_state)?;
        self.loaded_external = Some(parsed);
        Ok(restored)
    }

    /// Removes the isolated external UAD-NG catalog completely and falls back to Clean-Room only.
    pub fn remove_external_uad(&mut self) -> ClassifyResult<()> {
        let ext_dir = self.root_dir.join("external").join("uad-ng");
        for fname in ["current.json", "previous.json", "state.json"] {
            let p = ext_dir.join(fname);
            if p.exists() {
                let _ = std::fs::remove_file(&p);
            }
        }
        self.external_state = PersistedSlotState::default();
        self.loaded_external = None;
        Ok(())
    }

    /// Verifies and atomically installs an **Ed25519-signed AppDock Clean-Room catalog update**
    /// (`Apache-2.0`). Rejects tampered payloads, invalid signatures, checksum mismatches,
    /// oversized files, or schema errors BEFORE modifying `current.json`.
    pub fn install_signed_appdock_catalog(
        &mut self,
        envelope: &SignedAppDockCatalogEnvelope,
        trusted_public_key_bytes: &[u8; 32],
        source_origin: CatalogSourceOrigin,
        provenance_url: &str,
    ) -> ClassifyResult<InstalledCatalogInfo> {
        if envelope.schema_version != 1 {
            return Err(ClassifyError::ValidationFailed(format!(
                "Unsupported signed catalog envelope schema_version {}",
                envelope.schema_version
            )));
        }
        let payload_bytes = envelope.payload_json.as_bytes();
        if payload_bytes.len() as u64 > MAX_CATALOG_BYTES {
            return Err(ClassifyError::FileTooLarge {
                path: envelope.catalog_version.clone(),
                limit_bytes: MAX_CATALOG_BYTES,
            });
        }

        // 1. Verify SHA-256 digest of payload.
        let actual_sha = sha256_hex(payload_bytes);
        if !actual_sha.eq_ignore_ascii_case(&envelope.payload_sha256) {
            return Err(ClassifyError::ChecksumMismatch {
                expected: envelope.payload_sha256.clone(),
                actual: actual_sha,
            });
        }

        // 2. Verify Ed25519 signature strictly against trusted public key.
        verify_ed25519_signature(
            trusted_public_key_bytes,
            payload_bytes,
            &envelope.ed25519_signature_hex,
        )?;
        let key_fp = sha256_hex(trusted_public_key_bytes)[..12].to_string();

        // 3. Validate clean-room catalog schema & every PackageId.
        let parsed = CleanRoomCatalog::from_json_str(&envelope.payload_json)?;
        if parsed.license != "Apache-2.0" {
            return Err(ClassifyError::ValidationFailed(format!(
                "AppDock clean-room catalog must use Apache-2.0 license, got '{}'",
                parsed.license
            )));
        }

        // 4. Atomic swap with previous-version preservation.
        let appdock_dir = self.root_dir.join("appdock");
        let current_path = appdock_dir.join("current.json");
        let previous_path = appdock_dir.join("previous.json");

        let mut prev_meta = self.appdock_state.previous.clone();
        if current_path.exists()
            && let Some(old_cur) = self.appdock_state.current.clone()
            && let Ok(old_bytes) = std::fs::read(&current_path)
        {
            atomic_write_file(&previous_path, &old_bytes)?;
            prev_meta = Some(old_cur);
        }

        atomic_write_file(&current_path, payload_bytes)?;

        let info = InstalledCatalogInfo {
            catalog_id: parsed.catalog_id.clone(),
            display_name: "AppDock Clean-Room Catalog".into(),
            kind: CatalogKind::AppDockCleanRoom,
            version: parsed.catalog_version.clone(),
            license: parsed.license.clone(),
            provenance_url: provenance_url.to_string(),
            source_origin,
            sha256: actual_sha,
            entry_count: parsed.len(),
            skipped_entries: 0,
            signature_status: SignatureStatus::VerifiedEd25519 {
                key_fingerprint: key_fp,
            },
            enabled: true,
            installed_at: Timestamp::now().to_string(),
            has_rollback: prev_meta.is_some(),
            previous_version: prev_meta.as_ref().map(|p| p.version.clone()),
        };

        self.appdock_state = PersistedSlotState {
            current: Some(info.clone()),
            previous: prev_meta,
        };
        save_slot_state(&appdock_dir, &self.appdock_state)?;
        self.loaded_baseline = parsed;
        Ok(info)
    }

    /// Rolls back an updated AppDock Clean-Room catalog to its previous version (or embedded baseline).
    pub fn rollback_appdock_catalog(&mut self) -> ClassifyResult<InstalledCatalogInfo> {
        let appdock_dir = self.root_dir.join("appdock");
        let previous_path = appdock_dir.join("previous.json");
        let current_path = appdock_dir.join("current.json");

        if let Some(prev_info) = self.appdock_state.previous.clone()
            && previous_path.exists()
        {
            let prev_bytes = std::fs::read(&previous_path).map_err(|source| ClassifyError::Io {
                path: previous_path.display().to_string(),
                source,
            })?;
            let actual_sha = sha256_hex(&prev_bytes);
            if !actual_sha.eq_ignore_ascii_case(&prev_info.sha256) {
                return Err(ClassifyError::ChecksumMismatch {
                    expected: prev_info.sha256,
                    actual: actual_sha,
                });
            }
            let raw_str = std::str::from_utf8(&prev_bytes).map_err(|e| {
                ClassifyError::ValidationFailed(format!("Rollback catalog is not UTF-8: {e}"))
            })?;
            let parsed = CleanRoomCatalog::from_json_str(raw_str)?;
            atomic_write_file(&current_path, &prev_bytes)?;
            let _ = std::fs::remove_file(&previous_path);

            let restored = InstalledCatalogInfo {
                has_rollback: false,
                previous_version: None,
                ..prev_info
            };
            self.appdock_state = PersistedSlotState {
                current: Some(restored.clone()),
                previous: None,
            };
            save_slot_state(&appdock_dir, &self.appdock_state)?;
            self.loaded_baseline = parsed;
            return Ok(restored);
        }

        if self.appdock_state.current.is_some() {
            // Roll back to embedded clean-room baseline.
            let _ = std::fs::remove_file(&current_path);
            let _ = std::fs::remove_file(&previous_path);
            let _ = std::fs::remove_file(appdock_dir.join("state.json"));
            self.appdock_state = PersistedSlotState::default();
            self.loaded_baseline = load_cleanroom_baseline()?;
            return Ok(self.installed_catalogs()[0].clone());
        }

        Err(ClassifyError::NoRollbackAvailable(
            "appdock-cleanroom-baseline".into(),
        ))
    }
}

/// Strictly verifies a hex-encoded 64-byte Ed25519 signature over `payload`.
pub fn verify_ed25519_signature(
    public_key_bytes: &[u8; 32],
    payload: &[u8],
    signature_hex: &str,
) -> ClassifyResult<()> {
    let sig_bytes = decode_hex_fixed::<64>(signature_hex).ok_or_else(|| {
        ClassifyError::InvalidSignature("signature must be 128 hex characters (64 bytes)".into())
    })?;
    let peer_key = UnparsedPublicKey::new(&ED25519, public_key_bytes);
    peer_key.verify(payload, &sig_bytes).map_err(|_| {
        ClassifyError::InvalidSignature("Ed25519 signature verification failed".into())
    })
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn decode_hex_fixed<const N: usize>(hex: &str) -> Option<[u8; N]> {
    let s = hex.trim();
    if s.len() != N * 2 {
        return None;
    }
    let mut out = [0u8; N];
    for (i, slot) in out.iter_mut().enumerate() {
        let byte_str = s.get(i * 2..i * 2 + 2)?;
        *slot = u8::from_str_radix(byte_str, 16).ok()?;
    }
    Some(out)
}

#[allow(deprecated)] // Intentional pure-ring TLS provider to avoid CMake/aws-lc-sys bloat on Windows GNU.
pub fn fetch_bounded_https(url: &str, max_bytes: u64) -> ClassifyResult<Vec<u8>> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .build();
    let agent: ureq::Agent = config.into();
    let resp = agent
        .get(url)
        .header("User-Agent", "AppDock-CatalogUpdater/0.1")
        .call()
        .map_err(|e| ClassifyError::Network(e.to_string()))?;

    let mut body = resp.into_body().into_reader();
    let mut out = Vec::new();
    let mut buf = vec![0u8; 32 * 1024];
    loop {
        let n = body
            .read(&mut buf)
            .map_err(|e| ClassifyError::Network(format!("stream read error: {e}")))?;
        if n == 0 {
            break;
        }
        if (out.len() + n) as u64 > max_bytes {
            return Err(ClassifyError::FileTooLarge {
                path: url.to_string(),
                limit_bytes: max_bytes,
            });
        }
        out.extend_from_slice(&buf[..n]);
    }
    Ok(out)
}

fn load_slot_state(dir: &Path) -> PersistedSlotState {
    let p = dir.join("state.json");
    if !p.exists() {
        return PersistedSlotState::default();
    }
    read_bounded_json(&p, 256 * 1024).unwrap_or_default()
}

fn save_slot_state(dir: &Path, state: &PersistedSlotState) -> ClassifyResult<()> {
    let bytes = serde_json::to_vec_pretty(state)?;
    atomic_write_file(&dir.join("state.json"), &bytes)?;
    Ok(())
}

fn load_verified_cleanroom_slot(
    dir: &Path,
    state: &mut PersistedSlotState,
) -> Result<Option<CleanRoomCatalog>, String> {
    let cur_path = dir.join("current.json");
    if let Some(ref meta) = state.current {
        match verify_and_parse_cleanroom(&cur_path, &meta.sha256) {
            Ok(cat) => return Ok(Some(cat)),
            Err(err_cur) => {
                // Automatic last-known-good fallback to `previous.json`!
                let prev_path = dir.join("previous.json");
                if let Some(prev_meta) = state.previous.clone()
                    && let Ok(prev_cat) = verify_and_parse_cleanroom(&prev_path, &prev_meta.sha256)
                {
                    if let Ok(prev_bytes) = std::fs::read(&prev_path) {
                        let _ = atomic_write_file(&cur_path, &prev_bytes);
                    }
                    state.current = Some(InstalledCatalogInfo {
                        has_rollback: false,
                        previous_version: None,
                        ..prev_meta
                    });
                    state.previous = None;
                    let _ = save_slot_state(dir, state);
                    return Ok(Some(prev_cat));
                }
                state.current = None;
                return Err(format!(
                    "AppDock cached catalog corrupted ({err_cur}); automatically fell back to embedded Apache-2.0 baseline."
                ));
            }
        }
    }
    Ok(None)
}

fn load_verified_external_slot(
    dir: &Path,
    state: &mut PersistedSlotState,
) -> Result<Option<ExternalUadFeed>, String> {
    let cur_path = dir.join("current.json");
    if let Some(ref meta) = state.current {
        match verify_and_parse_external(&cur_path, &meta.sha256, &meta.version) {
            Ok(feed) => return Ok(Some(feed)),
            Err(err_cur) => {
                let prev_path = dir.join("previous.json");
                if let Some(prev_meta) = state.previous.clone()
                    && let Ok(prev_feed) =
                        verify_and_parse_external(&prev_path, &prev_meta.sha256, &prev_meta.version)
                {
                    if let Ok(prev_bytes) = std::fs::read(&prev_path) {
                        let _ = atomic_write_file(&cur_path, &prev_bytes);
                    }
                    state.current = Some(InstalledCatalogInfo {
                        has_rollback: false,
                        previous_version: None,
                        ..prev_meta
                    });
                    state.previous = None;
                    let _ = save_slot_state(dir, state);
                    return Ok(Some(prev_feed));
                }
                state.current = None;
                return Err(format!(
                    "External cached catalog corrupted ({err_cur}); automatically disabled external feed and fell back to clean-room baseline."
                ));
            }
        }
    }
    Ok(None)
}

fn verify_and_parse_cleanroom(path: &Path, expected_sha: &str) -> Result<CleanRoomCatalog, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let actual = sha256_hex(&bytes);
    if !actual.eq_ignore_ascii_case(expected_sha) {
        return Err(format!("SHA-256 mismatch ({actual} != {expected_sha})"));
    }
    let raw = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    CleanRoomCatalog::from_json_str(raw).map_err(|e| e.to_string())
}

fn verify_and_parse_external(
    path: &Path,
    expected_sha: &str,
    version: &str,
) -> Result<ExternalUadFeed, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let actual = sha256_hex(&bytes);
    if !actual.eq_ignore_ascii_case(expected_sha) {
        return Err(format!("SHA-256 mismatch ({actual} != {expected_sha})"));
    }
    let raw = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    ExternalUadFeed::from_json_str(raw, format!("UAD-NG ({version})"), true)
        .map_err(|e| e.to_string())
}
