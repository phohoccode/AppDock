//! Offline 6-tier Android package Classification Engine & Safe Catalog Updater for AppDock.
//!
//! Architecture & safety guarantees:
//! - 6 explicit tiers: `Recommended`, `Optional`, `Advanced`, `Expert`, `Unsafe`, `Unknown`
//! - `Unknown` is NEVER treated as safe
//! - Dynamic live protections & immutable Hard Blocklist ALWAYS take highest precedence
//! - Clean-room Apache-2.0 baseline catalog with OEM + ROM + Android SDK contextual rules
//! - Isolated External UAD-NG Feed Adapter (`GPL-3.0`, runtime local import or user-consented
//!   HTTPS download; never bundled in AppDock repo or binaries)
//! - Safe Catalog Updater with SHA-256 checksums, Ed25519 verification for AppDock catalogs,
//!   atomic swaps, rollback, and automatic last-known-good offline fallback
//! - Zero AI/cloud APIs; 100% deterministic evaluation

pub mod catalog;
pub mod engine;
pub mod error;
pub mod external;
pub mod types;
pub mod updater;

pub use catalog::{CatalogCondition, CatalogFile, CatalogRule, load_cleanroom_baseline};
pub use engine::{ClassificationEngine, is_oem_namespace};
pub use error::{ClassifyError, ClassifyResult};
pub use external::{
    ExternalUadFeed, MAX_EXTERNAL_FEED_BYTES, UAD_NG_LICENSE_NOTICE_EN, UAD_NG_LICENSE_NOTICE_VI,
};
pub use types::{
    ClassificationConfidence, ClassificationConflict, ClassificationResult, ClassificationSource,
    ClassificationTier, CoverageSummary,
};
pub use updater::{
    CatalogKind, CatalogManager, CatalogSourceOrigin, InstalledCatalogInfo,
    OFFICIAL_UAD_NG_JSON_URL, OFFICIAL_UAD_NG_REPO_URL, SignatureStatus,
    SignedAppDockCatalogEnvelope, fetch_bounded_https, sha256_hex, verify_ed25519_signature,
};
