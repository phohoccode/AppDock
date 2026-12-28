//! Offline 6-tier Android package Classification Engine for AppDock.
//!
//! Architecture & safety guarantees:
//! - 6 explicit tiers: `Recommended`, `Optional`, `Advanced`, `Expert`, `Unsafe`, `Unknown`
//! - `Unknown` is NEVER treated as safe
//! - Dynamic live protections & immutable Hard Blocklist ALWAYS take highest precedence
//! - Clean-room Apache-2.0 baseline catalog with OEM + ROM + Android SDK contextual rules
//! - Optional user-initiated External UAD-NG Feed Adapter (runtime import only; GPL-3.0
//!   attribution & license notice enforced; never bundled in AppDock repo or binaries)
//! - Zero AI/cloud APIs; 100% offline deterministic evaluation

pub mod catalog;
pub mod engine;
pub mod error;
pub mod external;
pub mod types;

pub use catalog::{CatalogCondition, CatalogFile, CatalogRule, load_cleanroom_baseline};
pub use engine::ClassificationEngine;
pub use error::{ClassifyError, ClassifyResult};
pub use external::{
    ExternalUadFeed, MAX_EXTERNAL_FEED_BYTES, UAD_NG_LICENSE_NOTICE_EN, UAD_NG_LICENSE_NOTICE_VI,
};
pub use types::{
    ClassificationConfidence, ClassificationResult, ClassificationSource, ClassificationTier,
};
