<div align="center">

<img src="docs/assets/logo.png" alt="AppDock Logo" width="104" height="104" />

# AppDock

**Local-first, safety-enforced Android app manager & debloater for desktop and CLI.**

Clean preinstalled bloatware, catch pop-up ad culprits, monitor RAM hogs, and install or export APKs on non-rooted Android devices over USB & Wi-Fi ADB — powered by pure Rust with zero telemetry.

[![CI](https://github.com/phohoccode/AppDock/actions/workflows/ci.yml/badge.svg)](https://github.com/phohoccode/AppDock/actions/workflows/ci.yml)
[![Version](https://img.shields.io/badge/Version-v2.1.0-0071e3.svg)](CHANGELOG.md)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)
[![Rust 1.89+](https://img.shields.io/badge/Rust-1.89%2B-orange.svg)](rust-toolchain.toml)
[![Stack: Tauri v2 + React 19](https://img.shields.io/badge/Desktop-Tauri%20v2%20%2B%20React%2019-24c8db.svg)](ui/package.json)

**English** · [Tiếng Việt](README.vi.md)

[Screenshots](#screenshots) · [Features](#key-features) · [Quick Start](#quick-start) · [Safety Architecture](#safety--architecture) · [CLI](docs/CLI_REFERENCE.md) · [Security](SECURITY.md)

</div>

---

## Screenshots

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/screenshot-apps-dark.png" />
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/screenshot-apps-light.png" />
    <img src="docs/assets/screenshot-apps-light.png" alt="AppDock Apps Workspace — Apple HIG Flat UI" width="100%" />
  </picture>
</p>

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-apps-dark.png" alt="AppDock Dark Mode & Safe Batch Selection" width="100%" /><br />
      <sub><strong>Dark Mode & Safe Batch Selection</strong> — Filter <em>Safe to Clean</em> apps, restrict background execution, or disable in batch with locked core protection.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-system.png" alt="AppDock System Health, Popup Ad Finder & RAM Monitor" width="100%" /><br />
      <sub><strong>System Tools</strong> — Real-time Battery/RAM/Storage health, Popup Ad Culprit Finder, live RAM monitor, Private DNS ad blocking, and animation speed.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-apps-light.png" alt="AppDock Light Mode & 2-Tab App Inspector" width="100%" /><br />
      <sub><strong>Light Mode & App Inspector</strong> — Crisp 4-column virtualized table paired with plain-language safety notes, install source, storage, and runtime permissions.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/assets/screenshot-settings.png" alt="AppDock Settings, Wireless Debugging & App Knowledge Database" width="100%" /><br />
      <sub><strong>Settings & App Knowledge Database</strong> — System/Light/Dark themes, bilingual EN/VI, mDNS Wi-Fi discovery, Android 11+ pairing, and opt-in UAD-NG dictionary.</sub>
    </td>
  </tr>
</table>

---

## Why AppDock?

- **Safety enforced in Rust, not just UI warnings:** Every package mutation (`Disable`, `Enable`, `Uninstall`, `Restore`) and system tweak must pass through Rust's `SafetyEngine` to mint a sealed, single-use `ValidatedExecutionPlan`. Neither the UI nor CLI can bypass the immutable Hard Blocklist or live fail-closed Dynamic Protections (active Launcher, active/last IME keyboard, WebView provider, and Device/Profile Owner MDM).
- **Focused, clutter-free Apple HIG Flat UI:** Organized into **3 core spaces** (`Apps`, `System`, `Settings`) plus a contextual **Recovery & Undo** sheet (`Ctrl+H`). No nested cards, no confusing developer knobs, and zero visual bloat.
- **Zero-interference Pure-Rust ADB client:** Talks directly to the local ADB smart socket (`127.0.0.1:5037` or `ANDROID_ADB_SERVER_PORT`). Never runs `adb kill-server` or disrupts Android Studio, `scrcpy`, or active sessions.
- **Crash-safe journaling & 1-click recovery:** Logs mutation intent to SQLite WAL (`synchronous = FULL`) before sending ADB commands, never blindly retries uncertain outcomes after a disconnect, and supports restoring removed system apps or undoing recent batches.
- **Local-first privacy & clean-room defaults:** Zero telemetry, zero cloud accounts, clean-room `Apache-2.0` baseline dictionary (`412` rules), and an optional isolated user-consented **UAD-NG** (`GPL-3.0`) community dictionary.

---

## Key Features

### Apps Workspace
- **Virtualized 4-column package table** (`@tanstack/react-virtual`) with real `.png`/`.webp` APK icons served through a strict `appdock-icon://` protocol and cached in SQLite LRU (`50 MiB / 1,000 icons`).
- **Diacritics-aware search** (`Ctrl+K`), 3 primary views (`All`, `Home Screen`, `Safe to Clean`), and a 3-group Filter Popover (`Application Type`, `Status`, `Safety Classification`).
- **2-tab App Inspector (`Overview` & `Permissions & Data`):** plain-language safety explanations, install source, APK/storage size, **Clear Cache** (Android 13+ `--cache-only`), safety-gated **Clear Data**, **Restrict Background**, toggleable **Runtime Permissions**, **Open**, **Force Stop**, **Export APK**, and **App Info**.
- **Direct APK & Split APK Installation:** Supports `.apk`, multi-`.apk`, `.apks`, `.xapk`, and `.apkm` bundles with Zip-Slip, ZIP-bomb, header consistency, duplicate-split, and `AndroidManifest.xml` checks plus cooperative cancel.

### Recovery & Undo (`Ctrl+H`)
- **Removed System Apps:** Restore any system app uninstalled for the current user profile individually or all at once.
- **Recent Undo:** Review and undo recent batch operations backed by the crash-safe SQLite WAL journal.

### System Tools
- **Device Health:** Live Battery level/temperature/voltage, RAM usage, `/data` storage, CPU ABI, hardware, and display resolution.
- **Popup Ad Culprit Finder:** Detect the exact foreground activity and active `APPLICATION_OVERLAY` windows the moment a full-screen pop-up ad appears, then jump directly to its Inspector.
- **Running Processes & RAM Monitor:** Inspect top memory consumers from `dumpsys meminfo`, **Force Stop**, or **Restrict Background** safely.
- **Safety-Gated Quick Tweaks:** System-wide **Private DNS** ad blocking (`AdGuard DNS`, `Cloudflare`, `Quad9`, custom DoT), **UI Animation Speed** (`0.5× Snappy`, `1× Default`, `0× Off`), and **Safe Reboot**.

### Settings & Connectivity
- **Appearance & Safety:** `System` / `Light` / `Dark` themes, **English & Tiếng Việt**, and `Safe Mode` (prefers reversible `Disable` for system apps) vs. `Expert Mode` (never bypasses core locks).
- **USB & Wireless ADB:** Multi-device deduplication by `ro.serialno`, live `track-devices-l` hotplug, multi-user profile switching, passive mDNS LAN discovery, and Android 11+ Wireless Debugging pairing/TLS connect.
- **App Knowledge Database:** Transparent coverage indicator combining the built-in clean-room `Apache-2.0` dictionary (`412` reference entries) with optional opt-in **UAD-NG** (`GPL-3.0`, `5,400+` reference entries) — reference only, never disables apps automatically.
- **User-Initiated Update Checker:** Checks GitHub Releases only when clicked (never downloads or runs installers automatically).

> **Important Scope & Safety Boundaries**
> - **No root required:** Operates strictly over standard Android Debug Bridge (`adb`). Does not root devices, unlock bootloaders, or modify system partitions.
> - **Not a full app data backup:** Uninstalling a user app permanently deletes its private `/data/data` storage. APK Export saves installation binaries only.
> - **OEM variance:** AppDock enforces strict Hard Blocklist and live Dynamic Protection checks, but OEM ROM behavior varies across vendors. Always review the **Review Changes** preview before applying mutations.

---

## Quick Start

### Option 1 — Portable Windows Release
1. Download `AppDock-v2.1.0-windows-x86_64.zip` from [GitHub Releases](https://github.com/phohoccode/AppDock/releases) and verify `SHA256SUMS.txt`.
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

AppDock is an **8-crate Rust workspace** paired with a React 19 + TypeScript + Tailwind CSS v4 frontend (`ui/`). The frontend is strictly untrusted: sealed plans stay inside Rust, and `appdock-desktop` exposes only **32 typed IPC commands** with zero generic filesystem, shell, or HTTP permissions granted to JavaScript.

```mermaid
flowchart TB
    UI["ui/<br/>(React 19 + TS + Tailwind v4 + Zustand)"]
    DESK["appdock-desktop<br/>(Tauri v2 Host · 32 Typed IPC Cmds · appdock-icon://)"]
    CLI["appdock-cli<br/>(Standalone Companion CLI)"]
    CORE["appdock-core<br/>(DryRunPlanner, BatchExecutor, Recovery, APK Install/Export)"]
    SAFETY["appdock-safety<br/>(Hard Blocklist, Dynamic Probes, Sealed ValidatedExecutionPlan)"]
    CLASSIFY["appdock-classify<br/>(6-Tier Classifier, Clean-Room Catalog, Isolated UAD-NG)"]
    STORE["appdock-store<br/>(SQLite WAL synchronous=FULL, Journal, LRU Icon Cache)"]
    ANDROID["appdock-android<br/>(Fingerprinting, Multi-User, 5-State Scanner, Health & RAM)"]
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
├── catalog/              # Clean-room Apache-2.0 baseline dictionary (412 rules, zero GPL data)
├── ui/                   # Official React 19 + TypeScript + Tailwind CSS v4 frontend (Vitest)
├── crates/
│   ├── appdock-adb/      # Pure-Rust ADB smart-socket client, track-devices-l, shell_v2, sync, mDNS
│   ├── appdock-android/  # Device fingerprinting, multi-user scanner, health, overlays & RAM parser
│   ├── appdock-store/    # SQLite WAL store, migrations, journal, snapshots, LRU icon cache
│   ├── appdock-safety/   # Immutable Hard Blocklist, Dynamic Probes, ValidatedExecutionPlan
│   ├── appdock-classify/ # 6-tier offline classifier & isolated external UAD-NG adapter
│   ├── appdock-core/     # DryRunPlanner, BatchExecutor, Undo/Recovery, APK Install/Export
│   ├── appdock-desktop/  # Official Tauri v2 thin Rust host (32 IPC commands)
│   └── appdock-cli/      # Standalone CLI sharing 100% of appdock-core & SafetyEngine
├── docs/                 # Screenshots, User Guide, CLI Reference, Architecture & Safety specs
├── scripts/release/      # Portable Windows packaging & SHA-256 checksum scripts
└── deny.toml             # Automated cargo-deny license & RustSec advisory enforcement
```

---

## Platform Compatibility & Verification

| OS | Desktop (`appdock-desktop`) | CLI (`appdock-cli`) | Status |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11 (`x86_64`)** | Supported (Edge WebView2) | Supported | **Verified** — release build, portable ZIP, Rust + UI test suites, live OPPO Reno6 5G & OPPO A3x checks |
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
