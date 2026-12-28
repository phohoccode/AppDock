<div align="center">

# AppDock

**Local-first, safety-enforced Android app manager & debloater for desktop and CLI.**

Manage user and system packages on non-rooted Android devices over USB and Wireless ADB — built in pure Rust with mandatory dry-run validation, crash-safe journaling, and zero telemetry.

[![CI](https://github.com/phohoccode/AppDock/actions/workflows/ci.yml/badge.svg)](https://github.com/phohoccode/AppDock/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Rust 1.89+](https://img.shields.io/badge/Rust-1.89%2B-orange.svg)](rust-toolchain.toml)
[![Platforms](https://img.shields.io/badge/Platforms-Windows%20%7C%20Linux%20%7C%20macOS-lightgrey.svg)](#platform--device-compatibility)

**English** | [Tiếng Việt](README.vi.md)

[Features](#key-features) • [Quick Start](#quick-start) • [Architecture](#architecture-overview) • [CLI Reference](docs/CLI_REFERENCE.md) • [User Guide](docs/USER_GUIDE.md) • [Security](SECURITY.md)

</div>

---

## Overview

**AppDock** is an open-source, native Rust desktop application (`appdock`) and companion CLI (`appdock-cli`) for inspecting, installing, exporting, disabling, removing, and restoring Android applications without root access.

Unlike ad-hoc shell scripts or Electron wrappers, AppDock speaks directly to the local ADB smart socket in pure Rust, never kills or restarts an ADB server owned by another tool, and enforces a mandatory **Safety Engine** before any package state mutation can run.

> **Important Scope & Safety Boundaries**
> - **No root required:** Operates strictly over standard Android Debug Bridge (`adb`). Does not root devices, unlock bootloaders, or modify system partitions.
> - **Snapshots and APK exports are not full app data backups:** Package State Snapshots record enabled/disabled/removed states only. APK Export extracts installation `.apk`/`.apks` binaries only. Neither backs up private `/data/data` user databases.
> - **Pre-release status:** Workspace crates are versioned `1.0.0` in `Cargo.toml`, with no published GitHub Release tag yet. See [Platform & Device Compatibility](#platform--device-compatibility) and [Known Limitations](#known-limitations) for verified coverage.

---

## Why AppDock?

- **Safety enforced in code, not just UI warnings:** Every mutation (`Disable`, `Enable`, `UninstallForUser`, `RestoreExisting`) must produce a sealed `ValidatedExecutionPlan` via `SafetyEngine`. Neither the GUI nor CLI can bypass the immutable Hard Blocklist or live fail-closed Dynamic Protections (active Launcher, active/last IME keyboard, WebView provider, and Device/Profile Owner MDM).
- **Zero-interference ADB client:** Connects directly to `127.0.0.1:5037` (or `ANDROID_ADB_SERVER_PORT`). Never runs `adb kill-server` or disrupts Android Studio, `scrcpy`, or existing sessions.
- **Crash-consistent recovery:** Records intent to an on-disk SQLite WAL (`synchronous = FULL`) journal before sending ADB commands, never blindly retries uncertain outcomes after a cable disconnect, and reconciles against live device state.
- **Native speed & offline privacy:** Single-binary Rust desktop app (`eframe` + `egui` + `glow`) with zero telemetry, zero cloud/AI dependencies, and clean-room `Apache-2.0` baseline rules.

---

## Key Features

| Capability | Status | Details |
| :--- | :---: | :--- |
| **Pure-Rust ADB Client** (`USB` & `Wi-Fi`) | **Available** | `host:devices-l`, `host:track-devices-l`, `shell,v2` + legacy fallback, streaming `sync:SEND`/`RECV`/`STA2`, mDNS discovery, user-initiated Android 11+ Wireless Debugging pairing/connect. |
| **Multi-Device & Multi-User Scanner** | **Available** | Deduplicates USB + Wi-Fi transports by hardware `ro.serialno`; discovers all accessible Android profiles (`User 0`, Work Profile, Clone/Dual App users) and classifies `User`, `System`, `UpdatedSystem`, `Disabled`, and `UninstalledForUser`. |
| **Mandatory Safety Engine & Review Sheet** | **Available** | Immutable Hard Blocklist + fail-closed Dynamic Protection probes; zero-mutation Dry Run preview; TOCTOU pre-flight revalidation; Safe Mode (prefers `Disable` over system uninstall) and Expert Mode (never bypasses core protections). |
| **Hybrid App Icons & Optical HIG UI** | **Available** | Apple macOS-inspired Light/Dark GUI (English & Tiếng Việt), instant category/monogram squircles (`0 ms`) upgraded lazily with real `.png`/`.webp` APK icons cached in SQLite LRU (`50 MiB / 1,000 icons`). |
| **APK & Split APK Install / Export** | **Available** | Installs single `.apk`, multi-split `.apk`, and `.apks`/`.xapk`/`.apkm` bundles with Zip-Slip, ZIP-bomb, header consistency, duplicate-split, and `AndroidManifest.xml` checks. Exports `.apk`, `.apks`, or split folders with SHA-256 manifests. |
| **Recovery Center & Debloat Profiles** | **Available** | Package State Snapshots + diff/selective restore, 1-click Undo proposals, Uninstalled System Apps browser, hardened `.bat`/`.sh` emergency scripts (verifies `ro.serialno` & target user), and portable `.appdock-profile.json` with cross-device warnings. |
| **6-Tier Offline Classification & External Feed** | **Available** | Bundled clean-room `Apache-2.0` rules (`catalog/rules/baseline_v1.json`) + optional isolated user-consented **UAD-NG** (`GPL-3.0`) import/HTTPS download with rollback and conflict transparency. `Unknown` is never assumed safe. |
| **Companion CLI (`appdock-cli`)** | **Available** | Full scriptable CLI sharing 100% of `appdock-core` and `SafetyEngine`. |
| **On-Device Read-Only DEX Agent** | **Planned (`v1.1+`)** | Optional helper for Adaptive/VectorDrawable-only icons and localized system labels (Pure-Shell remains the default). |

---

## Platform & Device Compatibility

### Host Operating Systems

| OS | Desktop GUI (`appdock`) | CLI (`appdock-cli`) | Verification Status |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11 (`x86_64`)** | Supported (OpenGL 2.1+ via `glow`) | Supported | **Verified** — local release build, 72 automated tests, live OPPO Reno6 5G GUI/CLI, portable ZIP test |
| **Linux (`x86_64`)** | Supported (build from source) | Supported (build from source) | **CI Verified** — `cargo clippy` & `cargo test` on `ubuntu-latest`; native desktop QA pending |
| **macOS (`aarch64` / `x86_64`)** | Supported (build from source) | Supported (build from source) | **CI Verified** — `cargo clippy` & `cargo test` on `macos-latest`; native desktop QA pending |

### Android & OEM Coverage (Transparent Disclosure)

- **Real-Device Verified:** OPPO Reno6 5G (`CPH2251`, ColorOS, Android 13 / SDK 33) over both USB and Wireless ADB — multi-user discovery (`0`, `10`, `999`), 400+ package scan, live Dynamic Protections, 3-split `.apks` export, Hybrid APK icon extraction, and Safety-Engine-validated user-app adware removal (`apply --confirm`).
- **Mock ADB Integration Verified:** Full mutation lifecycle (`Disable`, `Enable`, `UninstallForUser`, `RestoreExisting`), Split APK install/export, disconnect/timeout recovery, TOCTOU, device swap, multi-user `--user 10` & restricted user `95`, and MIUI/One UI/ColorOS blocklist rules.
- **Pending Multi-OEM Lab QA:** Physical mutation verification on Google Pixel (AOSP), Samsung One UI, Xiaomi MIUI/HyperOS, and managed Work Profile (MDM) devices is tracked in [docs/REAL_DEVICE_MUTATION_TEST_PLAN.md](docs/REAL_DEVICE_MUTATION_TEST_PLAN.md). AppDock does **not** claim universal compatibility across untested OEM ROMs.

---

## System Requirements

- **Runtime:** [Android SDK Platform Tools (`adb`)](https://developer.android.com/tools/releases/platform-tools) on `PATH`, installed via Android Studio, or placed in `<app_data>/tools/platform-tools/`.
- **Graphics (GUI):** OpenGL 2.1+ compatible GPU driver (or Mesa3D software fallback on headless/RDP Windows hosts).
- **Android Device:** Android 7.0+ (SDK 24+) recommended with **USB Debugging** (or Android 11+ **Wireless Debugging**) enabled. No root required.
- **Build from Source:** Rust `1.89+` (Edition 2024).

---

## Quick Start

### 1. Build from Source

```bash
git clone https://github.com/phohoccode/AppDock.git
cd AppDock
cargo build --release --locked -p appdock-gui -p appdock-cli
```

### 2. Launch the Desktop GUI

```bash
# Windows
.\target\release\appdock.exe

# Linux / macOS
./target/release/appdock
```

Optional GUI flags: `--theme light|dark`, `--lang en|vi`, `--tab apps|clean|recovery|profiles|settings`, `--window-size 1280x800`.

### 3. Common CLI Commands

```bash
# List connected USB & Wi-Fi devices (deduplicated by hardware serial)
appdock-cli devices

# Read-only package scan for Android user 0
appdock-cli scan --user 0

# 6-tier offline classification & coverage summary
appdock-cli classify --user 0

# Zero-mutation Dry Run preview (always validated by Safety Engine)
appdock-cli plan --user 0 --action disable com.facebook.system

# Export an installed app's APK / Split .apks (install files only, excludes app data)
appdock-cli export --user 0 --out ./exports --format auto com.example.app
```

See [docs/USER_GUIDE.md](docs/USER_GUIDE.md) for device preparation & workflows, and [docs/CLI_REFERENCE.md](docs/CLI_REFERENCE.md) for every subcommand and flag.

---

## Architecture Overview

AppDock is organized as an independent 8-crate Rust workspace enforcing strict separation between read-only discovery, safety validation, persistence, and UI/CLI presentation:

```mermaid
flowchart TB
    GUI["appdock-gui<br/>(eframe + egui + glow, EN/VI)"]
    CLI["appdock-cli<br/>(Standalone CLI)"]
    CORE["appdock-core<br/>(DryRunPlanner, BatchExecutor, Snapshot,<br/>Recovery, APK Install/Export, Profiles)"]
    SAFETY["appdock-safety<br/>(Hard Blocklist, Dynamic Probes,<br/>Sealed ValidatedExecutionPlan)"]
    CLASSIFY["appdock-classify<br/>(6-Tier Engine, Clean-Room Catalog,<br/>Isolated UAD-NG Updater)"]
    STORE["appdock-store<br/>(SQLite WAL synchronous=FULL,<br/>Journal, Snapshots, LRU Icon Cache)"]
    ANDROID["appdock-android<br/>(Device Fingerprint, Multi-User,<br/>Package Scanner, dumpsys Parser)"]
    ADB["appdock-adb<br/>(Pure-Rust Smart Socket Client,<br/>shell_v2, sync, Wireless mDNS)"]

    GUI --> CORE
    GUI --> CLASSIFY
    CLI --> CORE
    CLI --> CLASSIFY
    CORE --> SAFETY
    CORE --> STORE
    CORE --> ANDROID
    CLASSIFY --> SAFETY
    SAFETY --> ANDROID
    ANDROID --> ADB
```

### Project Structure

```text
AppDock/
├── catalog/              # Clean-room Apache-2.0 baseline catalog (zero GPL data)
├── crates/
│   ├── appdock-adb/      # Pure-Rust ADB smart-socket client, shell_v2, sync, wireless mDNS
│   ├── appdock-android/  # Device fingerprinting, multi-user discovery, package scanner
│   ├── appdock-store/    # SQLite WAL store, migrations, journal, snapshots, LRU icon cache
│   ├── appdock-safety/   # Immutable Hard Blocklist, Dynamic Probes, ValidatedExecutionPlan
│   ├── appdock-classify/ # 6-tier offline classifier, isolated external UAD-NG adapter & updater
│   ├── appdock-core/     # DryRunPlanner, BatchExecutor, Recovery, APK Install/Export, Profiles
│   ├── appdock-gui/      # Native desktop GUI (eframe + egui + glow, Lucide icons, Hybrid APK icons)
│   └── appdock-cli/      # Standalone CLI sharing 100% of appdock-core & SafetyEngine
├── docs/                 # User Guide, CLI Reference, Architecture, Safety & Test Matrix docs
├── .github/              # CI workflow (Windows/Linux/macOS), Issue & PR templates
├── deny.toml             # Automated cargo-deny license & RustSec advisory enforcement
└── THIRD-PARTY-NOTICES.md
```

---

## Measured Performance

Measured on **Windows 11 `x86_64`** (12 logical cores, Intel UHD Graphics + NVIDIA GeForce RTX 3050 Laptop GPU, Rust release build `--locked`, `eframe + glow` backend) connected to a real **OPPO Reno6 5G** (413 packages + 5,415 external UAD-NG rules):

| Metric | Measured Result | Methodology |
| :--- | :--- | :--- |
| **Executable Size** (`appdock` / `appdock-cli`) | `14.54 MB` / `7.29 MB` | Release build (`eframe + glow` + Lucide font + PNG/WebP icon decoder) |
| **GUI Frame Time (P50 / P95 / P99)** | `391 µs` / `480 µs` / `508 µs` | Real-device `--bench-perf` (60 interactive frames, 413 rows) |
| **Search & Filter Latency** | `60 µs` (413 rows) | Real-device `--bench-perf` precomputed index |
| **Memory & 30s Soak Stability** | `115.9 MB` WS / `59.8 MB` Private (`0.00 MB` growth) | Live 30-second GUI idle soak (`~0.03%` host CPU, event-driven repaint) |
| **Synthetic Scale Benchmark** | `8.33 ms` parse (10,000 rules), `1.15 ms` classify (2,000 pkgs) | Unit benchmark (`updater_and_scale_tests.rs`) |

*Note: Figures reflect measured performance on the test hardware listed above and will vary by GPU driver, USB/Wi-Fi latency, and device package count. Selecting `glow` over `wgpu` was backed by an N=5 A/B benchmark (~50% lower Working Set RAM and >6× faster startup).*

---

## Testing & Verification

Run the full verification suite locally (matches CI):

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets --locked
cargo deny check
```

Workspace test coverage includes **72 automated unit and stateful Mock ADB TCP integration tests** covering ADB wire framing/`shell,v2`/`sync`, multi-user scanning, Hard Blocklist & fail-closed Dynamic Protections, Expert Mode non-bypass, TOCTOU & device-swap aborts, crash-consistent WAL journal reconciliation, Zip-Slip/ZIP-bomb defenses, catalog rollback/conflict precedence, and APK icon extraction.

---

## Documentation

### User & Operator Guides
- [User Guide (Installation, Workflows & Troubleshooting)](docs/USER_GUIDE.md)
- [CLI Reference (`appdock-cli`)](docs/CLI_REFERENCE.md)
- [Real-Device Controlled Mutation Test Plan](docs/REAL_DEVICE_MUTATION_TEST_PLAN.md)
- [Support & Help](SUPPORT.md)

### Architecture & Engineering Design
- [Tech Stack & System Architecture](docs/TECH_STACK_AND_ARCHITECTURE.md)
- [Safety & Recovery Design](docs/SAFETY_AND_RECOVERY.md)
- [Android Package Management](docs/ANDROID_PACKAGE_MANAGEMENT.md)
- [Debloat Classification Engine](docs/DEBLOAT_CLASSIFICATION_ENGINE.md)
- [UI/UX & Performance Plan](docs/UI_UX_AND_PERFORMANCE_PLAN.md)
- [Competitor & License Analysis](docs/COMPETITOR_AND_LICENSE_ANALYSIS.md)
- [Test Matrix](docs/TEST_MATRIX.md)

---

## Known Limitations

- **No `/data/data` backup:** Non-root ADB cannot reliably back up internal application data on modern Android.
- **Vector-only / adaptive APK icons:** APKs that ship only XML vector drawables without raster `.png`/`.webp` assets display AppDock's instant category squircle or monogram until an optional on-device DEX agent is introduced in `v1.1+`.
- **APK signing pre-check:** Host-side validation checks ZIP header consistency, Zip-Slip, ZIP-bomb ratios, duplicate splits, and `AndroidManifest.xml`; full APK Signature Scheme v2/v3 verification is performed by Android's `PackageManager` on commit.
- **Upstream UAD-NG signatures:** Upstream `uad_lists.json` does not publish detached Ed25519 signatures; AppDock validates downloads over HTTPS TLS with an 8 MiB size cap and strict schema checks, using local SHA-256 strictly as a cache integrity guard rather than upstream source authentication.
- **Unsigned Windows binaries:** Local release builds are not yet Authenticode-signed.

---

## Contributing, Security & License

- **Contributing:** See [CONTRIBUTING.md](CONTRIBUTING.md) and our [Code of Conduct](CODE_OF_CONDUCT.md). All contributions must respect our clean-room policy (no GPL/LGPL source or dataset copying) and pass `cargo deny check`.
- **Security:** Please report vulnerabilities privately via GitHub Security Advisories — see [SECURITY.md](SECURITY.md).
- **Licensing:**
  - **AppDock Source Code:** Dual-licensed under **`MIT OR Apache-2.0`** ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
  - **Clean-Room Catalog (`catalog/`):** **`Apache-2.0`** ([catalog/LICENSE](catalog/LICENSE)).
  - **Optional External Catalog (Not Bundled):** Runtime opt-in import/download of `uad_lists.json` from [Universal-Debloater-Alliance/universal-android-debloater-next-generation](https://github.com/Universal-Debloater-Alliance/universal-android-debloater-next-generation) (**`GPL-3.0`**), stored in isolated user cache with full upstream attribution.
  - **Third-Party Attributions:** See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) (including selective MIT/Apache-2.0 adaptations from iDock and Lucide Icons `ISC`/`MIT`).
