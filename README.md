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

**AppDock** is an open-source, local-first desktop application (`appdock-desktop`, built with Rust + Tauri v2 + React + TypeScript + Tailwind CSS) and companion CLI (`appdock-cli`) for inspecting, installing, exporting, disabling, removing, and restoring Android applications without root access.

AppDock speaks directly to the local ADB smart socket in pure Rust, never kills or restarts an ADB server owned by another tool, and enforces a mandatory **Safety Engine** in Rust before any package state mutation can run. The frontend is treated strictly as untrusted presentation UI; sealed execution plans (`ValidatedExecutionPlan`) never leave the Rust backend.

> **Important Scope & Safety Boundaries**
> - **No root required:** Operates strictly over standard Android Debug Bridge (`adb`). Does not root devices, unlock bootloaders, or modify system partitions.
> - **Snapshots and APK exports are not full app data backups:** Package State Snapshots record enabled/disabled/removed states only. APK Export extracts installation `.apk`/`.apks` binaries only. Neither backs up private `/data/data` user databases.
> - **Safety disclaimers:** AppDock enforces strict Hard Blocklist and live Dynamic Protection checks, but OEM ROM behavior varies across vendors and Android versions. Always review Dry Run previews carefully; no tool can guarantee risk-free mutations on untested OEM ROMs.
> - **Pre-release status:** Workspace crates are versioned `1.0.0` in `Cargo.toml`, with no published GitHub Release tag yet. A legacy `appdock-gui` (`eframe`/`egui`) crate remains in the workspace temporarily pending formal retirement sign-off. See [Platform & Device Compatibility](#platform--device-compatibility) and [Known Limitations](#known-limitations) for verified coverage.

---

## Why AppDock?

- **Safety enforced in Rust code, not just UI warnings:** Every mutation (`Disable`, `Enable`, `UninstallForUser`, `RestoreExisting`, `UninstallSystemUpdate`) must produce a sealed, single-use `ValidatedExecutionPlan` via `SafetyEngine`. Neither the GUI nor CLI can bypass the immutable Hard Blocklist or live fail-closed Dynamic Protections (active Launcher, active/last IME keyboard, WebView provider, and Device/Profile Owner MDM).
- **Zero-interference ADB client:** Connects directly to `127.0.0.1:5037` (or `ANDROID_ADB_SERVER_PORT`). Never runs `adb kill-server` or disrupts Android Studio, `scrcpy`, or existing sessions.
- **Crash-consistent recovery:** Records intent to an on-disk SQLite WAL (`synchronous = FULL`) journal before sending ADB commands, never blindly retries uncertain outcomes after a cable disconnect, and reconciles against live device state.
- **Offline-first privacy & clean-room defaults:** Zero telemetry, zero cloud/AI dependencies, clean-room `Apache-2.0` baseline rules (`catalog/rules/baseline_v1.json`), and isolated opt-in external community lists (UAD-NG `GPL-3.0`).

---

## Key Features

| Capability | Status | Details |
| :--- | :---: | :--- |
| **Pure-Rust ADB Client (`USB` & `Wi-Fi`)** | **Available** | `host:devices-l`, live `host:track-devices-l` hotplug, `shell,v2` + legacy fallback, streaming `sync:SEND`/`RECV`/`STA2`, passive mDNS LAN discovery, explicit user-initiated Android 11+ Wireless Debugging pairing/TLS connect, and confirmation-gated USB TCP/IP mode. |
| **Multi-Device & Multi-User Scanner** | **Available** | Deduplicates USB + Wi-Fi transports by hardware `ro.serialno`; discovers accessible Android profiles (`User 0`, Work Profile, Clone/Dual App users) and classifies `User`, `System`, `UpdatedSystem`, `Disabled`, and `UninstalledForUser`. |
| **Mandatory Safety Engine & Review Sheet** | **Available** | Immutable Hard Blocklist + fail-closed Dynamic Protection probes; zero-mutation Dry Run preview; TOCTOU pre-flight revalidation; Safe Mode (prefers `Disable` over system uninstall), Expert Mode (never bypasses core protections), explicit opt-in `keep_data` (`-k`) and `Reset Updates` (`UninstallSystemUpdate`). |
| **Desktop v2 UI (Tauri v2 + React)** | **Available** | System/Light/Dark themes, English & Tiếng Việt, virtualized package table (`@tanstack/react-virtual`), right-click context menu, keyboard shortcuts (`Ctrl+1..4`, `Ctrl+K`, `Ctrl+I`, `Ctrl+R`), modal focus traps, and Hybrid `.png`/`.webp` APK icons served via strict `appdock-icon://` protocol cached in SQLite LRU (`50 MiB / 1,000 icons`). |
| **APK & Split APK Install / Export** | **Available** | Installs single `.apk`, multi-split `.apk`, and `.apks`/`.xapk`/`.apkm` bundles with Zip-Slip, ZIP-bomb, header consistency, duplicate-split, and `AndroidManifest.xml` checks; explicit opt-in `-d`/`-g` flags and cooperative cancel. Exports `.apk`, `.apks`, or split folders with SHA-256 manifests. |
| **Recovery Center & Debloat Profiles** | **Available** | Package State Snapshots + diff/selective restore, 1-click Undo proposals, Uninstalled System Apps browser, hardened `.bat`/`.sh` emergency scripts (verifies `ro.serialno`, target user & standard SDK `adb` paths), and portable `.appdock-profile.json` with cross-device warnings. |
| **6-Tier Offline Classification & External Feed** | **Available** | Bundled clean-room `Apache-2.0` rules (**412** rules across Google/AOSP, ColorOS, One UI, MIUI/HyperOS, Vivo, Carrier & Partner Preloads) + 9 built-in curated cleanup profiles + optional isolated user-consented **UAD-NG** (`GPL-3.0`). `Unknown` is never assumed safe. |
| **Privacy Inspector & Risk Analyzer** | **Available** | Groups 13 permission categories (Declared / Granted / Denied), highlights sensitive combinations & pop-up ad patterns locally (NOT antivirus, zero auto-mutation), and maps 65+ Android permissions into plain EN/VI labels. |
| **Runtime Permissions, AppOps & Storage** | **Available** | Safety-gated `pm grant`/`revoke` (blocks fixed/install-time perms), allowlisted AppOps (`Allow`/`Ignore`/`Deny`/`Default`/`Foreground`), Standby Buckets, `dumpsys diskstats` storage breakdown, **Clear Cache** (SDK 33+ `--cache-only`, never falls back to `pm clear`), and **Clear Data** (mandatory permanent data-loss ack). |
| **Software Update Checker** | **Available** | User-initiated GitHub Releases semver check (zero telemetry, no auto-download or binary execution). |
| **On-Device Read-Only DEX Helper** | **Source + Protocol Ready (`Pending JDK build`)** | Clean-room `dex-helper/` (`protocol_version = 1`, SHA-256 verified) with transparent fallback to the built-in Pure-Rust AXML/ARSC + `.png`/`.webp` extractor. |

---

## Platform & Device Compatibility

### Host Operating Systems

| OS | Desktop v2 (`appdock-desktop`) | CLI (`appdock-cli`) | Verification Status |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11 (`x86_64`)** | Supported (Microsoft Edge WebView2) | Supported | **Verified** — local release build, 85 Rust tests + 18 UI Vitest tests, portable ZIP launch & live read-only OPPO Reno6 5G checks |
| **Linux (`x86_64`)** | Source target (WebKitGTK required) | Supported (build from source) | **Partial CI only** — Rust workspace `clippy` & `test` run on `ubuntu-latest`; native Tauri v2 desktop QA on Linux has NOT been performed yet |
| **macOS (`aarch64` / `x86_64`)** | Source target (WKWebView) | Supported (build from source) | **Partial CI only** — Rust workspace `clippy` & `test` run on `macos-latest`; native Tauri v2 desktop QA on macOS has NOT been performed yet |

### Android & OEM Coverage (Transparent Disclosure)

- **Real-Device Verified:** OPPO Reno6 5G (`CPH2251`, ColorOS, Android 13 / SDK 33) over USB and Wireless ADB — read-only multi-user/package scan (`373` packages in `178 ms / 1 RT` over Wi-Fi), live Dynamic Protections (`20 HardBlock + 3 Dynamic`), Dry-Run `disable` & `reset-updates`, and prior controlled export/icon/removal checks.
- **Mock ADB Integration Verified:** Full mutation lifecycle (`Disable`, `Enable`, `UninstallForUser` with/without `-k`, `RestoreExisting`, `UninstallSystemUpdate`), authoritative post-batch state sync across all consumers, hotplug disconnect/reconnect (`track-devices-l`), USB TCP/IP confirmation gate, Split APK install/export, disconnect/timeout recovery, TOCTOU, device-swap abort, and MIUI/One UI/ColorOS blocklist rules.
- **Pending Multi-OEM Lab QA:** Physical mutation verification on Google Pixel (AOSP), Samsung One UI, Xiaomi MIUI/HyperOS, and managed Work Profile (MDM) devices is tracked in [docs/REAL_DEVICE_MUTATION_TEST_PLAN.md](docs/REAL_DEVICE_MUTATION_TEST_PLAN.md). AppDock does **not** claim universal compatibility across untested OEM ROMs.

---

## System Requirements

- **Runtime:** [Android SDK Platform Tools (`adb`)](https://developer.android.com/tools/releases/platform-tools) on `PATH`, installed via Android Studio (`%LOCALAPPDATA%\Android\Sdk\platform-tools\`), or placed in `<app_data>/tools/platform-tools/`.
- **Desktop Runtime (Windows):** Microsoft Edge WebView2 Runtime (preinstalled on Windows 11 and modern Windows 10).
- **Android Device:** Android 7.0+ (SDK 24+) recommended with **USB Debugging** (or Android 11+ **Wireless Debugging**) enabled. No root required.
- **Build from Source:** Rust `1.89+` (Edition 2024) and Node.js `20+` (`npm`) for `ui/`.

---

## Quick Start

### 1. Build from Source

```bash
git clone https://github.com/phohoccode/AppDock.git
cd AppDock
npm --prefix ui ci
npm --prefix ui run build
cargo build --release --locked -p appdock-desktop -p appdock-cli
```

### 2. Launch the Desktop App

```bash
# Windows (WebView2Loader.dll is copied beside the binary automatically by build.rs)
.\target\release\appdock-desktop.exe

# Fast local development (Vite HMR + Tauri dev host)
npm --prefix ui run dev
cargo dev-desktop-hmr
```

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

AppDock is organized as a 9-crate Rust workspace paired with a React/TypeScript frontend (`ui/`), enforcing strict separation between untrusted UI, read-only discovery, safety validation, and persistence (`appdock-gui` is retained temporarily as a legacy crate pending retirement approval):

```mermaid
flowchart TB
    UI["ui/<br/>(React 19 + TS + Tailwind v4 + Zustand)"]
    DESK["appdock-desktop<br/>(Tauri v2 Host · 31 IPC Cmds · 19 Events · appdock-icon://)"]
    CLI["appdock-cli<br/>(Standalone CLI)"]
    CORE["appdock-core<br/>(DryRunPlanner, BatchExecutor, Snapshot,<br/>Recovery, APK Install/Export, Profiles)"]
    SAFETY["appdock-safety<br/>(Hard Blocklist, Dynamic Probes,<br/>Sealed ValidatedExecutionPlan)"]
    CLASSIFY["appdock-classify<br/>(6-Tier Engine, Clean-Room Catalog,<br/>Isolated UAD-NG Updater)"]
    STORE["appdock-store<br/>(SQLite WAL synchronous=FULL,<br/>Journal, Snapshots, LRU Icon Cache)"]
    ANDROID["appdock-android<br/>(Device Fingerprint, Multi-User,<br/>Package Scanner, dumpsys Parser)"]
    ADB["appdock-adb<br/>(Pure-Rust Smart Socket Client,<br/>track-devices-l, shell_v2, sync, mDNS)"]

    UI <--> DESK
    DESK --> CORE
    DESK --> CLASSIFY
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
├── catalog/              # Clean-room Apache-2.0 baseline catalog (52 rules, zero GPL data)
├── ui/                   # Official React 19 + TypeScript + Tailwind CSS v4 frontend (Vitest)
├── crates/
│   ├── appdock-adb/      # Pure-Rust ADB smart-socket client, track-devices-l, shell_v2, sync, mDNS
│   ├── appdock-android/  # Device fingerprinting, multi-user discovery, 5-state scanner, dumpsys
│   ├── appdock-store/    # SQLite WAL store, migrations, journal, snapshots, LRU icon cache
│   ├── appdock-safety/   # Immutable Hard Blocklist, Dynamic Probes, ValidatedExecutionPlan
│   ├── appdock-classify/ # 6-tier offline classifier, isolated external UAD-NG adapter & updater
│   ├── appdock-core/     # DryRunPlanner, BatchExecutor, Recovery, APK Install/Export, Profiles
│   ├── appdock-desktop/  # Official Tauri v2 thin Rust host over shared Rust Core
│   ├── appdock-cli/      # Standalone CLI sharing 100% of appdock-core & SafetyEngine
│   └── appdock-gui/      # Legacy eframe/egui GUI (frozen, pending removal approval)
├── docs/                 # User Guide, CLI Reference, Architecture, Safety & Test Matrix docs
├── .github/              # CI workflow (Windows/Linux/macOS), Issue & PR templates
├── deny.toml             # Automated cargo-deny license & RustSec advisory enforcement
└── THIRD-PARTY-NOTICES.md
```

---

## Measured Performance

Measured on **Windows 11 `x86_64`** (12 logical cores, release `--locked` build) connected over Wi-Fi ADB to a real **OPPO Reno6 5G** (`373` packages):

| Metric | Desktop v2 (`appdock-desktop`) | Legacy `appdock-gui` (`eframe+glow`) | Methodology |
| :--- | :--- | :--- | :--- |
| **Executable Size** | `14.25 MB` (+ `0.15 MB` `WebView2Loader.dll`); CLI `7.66 MB` | `14.54 MB` (CLI `7.29 MB`) | Release build (`lto = "thin"`, `strip = "symbols"`) |
| **Portable ZIP Size** | `9.96 MB` (Desktop + DLL + CLI + Notices) | — | Standard ZIP archive tested from isolated temp folder |
| **Cold Launch to Window Ready** | `2,481 ms` | — | Stopwatch from portable folder to `MainWindowHandle != 0` |
| **Process Tree RAM (Idle Soak)** | `454.05 MB` WS / `249.16 MB` Private across 7 processes (`appdock-desktop.exe` host alone: `47.9 MB` WS / `13.0 MB` Private; `-18.33 MB` delta over 10s soak) | `115.9 MB` WS / `59.8 MB` Private (single process, `0.00 MB` 30s delta) | Full parent-child `Win32_Process` tree including all `msedgewebview2.exe` processes |
| **Idle CPU Usage** | `0.013%` (10s soak, 12 cores) | `~0.03%` (30s soak) | Total process-tree `TotalProcessorTime` delta |
| **Live Wi-Fi Package Scan** | `178 ms` (`373` packages, `1` ADB round-trip) | — | `appdock-cli scan --user 0` over Wi-Fi ADB |
| **Synthetic Scale Benchmark** | `~8 ms` parse (`10,000` rules), `~1 ms` classify (`2,000` pkgs); `839 ms` JSDOM 2,000-row filter/search test | `8.33 ms` parse, `1.15 ms` classify | `updater_and_scale_tests.rs` & Vitest (`app.test.tsx`) |

*Note: WebView2 GPU/renderer child processes use significantly more RAM than legacy single-process `egui`; interactive compositor frame-time (P95/P99 FPS) profiling in WebView2 has not been benchmarked yet. Results vary by hardware, WebView2 runtime version, and device package count.*

---

## Testing & Verification

Run the full verification suite locally:

```bash
cargo fmt --all -- --check
cargo verify-lint
cargo verify-test
cargo deny check
npm --prefix ui run typecheck && npm --prefix ui run test && npm --prefix ui run build
```

Automated coverage includes **85 Rust unit and Mock ADB TCP integration tests** across all 9 crates plus **18 React/TypeScript Vitest tests** covering ADB wire framing/`shell,v2`/`sync`/`track-devices-l`, multi-user scanning, Hard Blocklist & fail-closed Dynamic Protections, Expert Mode non-bypass, IPC anti-replay/injection/device-swap aborts, authoritative post-batch state sync across Snapshot Diff / Recovery Scripts / Profiles / Reclassification, crash-consistent WAL journal reconciliation, Zip-Slip/ZIP-bomb defenses, catalog rollback/conflict precedence, APK icon extraction, and UI accessibility/modals/shortcuts.

---

## Documentation

### User & Operator Guides
- [User Guide (Installation, Workflows & Troubleshooting)](docs/USER_GUIDE.md)
- [CLI Reference (`appdock-cli`)](docs/CLI_REFERENCE.md)
- [Real-Device Controlled Mutation Test Plan](docs/REAL_DEVICE_MUTATION_TEST_PLAN.md)
- [Support & Help](SUPPORT.md)

### Architecture & Engineering Design
- [DEX Helper & Metadata Architecture](docs/DEX_HELPER.md)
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
