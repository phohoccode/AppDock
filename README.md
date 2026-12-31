<div align="center">

<img src="docs/assets/logo.png" alt="AppDock Logo" width="104" height="104" />

# AppDock

**Local-first, safety-enforced Android app manager & performance cleaner for desktop and CLI.**

Diagnose what slows down your phone, safely disable preinstalled bloatware, catch pop-up ad culprits, monitor RAM hogs, and install or export APKs on non-rooted Android devices over USB & Wi-Fi ADB — powered by pure Rust with zero telemetry.

[![CI](https://github.com/phohoccode/AppDock/actions/workflows/ci.yml/badge.svg)](https://github.com/phohoccode/AppDock/actions/workflows/ci.yml)
[![Release](https://github.com/phohoccode/AppDock/actions/workflows/release.yml/badge.svg)](https://github.com/phohoccode/AppDock/releases)
[![Version](https://img.shields.io/badge/Release-v1.3.1-2563eb.svg)](https://github.com/phohoccode/AppDock/releases/tag/v1.3.1)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Rust 1.89+](https://img.shields.io/badge/Rust-1.89%2B-orange.svg)](rust-toolchain.toml)
[![Stack: Tauri v2 + React 19](https://img.shields.io/badge/Desktop-Tauri%20v2%20%2B%20React%2019-24c8db.svg)](ui/package.json)

**English** · [Tiếng Việt](README.vi.md)

[Screenshots](#screenshots) · [Features](#key-features) · [Quick Start](#quick-start) · [Safety & Architecture](#safety--architecture) · [CLI](docs/CLI_REFERENCE.md) · [Security](SECURITY.md)

</div>

---

## Screenshots

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/screenshot-apps-dark.png" />
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/screenshot-apps-light.png" />
    <img src="docs/assets/screenshot-apps-light.png" alt="AppDock v1.3.1 — Modern Native Desktop Workspace" width="100%" />
  </picture>
</p>

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-apps-light.png" alt="AppDock Light Mode — Facet Tree & Collapsible App Inspector" width="100%" /><br />
      <sub><strong>Apps Workspace (Light) & Inspector</strong> — 52px Icon Rail, Facet Tree sidebar, unified <code>Ctrl+K</code> Omni-Command bar, virtualized table, and plain-language App Inspector (<code>Ctrl+I</code>).</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-apps-dark.png" alt="AppDock Dark Mode — Tri-State Select All & Safe Batch Bar" width="100%" /><br />
      <sub><strong>Dark Mode & Safe Batch Selection</strong> — Tri-state Select All automatically skips Protected & Unsafe apps, paired with a floating batch action bar and locked core guards.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-review-modal.png" alt="AppDock Review Changes — Mandatory Rust Safety Gate" width="100%" /><br />
      <sub><strong>Mandatory Dry-Run Safety Gate</strong> — Every mutation previews reversibility, skips Hard Blocklist / Dynamic Protection items, and exposes the exact ADB commands before execution.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-system-doctor.png" alt="AppDock System Tools — Smart Lag Doctor & Before/After Impact" width="100%" /><br />
      <sub><strong>Phone Speed & Cleanup Check</strong> — Detects preinstalled RAM hogs, hidden adware suspects, and heavy background drainers with real measured Before → After RAM & task deltas.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-system-tweaks.png" alt="AppDock System Tweaks — Private DNS Ad Blocking & Animation Speed" width="100%" /><br />
      <sub><strong>Private DNS & Animation Speed (Dark)</strong> — Configure system-wide DNS ad blocking (AdGuard DNS, Cloudflare, Quad9, custom DoT) and snappy <code>0.5×</code> UI animations with plain-language guides.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-settings.png" alt="AppDock Settings — Wireless ADB & QR Code Pairing" width="100%" /><br />
      <sub><strong>Wireless ADB & QR Code Pairing</strong> — Connect over Wi-Fi via passive mDNS discovery, Android 11+ 6-digit pairing code, or instant QR Code scan with step-by-step guidance.</sub>
    </td>
  </tr>
</table>

---

## Why AppDock?

- **Safety enforced in Rust, not just UI warnings:** Every package mutation (`Disable`, `Enable`, `Uninstall`, `Restore`) and system tweak must pass through Rust's `SafetyEngine` to mint a sealed, single-use `ValidatedExecutionPlan`. Neither the UI nor CLI can bypass the immutable Hard Blocklist or live fail-closed Dynamic Protections (active Launcher, active/last IME keyboard, WebView provider, and Device/Profile Owner MDM).
- **Modern Native Desktop Workspace:** Built with an Icon Rail, contextual Facet Tree / Diagnostics / Settings sidebar, unified `Ctrl+K` Omni-Command search & quick-action bar, collapsible right-side Inspector (`Ctrl+I`), Material 3 pill controls, Light/Dark/System themes, and full **English & Tiếng Việt** support.
- **Zero-interference Pure-Rust ADB client:** Talks directly to the local ADB smart socket (`127.0.0.1:5037` or `ANDROID_ADB_SERVER_PORT`). Never runs `adb kill-server` or disrupts Android Studio, `scrcpy`, or active sessions.
- **Crash-safe journaling & 1-click recovery:** Logs mutation intent to SQLite WAL (`synchronous = FULL`) before sending ADB commands, never blindly retries uncertain outcomes after a disconnect, and supports restoring removed system apps or undoing recent batches (`Ctrl+H`).
- **Local-first privacy & clean-room defaults:** Zero telemetry, zero cloud accounts, clean-room `Apache-2.0` baseline dictionary (`412` rules), and an optional isolated user-consented **UAD-NG** (`GPL-3.0`) community dictionary.

---

## Key Features

### Apps Workspace
- **Virtualized package table & Partial APK Extractor** (`@tanstack/react-virtual`) with real Android display labels and `.png`/`.webp` icons — even for large `100–300+ MiB` APKs via bounded on-device `unzip -p` streaming without downloading full APKs — served through a strict `appdock-icon://` protocol and cached in SQLite LRU (`50 MiB / 1,000 icons`).
- **Unified `Ctrl+K` Omni-Command bar & Facet Tree:** Instant diacritics-aware search, Vietnamese-layout-safe global shortcuts (`Ctrl+1/2/3`, `Ctrl+I`, `Ctrl+H`, `Ctrl+\`, `Ctrl+R`), Quick Views (`All`, `Home Screen`, `Safe to Clean`), Application Type, Status, and Safety Classification facets with inline **Reset**, plus an automatic **Filters** popover when the sidebar is collapsed or narrow (`< 900px`).
- **Safe Tri-State Select All & Floating Batch Bar:** One-click Select All across visible filtered apps automatically skips Protected and Unsafe packages; clear all with a single click from mixed or full states.
- **2-Tab App Inspector (`Overview` & `Permissions & Data`):** Plain-language safety notes, install source, APK/storage breakdown, **Samsung Deep Sleep (`enabled=4`) advisory** with 1-click **Open App Settings**, **Dependency & Coupling Analyzer** (`ConfirmedDependency` / `PotentialDependency` / `Unknown` — treating `sharedUserId` strictly as potential coupling), **Activity Limits** (`Gentle` / `Balanced` / `Aggressive` with exact pre-tame baseline preservation & drift-aware restore), **Clear Cache** (Android 13+ `--cache-only`, 120s timeout), safety-gated **Clear Data** (120s timeout), standalone **Allow Restricted Settings** (Android 13+ opt-in with security warning), **Restrict Background**, toggleable **Runtime Permissions**, plus standalone **Open**, **Force Stop**, **Export APK**, and **App Info** actions.
- **Pre-Install Checked Direct & Drag-and-Drop APK Installation:** Drop or pick `.apk`, multi-`.apk`, `.apks`, `.xapk`, or `.apkm` bundles with Zip-Slip, ZIP-bomb, header consistency, duplicate-split, and local `AndroidManifest.xml` / `.xapk` version inspection before transferring bytes over ADB — installs new apps immediately and opens a version-comparison confirmation dialog (`Update` / `Reinstall` / `Downgrade` warning) when the app is already installed.
- **OTA Re-enable Guard & Pre/Post-OTA Lifecycle:** Detects when a system update silently re-enables previously disabled bloatware, supports capturing a **Pre-OTA Checkpoint** to temporarily restore critical/all system packages, and re-validates **Post-OTA Re-apply** through a brand-new sealed `SafetyEngine` plan.

### Recovery & Undo (`Ctrl+H`)
- **Removed System Apps:** Restore any system app uninstalled for the current user profile individually or in batch.
- **Smart Rollback & Culprit Finder (Binary Search):** Isolate broken changes in multi-app batches via SQLite-backed bisect sessions supporting multiple culprits, flaky/intermittent results (`Inconclusive`), pause/cancel/resume, and explicit user review before re-disabling innocent apps.
- **Recent Undo & Clear OEM-Blocked Feedback:** Review and reverse recent batch operations backed by the crash-safe SQLite WAL journal, with plain-language bilingual completion notices (`Blocked by phone` / `Changed` / `Unverified`) and optional collapsed technical ADB details.

### System Tools
- **Phone Speed & Cleanup Check (Smart Lag Doctor) & OEM Smart Assistant:** Scans live device memory and background services to highlight preinstalled RAM hogs (with tri-state Select All), hidden adware suspects, and heavy background drainers — reporting measured **Before → After** free RAM and active background task changes — paired with ROM-aware **OEM Smart Assistant** advisories and **Multi-Profile Audit** (owner/work/guest/dual-app scope isolation).
- **Post-Debloat Health Check:** Separates package enabled/disabled state from verified runtime capability across Launcher, IME, WebView, Installer, DownloadManager, Telephony roles, Browser, and TV core services, explicitly marking unverified runtime areas (such as live FCM push delivery) as `Unknown` or `Unsupported`.
- **Android TV Launcher Wizard:** Guided 4-step safety workflow for TV devices that verifies an enabled alternative launcher is already set as `Active Home` and all TV protections are verified before permitting a reversible `Disable` plan for the stock launcher.
- **Live Pop-up Ad Watcher & Culprit Finder:** Watch foreground activities in real time or snap the active `APPLICATION_OVERLAY` culprit the moment a full-screen pop-up ad appears, then jump directly to its Inspector.
- **Device Health & Top RAM Apps:** Live Battery level/temperature/voltage, RAM usage, `/data` storage, CPU ABI, display resolution, and live `dumpsys meminfo` process list with safe **Force Stop** and **Restrict Background**.
- **Safety-Gated Quick Tweaks:** System-wide **Private DNS** ad blocking (`AdGuard DNS`, `Cloudflare`, `Quad9`, custom DoT), **Screen Animation Speed** (`0.5× Faster`, `1× Default`, `0× Off`), and **Safe Reboot**.

### Settings & Connectivity
- **Supported Android Form Factors:** Automatically detects **Android Phone**, **Tablet**, **Android TV**, **Google TV**, and **Android TV Box** from system properties, hardware features, and launcher capabilities (falling back to `Unknown` when evidence is insufficient), with dual-category `LAUNCHER` + `LEANBACK_LAUNCHER` app scanning & launching, a dedicated TV Safety Engine (protecting TV Settings, Bluetooth remotes, TV Input Framework / HDMI, Setup Wizard, and Google Play Services), an `Apache-2.0` TV catalog (Sony, TCL, Xiaomi TV / Mi Box, Chromecast with Google TV, Nvidia Shield, Philips Android TV, and common TV Boxes), and capability-aware UI (AC Power vs. Battery, Private DNS checks).
- **Appearance, Text Size & Safety Mode:** `System` / `Light` / `Dark` themes, self-hosted offline **IBM Plex** typography with 3-level **Text Size** (`Standard` / `Medium` / `Large`), **English & Tiếng Việt**, and `Safe Mode` (prefers reversible `Disable` for system apps) vs. `Expert Mode` (never bypasses core locks).
- **USB, Wi-Fi & QR Code Pairing:** Multi-device deduplication by `ro.serialno`, live `track-devices-l` hotplug, multi-user profile switching, TCP/IP ADB over `5555` or any custom port, passive mDNS LAN discovery, Android 11+ 6-digit Wireless Debugging pairing, and **QR Code Pairing** (for camera-equipped devices).
- **App Descriptions Database:** Built-in clean-room `Apache-2.0` dictionary (`412` baseline + `43` dedicated Android TV / Google TV reference entries) with optional opt-in **UAD-NG** (`GPL-3.0`, `5,400+` reference entries) — reference only, never disables apps automatically.
- **User-Initiated Update Checker:** Checks GitHub Releases only when clicked (never downloads or runs installers automatically).

> **Important Scope & Safety Boundaries**
> - **No root required:** Operates strictly over standard Android Debug Bridge (`adb`). Does not root devices, unlock bootloaders, or modify system partitions.
> - **Not a full app data backup:** Uninstalling a user app permanently deletes its private `/data/data` storage. APK Export saves installation binaries only.
> - **Hardware verification status:** Core Android Phone scan/debloat flows up to `v1.2.0` were verified on physical OPPO hardware, while **Android TV, Google TV, Android TV Box, Tablet**, and the **Intelligent Android Management** suite (`Tamed Mode` / `Untame`, standalone `Restricted Settings`, `Dependency Analyzer`, `OEM Smart Assistant`, `Post-Debloat Health Check`, `Smart Rollback / Culprit Bisect`, `Pre-OTA / Post-OTA Re-apply`, `Multi-Profile Audit`, and `Android TV Launcher Wizard`) have passed automated Rust, Mock ADB, and React/Vitest test suites **and have not yet been verified on physical device hardware** (the connected OPPO device was strictly kept unmutated).
> - **OEM variance:** AppDock enforces strict Hard Blocklist and live Dynamic Protection checks, but OEM ROM behavior varies across vendors. Always review the **Review Changes** preview before applying mutations.

---

## Quick Start

### Option 1 — Portable Windows Release (`v1.3.1`)
1. Download `AppDock-v1.3.1-windows-x86_64.zip` from [GitHub Releases](https://github.com/phohoccode/AppDock/releases/tag/v1.3.1) and verify `SHA256SUMS.txt`.
2. Ensure [Android SDK Platform Tools (`adb`)](https://developer.android.com/tools/releases/platform-tools) are installed (`PATH` or Android Studio default SDK path).
3. Extract and launch `appdock-desktop.exe` (requires Microsoft Edge WebView2 Runtime, preinstalled on Windows 11 and modern Windows 10).

### Option 2 — Build from Source

**Prerequisites:** Rust `1.89+` (Edition 2024) and Node.js `20+`.

```bash
git clone https://github.com/phohoccode/AppDock.git
cd AppDock
npm --prefix ui ci
npm --prefix ui run build
cargo build --release --locked -p appdock-desktop -p appdock-cli
```

Launch the desktop app or run fast Vite HMR development:

```bash
# Release binary (Windows)
.\target\release\appdock-desktop.exe

# Fast dev iteration (HMR)
npm --prefix ui run dev
cargo dev-desktop-hmr
```

### Option 3 — Companion CLI (`appdock-cli`)

`appdock-cli` shares 100% of `appdock-core` and `appdock-safety`:

```bash
# List connected USB & Wi-Fi devices (deduplicated by hardware serial)
appdock-cli devices

# Read-only package scan & 6-tier safety summary
appdock-cli scan --user 0
appdock-cli classify --user 0

# Zero-mutation Dry Run preview (always validated by Safety Engine)
appdock-cli plan --user 0 --action disable com.facebook.system

# Apply a safety-validated action (requires explicit --confirm)
appdock-cli apply --user 0 --action disable --confirm com.facebook.system

# Export an installed app's APK / Split .apks
appdock-cli export --user 0 --out ./exports --format auto com.example.app
```

See [docs/CLI_REFERENCE.md](docs/CLI_REFERENCE.md) and [docs/USER_GUIDE.md](docs/USER_GUIDE.md) for complete usage guides.

---

## Safety & Architecture

AppDock is an **8-crate Rust workspace** paired with a React 19 + TypeScript + Tailwind CSS v4 frontend (`ui/`). The frontend is strictly untrusted: sealed plans stay inside Rust, and `appdock-desktop` exposes only **54 typed IPC commands** with zero generic filesystem, shell, or HTTP permissions granted to JavaScript.

```mermaid
flowchart TB
    UI["ui/<br/>(React 19 + TS + Tailwind v4 + Zustand)"]
    DESK["appdock-desktop<br/>(Tauri v2 Host · 54 Typed IPC Cmds · appdock-icon://)"]
    CLI["appdock-cli<br/>(Standalone Companion CLI)"]
    CORE["appdock-core<br/>(DryRunPlanner, BatchExecutor, Recovery, Diagnostics, APK Install/Export)"]
    SAFETY["appdock-safety<br/>(Hard Blocklist, Dynamic Probes, Sealed ValidatedExecutionPlan)"]
    CLASSIFY["appdock-classify<br/>(6-Tier Classifier, Clean-Room Catalog, Isolated UAD-NG)"]
    STORE["appdock-store<br/>(SQLite WAL synchronous=FULL, Journal, LRU Icon Cache)"]
    ANDROID["appdock-android<br/>(Fingerprinting, Multi-User, 5-State Scanner, Health, Overlays & RAM)"]
    ADB["appdock-adb<br/>(Pure-Rust Smart Socket Client, track-devices-l, shell_v2, sync, mDNS)"]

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
├── .github/workflows/    # CI (fmt, cargo-deny, UI & Rust tests) + Windows Release workflow
├── catalog/              # Clean-room Apache-2.0 baseline dictionary (412 rules, zero GPL data)
├── ui/                   # Official React 19 + TypeScript + Tailwind CSS v4 frontend (Vitest)
├── crates/
│   ├── appdock-adb/      # Pure-Rust ADB smart-socket client, track-devices-l, shell_v2, sync, mDNS
│   ├── appdock-android/  # Device fingerprinting, multi-user scanner, health, overlays & RAM parser
│   ├── appdock-store/    # SQLite WAL store, migrations, journal, snapshots, LRU icon cache
│   ├── appdock-safety/   # Immutable Hard Blocklist, Dynamic Probes, ValidatedExecutionPlan
│   ├── appdock-classify/ # 6-tier offline classifier & isolated external UAD-NG adapter
│   ├── appdock-core/     # DryRunPlanner, BatchExecutor, Audit, Ad Trap, QR Pairing, APK Install/Export
│   ├── appdock-desktop/  # Official Tauri v2 thin Rust host (54 IPC commands)
│   └── appdock-cli/      # Standalone CLI sharing 100% of appdock-core & SafetyEngine
├── docs/                 # Screenshots, User Guide, CLI Reference, Architecture & Safety specs
├── scripts/release/      # Portable Windows packaging & SHA-256 checksum scripts
└── deny.toml             # Automated cargo-deny license & RustSec advisory enforcement
```

---

## Platform Compatibility & Verification

| OS | Desktop (`appdock-desktop`) | CLI (`appdock-cli`) | Status |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11 (`x86_64`)** | Supported (Edge WebView2) | Supported | **Verified** — GitHub Actions portable ZIP release, Rust + UI test suites, live OPPO Reno6 5G & OPPO A3x checks |
| **Linux (`x86_64`)** | Source target (WebKitGTK) | Build from source | **CI build & tests** on `ubuntu-latest` (manual native desktop QA pending) |
| **macOS (`aarch64` / `x86_64`)** | Source target (WKWebView) | Build from source | **CI build & tests** on `macos-latest` (manual native desktop QA pending) |

### Run Full Verification Locally

```bash
cargo fmt --all -- --check
cargo verify-lint
cargo verify-test
cargo deny check
npm --prefix ui run typecheck && npm --prefix ui run test && npm --prefix ui run build
```

---

## Documentation

- [User Guide](docs/USER_GUIDE.md) · [CLI Reference](docs/CLI_REFERENCE.md) · [Changelog](CHANGELOG.md) · [Support](SUPPORT.md)
- [Architecture](docs/TECH_STACK_AND_ARCHITECTURE.md) · [Safety & Recovery](docs/SAFETY_AND_RECOVERY.md) · [Classification Engine](docs/DEBLOAT_CLASSIFICATION_ENGINE.md) · [Test Matrix](docs/TEST_MATRIX.md)

---

## Contributing, Security & License

- **Contributing:** See [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md). All contributions must respect our clean-room policy (no GPL/LGPL source or dataset copying) and pass `cargo deny check`.
- **Security:** Report vulnerabilities privately — see [SECURITY.md](SECURITY.md).
- **Licensing:**
  - **AppDock Source Code:** Dual-licensed under **`MIT OR Apache-2.0`** ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
  - **Clean-Room Catalog (`catalog/`):** **`Apache-2.0`** ([catalog/LICENSE](catalog/LICENSE)).
  - **Optional External Dictionary (Not Bundled):** Runtime opt-in download of `uad_lists.json` from [Universal-Debloater-Alliance/universal-android-debloater-next-generation](https://github.com/Universal-Debloater-Alliance/universal-android-debloater-next-generation) (**`GPL-3.0`**), stored in an isolated local cache.
  - **Third-Party Notices:** See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
