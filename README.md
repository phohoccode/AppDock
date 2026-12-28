# AppDock

**AppDock** is an open-source, native Rust, **local-first & offline-first** desktop and CLI application manager for **non-rooted Android devices** over USB and Wireless ADB.

> **Important Safety & Scope Disclosures**
> - **No Root Required:** AppDock operates exclusively over standard Android Debug Bridge (`adb`). It does not root devices, unlock bootloaders, or modify system partitions.
> - **Package State Snapshot ≠ App Data Backup:** Snapshots record installed/disabled/uninstalled package states only. **APK Export** extracts installation `.apk`/`.apks` files only. Neither backs up internal user data (`/data/data`), which non-root ADB cannot reliably back up on modern Android.
> - **Safety First:** Every package state mutation is validated by `SafetyEngine` (`ValidatedExecutionPlan`), protected by an immutable Hard Blocklist and live fail-closed Dynamic Protection probes (active Launcher, IME, WebView provider, Device/Profile Owner MDM), and recorded in a crash-safe SQLite WAL (`synchronous = FULL`) transaction journal.

---

## Verified Capabilities

- **Pure-Rust ADB Smart Socket Client (`appdock-adb`):**
  - Speaks directly to local ADB (`127.0.0.1:5037` / `ANDROID_ADB_SERVER_PORT`).
  - **ADB Server Non-Interference:** Connects to an existing ADB server when running and **never** runs `adb kill-server` or restarts a server owned by another tool (Android Studio, `scrcpy`, etc.).
  - Supports `host:devices-l`, `host:track-devices-l`, `shell,v2` (with legacy `shell:` sentinel fallback), streaming `sync:SEND`/`RECV`/`STA2`, Wireless mDNS discovery, and explicit user-initiated Wireless Debugging pairing/connect.
- **Multi-Device & Multi-User Android Scanner (`appdock-android`):**
  - Deduplicates USB + Wi-Fi transports by hardware `physical_serial` (`ro.serialno`).
  - Discovers multiple Android users/profiles (`User 0`, Work Profile, Clone/Dual App users) and never hardcodes user `0`.
  - Classifies all 5 package states: `User`, `System`, `UpdatedSystem`, `Disabled`, `UninstalledForUser`.
- **Mandatory Safety Engine & Crash-Safe Executor (`appdock-safety`, `appdock-core`):**
  - Immutable Hard Blocklist + live Dynamic Protection probes (fail-closed if any mandatory probe cannot be verified).
  - Sealed `ValidatedExecutionPlan` — neither GUI nor CLI can bypass Safety Engine. Expert Mode never bypasses Hard Blocklist or Dynamic Protections.
  - Zero-mutation **Dry-Run Preview**, pre-execution TOCTOU revalidation, per-device locking, cooperative cancellation, no blind retries on `Uncertain` outcomes, and post-condition verification.
- **APK & Split APK Management (`appdock-core`):**
  - Install single `.apk`, multi-split `.apk`, and `.apks`/`.xapk`/`.apkm` bundles via `pm install-create/write/commit`, with ZIP local/central header consistency checks, Zip-Slip path traversal defense, ZIP-bomb ratio defense, binary `AndroidManifest.xml` validation, automatic `pm install-abandon`, and `/data/local/tmp` cleanup.
  - Read-only single & split APK Export (`.apk`, `.apks`, or Split Folder + `manifest.json` + SHA-256).
- **Recovery Center & Debloat Profiles:**
  - SQLite WAL Operation History, Live-Device Journal Reconciliation, 1-click Undo Proposal (routed through Dry Run & Safety Engine), Snapshot Diff & Selective Restore, Uninstalled System Apps Browser, and hardened Emergency Recovery Scripts (`.bat` & `.sh` with live `ro.serialno` + `pm list users` checks).
  - Portable `.appdock-profile.json` export/import with OEM/ROM/SDK mismatch warnings and mandatory target-device revalidation.
- **Offline 6-Tier Classification & Isolated External Catalog (`appdock-classify`):**
  - 6 tiers: `Recommended`, `Optional`, `Advanced`, `Expert`, `Unsafe`, `Unknown` (`Unknown` is **never** assumed safe).
  - Bundled clean-room `Apache-2.0` baseline catalog (`catalog/rules/baseline_v1.json`) with OEM/ROM/SDK contextual rules.
  - Optional user-consented **External UAD-NG Community Catalog** (`GPL-3.0`) stored in strictly isolated user cache (`<app_data>/catalogs/external/uad-ng/`), never bundled in AppDock's repo or binaries. Supports offline local import, HTTPS TLS download, enable/disable toggle, rollback, last-known-good recovery, and cross-layer conflict reporting.
  - Ed25519 signature verification (`ring`) for AppDock-owned catalog updates.
- **Native Desktop GUI (`appdock-gui`) & Companion CLI (`appdock-cli`):**
  - Native Rust GUI built with `eframe` + `egui` + `egui_extras` (`glow` backend, selected via empirical A/B benchmark over `wgpu` for ~50% lower RAM, ~87% lower Private Memory, and >6× faster startup).
  - Bilingual **English (default) & Tiếng Việt** UI, Dark/Light theme, virtualized package table, event-driven idle repaint (`~0%` idle CPU).
  - Standalone `appdock-cli` sharing 100% of `appdock-core` and `SafetyEngine`.

---

## Supported Platform Matrix

| Platform | Desktop GUI (`appdock`) | CLI (`appdock-cli`) | Verification Status |
|---|---|---|---|
| **Windows 10 / 11 (`x86_64`)** | Supported (OpenGL 2.1+ via `glow`) | Supported | **Verified** (build, automated tests, live OPPO Reno6 5G read-only GUI/CLI) |
| **Linux (`x86_64`)** | Designed / CI target | Designed / CI target | Cross-platform crates & `cargo-deny` target checked; native desktop QA pending |
| **macOS (`aarch64` / `x86_64`)** | Designed / CI target | Designed / CI target | Cross-platform crates & `cargo-deny` target checked; native desktop QA pending |

### Android / OEM Verification Status (Honest Disclosure)

- **Verified Read-Only on Real Hardware:** OPPO Reno6 5G (`CPH2251`, ColorOS, Android 13 / SDK 33, Wi-Fi TCP/IP ADB, multi-user `0`/`10`/`999`, 413 packages, Split APK export).
- **Verified via Stateful Mock ADB TCP Integration Tests:** Full mutation lifecycle (`Disable`, `Enable`, `UninstallForUser`, `RestoreExisting`), Split APK install/export, disconnect/timeout recovery, TOCTOU, device swap, multi-user `--user 10` & restricted user `95`, MIUI/One UI/ColorOS blocklist rules.
- **Pending Multi-OEM Real-Device Lab Verification:** Real-device mutation runs on Pixel/AOSP, Samsung One UI, Xiaomi MIUI/HyperOS, and managed Work Profile (MDM) devices have not yet been executed (see [docs/REAL_DEVICE_MUTATION_TEST_PLAN.md](docs/REAL_DEVICE_MUTATION_TEST_PLAN.md)). AppDock does **not** claim 100% compatibility across every OEM ROM without direct test evidence.

---

## Quick Start

See [docs/USER_GUIDE.md](docs/USER_GUIDE.md) for full installation, ADB setup, troubleshooting, safety warnings, and recovery limitations.

### Build from Source

Prerequisites: Rust `1.89+` (2024 edition) and Android Platform Tools (`adb`).

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets --locked
cargo deny check
cargo build --release --locked -p appdock-gui -p appdock-cli
```

Run Desktop GUI:
```bash
./target/release/appdock
```

Run CLI (read-only examples):
```bash
./target/release/appdock-cli devices
./target/release/appdock-cli scan --user 0
./target/release/appdock-cli classify --user 0
./target/release/appdock-cli plan --user 0 --action disable com.facebook.system
```

---

## Workspace Architecture

```text
AppDock/
├── catalog/              # Clean-room Apache-2.0 baseline catalog (zero GPL data)
├── crates/
│   ├── appdock-adb/      # Pure-Rust ADB smart-socket client, shell_v2, sync, wireless mDNS
│   ├── appdock-android/  # Read-only device fingerprint, multi-user & package scanner, dumpsys parser
│   ├── appdock-store/    # SQLite WAL (synchronous=FULL) store, migrations, caches, journal & snapshots
│   ├── appdock-safety/   # Immutable Hard Blocklist, Dynamic Protection probes, sealed ValidatedExecutionPlan
│   ├── appdock-classify/ # 6-tier offline classifier, isolated external UAD-NG adapter, Safe Catalog Updater
│   ├── appdock-core/     # DryRunPlanner, BatchExecutor, Snapshot, Recovery, APK Install/Export, Profiles
│   ├── appdock-gui/      # Native desktop GUI (eframe + egui + glow, EN/VI)
│   └── appdock-cli/      # Standalone CLI sharing 100% of appdock-core & SafetyEngine
├── docs/                 # Architecture, User Guide, Safety/Recovery docs & Real-Device Test Plan
├── deny.toml             # Automated cargo-deny license & RustSec advisory enforcement
└── THIRD-PARTY-NOTICES.md
```

---

## Licensing & Provenance

- **AppDock Source Code:** Dual-licensed under **`MIT OR Apache-2.0`** ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
- **AppDock Clean-Room Catalog (`catalog/`):** **`Apache-2.0`** ([catalog/LICENSE](catalog/LICENSE)).
- **External Community Catalog (Optional, Not Bundled):** Users may opt in at runtime to import or download `uad_lists.json` from [Universal-Debloater-Alliance/universal-android-debloater-next-generation](https://github.com/Universal-Debloater-Alliance/universal-android-debloater-next-generation) (**`GPL-3.0`**). AppDock never bundles GPL-3.0 data in its repository or release binaries and preserves upstream license attribution verbatim.
- See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) for adapted code and embedded fallback font attributions.
