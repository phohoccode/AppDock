# Changelog

All notable changes to **AppDock** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Workspace crates currently declare version `1.0.0` in `Cargo.toml`, and no Git tag or public GitHub Release has been published yet; all work on `main` is therefore listed under `[Unreleased]`.

## [Unreleased]

### Added
- **Independent Rust Workspace & Compliance Gates:**
  - 8-crate Rust workspace (`MIT OR Apache-2.0`) with `unsafe_code = "forbid"`, Clippy pedantic lints (`unwrap_used = "deny"`, `panic = "deny"`), `cargo-deny` license/advisory enforcement (`deny.toml`), and GitHub Actions CI across Windows, Linux, and macOS.
- **Pure-Rust ADB Client & Read-Only Android Scanner (`appdock-adb`, `appdock-android`, `appdock-store`):**
  - Pure-Rust ADB smart-socket client supporting `host:devices-l`, `host:track-devices-l`, `shell,v2` (with legacy fallback), streaming `sync:SEND`/`RECV`/`STA2`, Wireless mDNS discovery, explicit Wireless Debugging pairing/connect, and strict ADB Server Non-Interference.
  - Multi-device USB + Wi-Fi deduplication by `ro.serialno`, multi-user/profile discovery, 5-state package classification (`User`, `System`, `UpdatedSystem`, `Disabled`, `UninstalledForUser`), lazy `dumpsys package` inspection, and SQLite WAL (`synchronous = FULL`) storage.
- **Mandatory Safety Engine & Crash-Safe Execution (`appdock-safety`, `appdock-core`):**
  - Immutable Hard Blocklist + OEM boot-critical guardrails + fail-closed live Dynamic Protection probes (active/last Launcher, IME, WebView provider, Device/Profile Owner MDM).
  - Sealed `ValidatedExecutionPlan`, zero-mutation `DryRunPlanner`, TOCTOU-revalidated `BatchExecutor`, SQLite WAL write-ahead journaling, zero blind retries on uncertain outcomes, Package State Snapshots, and live-device journal reconciliation.
- **APK Management, Recovery Center & Debloat Profiles (`appdock-core`):**
  - Single & Split APK installation (`.apk`, multi-`.apk`, `.apks`/`.xapk`/`.apkm`) with Zip-Slip, ZIP-bomb, header consistency, duplicate-split, and `AndroidManifest.xml` validation plus automatic `pm install-abandon` and `/data/local/tmp` cleanup.
  - Read-only Single & Split APK Export (`.apk`, `.apks`, or Split Folder + `manifest.json` + SHA-256).
  - Recovery Center (Snapshot Diff & Selective Restore, 1-click Undo proposals, Uninstalled System Apps browser, and hardened `.bat`/`.sh` emergency recovery scripts verifying `ro.serialno` and target Android user).
  - Portable `.appdock-profile.json` export/import with OEM/ROM/SDK mismatch warnings and mandatory target-device safety revalidation.
- **6-Tier Offline Classification & Isolated External Catalog (`appdock-classify`):**
  - Bundled clean-room `Apache-2.0` baseline rules (`catalog/rules/baseline_v1.json`) with OEM/ROM/SDK contextual matching.
  - Optional user-consented external UAD-NG (`GPL-3.0`) catalog stored in isolated `<app_data>/catalogs/external/uad-ng/` with offline JSON import, HTTPS TLS download, rollback, last-known-good fallback, Ed25519 verification for AppDock-owned feeds, and conflict reporting.
- **Apple HIG Desktop GUI (`appdock-gui`) & Companion CLI (`appdock-cli`):**
  - Native desktop GUI built on `eframe` + `egui` + `glow` with Apple macOS Light (default) and Dark palettes, bilingual English (default) & Tiếng Việt support, 4 streamlined spaces (`Apps`, `Recovery`, `Profiles`, `Settings`), official Lucide `1.96.0` vector icons (`MIT AND ISC`), and optical `mesh_bounds` icon-to-text alignment.
  - **Hybrid App Icons:** Instant category/monogram Apple squircles (`30×30` table, `44×44` Inspector, `24×24` Review/Recovery) upgraded lazily with real `.png`/`.webp` APK icons (`64×64` normalized) cached in SQLite LRU (`50 MiB / 1,000 icons`) with Wi-Fi (`25 MiB`) / USB (`60 MiB`) auto-pull caps and manual load for oversized APKs.
  - Standalone `appdock-cli` binary sharing 100% of `appdock-core` and `SafetyEngine`.

### Changed
- Standardized desktop GUI on the single **`eframe + glow`** graphics backend following empirical N=5 A/B benchmarks against `wgpu` (~50% lower Working Set RAM, ~87% lower Private Memory, >6× faster first interactive frame).
- Consolidated 7 initial GUI tabs into 4 clean workspaces (`Apps`, `Recovery`, `Profiles`, `Settings`) and moved technical ADB telemetry into `Settings → Diagnostics`.
- Standardized inline control heights (`34px`) and compact pill badges (`22px`) across tables, toolbars, and cards.

### Fixed
- Fixed Android 11+ `~` tilde path rejection in `ApkExporter` (discovered on live Android 13 OPPO Reno6 5G hardware).
- Fixed Windows `adb start-server` inherited stderr pipe hang in `appdock-adb`.
- Fixed narrow-window Inspector/scrollbar overlap and maximized-window table whitespace void by promoting the Inspector to a top-level sibling panel and using clipped responsive columns.
- Fixed 5 GUI interaction issues: top-bar `Refresh` now rescans the active device's packages and clears disconnected devices; full-row clicks select apps anywhere on a row; `Filters` checkboxes work when switching from `Safe to Clean`; `Show/Hide Info` always toggles cleanly; and `Disable`/`Remove`/`Connect`/`Pair` provide immediate loading/validation feedback.

### Security
- Hardened Emergency Recovery Scripts (`.bat`/`.sh`) with `adb` availability checks, live `ro.serialno` identity verification, `pm list users` target user checks, and interactive confirmation (`--yes` override).
- Added individual `.apk` ZIP local/central header consistency checks and SHA-256 duplicate-split rejection in `ApkInstaller`.
- Clarified external catalog integrity wording to distinguish local SHA-256 cache tamper protection from upstream cryptographic source authentication.

### Deferred / Planned (`v1.1+`)
- Optional read-only on-device DEX agent for Adaptive/VectorDrawable-only icons and localized system app labels (Pure-Shell remains the default).
- Host-side full AXML manifest & APK Signature Scheme v2/v3 pre-parsing prior to `pm install-commit`.
- Multi-OEM real-device mutation lab QA matrix (Samsung One UI, Xiaomi MIUI/HyperOS, Pixel/AOSP, Work Profile MDM).
