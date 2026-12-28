# Changelog

All notable changes to **AppDock** are documented in this file.

## [1.0.0] — Release Candidate Preparation (2026-12-28)

### Added
- **Phase 0 — Independent Workspace & Compliance Gates:**
  - Independent Rust workspace (`MIT OR Apache-2.0`), `unsafe_code = "forbid"`, strict Clippy pedantic lints (`unwrap_used = "deny"`, `panic = "deny"`), `cargo-deny` license & RustSec advisory enforcement (`deny.toml`), CI workflow.
- **Phase 1 — Pure-Rust ADB & Read-Only Android Scanner:**
  - Pure-Rust ADB smart-socket client (`appdock-adb`) with `host:track-devices-l`, `shell,v2` + legacy fallback, streaming `sync:SEND`/`RECV`/`STA2`, Wireless mDNS discovery, explicit user-initiated pairing/connect, and strict ADB Server Non-Interference.
  - Multi-device USB+Wi-Fi deduplication by `ro.serialno`, multi-user/profile discovery, 5-state package classification (`User`, `System`, `UpdatedSystem`, `Disabled`, `UninstalledForUser`), lazy `dumpsys package` parser, and crash-safe SQLite WAL (`synchronous = FULL`) store.
- **Phase 2 — Mandatory Safety Engine & Durable Transaction Journal:**
  - Immutable Hard Blocklist + OEM boot-critical guardrails + fail-closed live Dynamic Protection probes (active/last Launcher, IME, WebView provider, MDM Device/Profile Owner).
  - Sealed `ValidatedExecutionPlan`, zero-mutation `DryRunPlanner`, TOCTOU-protected `BatchExecutor`, SQLite WAL write-ahead journaling, zero blind retries on `Uncertain` outcomes, Package State Snapshot engine, and live-device journal reconciliation.
- **Phase 3 — 6-Tier Offline Classification Engine & Native Desktop GUI:**
  - 6-tier classification (`Recommended`, `Optional`, `Advanced`, `Expert`, `Unsafe`, `Unknown`), clean-room `Apache-2.0` baseline catalog with OEM/ROM/SDK rules, native `eframe` + `egui` desktop GUI with English (default) & Tiếng Việt localization and virtualized package table.
- **Phase 4 — Advanced App Management, Recovery Center, Profiles & `glow` Backend Optimization:**
  - Single & Split APK installation (`.apk`, multi-`.apk`, `.apks`/`.xapk`/`.apkm`) with Zip-Slip, ZIP-bomb, header consistency, and AXML validation, plus automatic `pm install-abandon` & `/data/local/tmp` cleanup.
  - Read-only Single & Split APK Export (`.apk`, `.apks`, Split Folder + `manifest.json` + SHA-256).
  - Recovery Center UI (Snapshot Diff & Selective Restore, 1-click Undo Proposal, Uninstalled System Apps Browser, Emergency Recovery Scripts `.bat`/`.sh`).
  - Portable Debloat Profiles (`.appdock-profile.json`) with OEM/ROM/SDK mismatch warnings and mandatory Safety Engine revalidation.
  - Empirical A/B benchmark (`wgpu` vs `glow`, N=5) leading to single **`eframe + glow`** graphics backend (~50% lower Working Set RAM, ~87% lower Private Memory, >6× faster first interactive frame).
- **Phase 5 — Isolated External UAD-NG Catalog Updater, Catalog Management GUI & Standalone CLI:**
  - Isolated `<app_data>/catalogs/external/uad-ng/` storage (`GPL-3.0` opt-in local import & HTTPS TLS download via `ureq`+`rustls`+`ring`), Ed25519 verification for AppDock-owned catalogs, SHA-256 cache integrity guard, atomic updates, rollback, last-known-good offline recovery, and cross-layer conflict reporting.
  - Dedicated **Catalogs & Coverage** GUI view with live 6-tier & OEM coverage stats.
  - Standalone `appdock-cli` binary sharing 100% of `appdock-core` and `SafetyEngine`.
- **Phase 6 — Final Security Audit & Release Engineering:**
  - Hardened Emergency Recovery Scripts (`.bat`/`.sh`) with pre-execution `adb` check, live `ro.serialno` physical serial verification, `pm list users` target user check, and interactive confirmation (`--yes` override).
  - Fixed Android 11+ `~` tilde path support in `ApkExporter` (discovered on live Android 13 OPPO Reno6 5G hardware).
  - Fixed Windows `adb start-server` inherited stderr pipe hang in `appdock-adb`.
  - Added individual `.apk` ZIP header consistency validation & duplicate-split detection in `ApkInstaller`.
  - Clarified external catalog integrity wording (distinguishing local SHA-256 cache guard from upstream cryptographic source authentication).
  - Generated release packaging, CycloneDX-style SBOM, dependency license report, SHA-256 checksums, User Guide, and Controlled Real-Device Mutation Test Plan.

### Deferred to v1.1+
- Optional read-only on-device DEX agent (`agent/`) for Adaptive/VectorDrawable icons (requires Android SDK `javac`/`d8` build toolchain; Pure-Shell remains the default).
- Host-side full AXML manifest & APK Signature Scheme v2/v3 pre-parsing prior to `pm install-commit`.
- Multi-OEM physical lab mutation QA matrix (Samsung One UI, Xiaomi MIUI/HyperOS, Pixel/AOSP, Work Profile MDM).
