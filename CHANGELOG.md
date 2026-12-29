# Changelog

All notable changes to **AppDock** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [1.0.0] - 2026-12-30

### Highlights
- **Official v1.0.0 Stable Release (Windows x86_64 Portable + GitHub Actions Release Pipeline):** Synchronized workspace, Tauri desktop host, and React UI to `v1.0.0` with automated Windows x86_64 portable ZIP packaging and `SHA256SUMS.txt` generation via `.github/workflows/release.yml`.
- **Modern Native Desktop Layout Redesign:** Rebuilt the desktop workspace around a compact 52px Icon Rail, 224px contextual Facet Tree / Diagnostics / Settings sidebar, unified `Ctrl+K` Omni-Command search & quick-action bar, collapsible right-side Inspector (`Ctrl+I`), Material 3 pill controls, standardized `32px` / `26px` action heights, viewport-locked panes with internal scrolling, and Light/Dark/System themes.
- **Smart Lag Doctor (Phone Speed & Cleanup Check):** Automatically detects preinstalled RAM hogs, hidden adware suspects (`SYSTEM_ALERT_WINDOW`), and heavy background drainers with real measured **Before → After** free RAM and active task deltas.
- **Live Pop-up Ad Watcher, OTA Guard & QR Wi-Fi Pairing:** Added real-time foreground ad trap monitoring, OTA re-enable drift detection, Android 11+ QR Code wireless pairing, and drag-and-drop APK / Split APK installation.
- **Tri-State Select All & Completion Feedback:** Added safe tri-state Select All checkboxes (auto-skipping Protected and Unsafe packages) in both the Apps table header and Smart Lag Doctor RAM hogs, plus immediate authoritative state synchronization and completion dialogs across all actions.
- **Plain-Language Bilingual UX (EN / VI):** Standardized user-facing copy and inline guides across Apps, System, Settings, and Safety modals so every action is clear without developer jargon.
- **Refreshed Product Showcase:** Recaptured all 6 `1440×860` product screenshots and updated `README.md` & `README.vi.md`.

### Core & Safety Architecture
- 8-crate Pure-Rust workspace (`appdock-adb`, `appdock-android`, `appdock-store`, `appdock-safety`, `appdock-classify`, `appdock-core`, `appdock-desktop`, `appdock-cli`) with **38 strictly typed Tauri IPC commands**.
- Non-bypassable `SafetyEngine` (`DryRunPlanner` → sealed `ValidatedExecutionPlan`), immutable Hard Blocklist, live fail-closed Dynamic Protections, SQLite WAL journaling (`synchronous = FULL`), clean-room `Apache-2.0` catalog (`412` rules), and optional isolated `GPL-3.0` UAD-NG community descriptions.

## [2.1.0] - 2026-12-29

### Added
- **Apple HIG–Inspired Flat UI Redesign:** Standardized the Desktop v2 interface (`Tauri v2 + React 19 + TypeScript + Tailwind CSS v4`) on flat surfaces, `1px` hairlines, and Light/Dark/System theme parity.
- **Streamlined 3-Space Navigation + Contextual Recovery Sheet:** Consolidated the desktop app into 3 core destinations (`Apps`, `System`, `Settings`) plus a contextual **Recovery & Undo** sheet (`Ctrl+H`).
- **System Tools (`System` Tab):** Added real-time Device Health, Popup Ad Culprit Finder, Running Processes & RAM Monitor, Private DNS ad-blocking presets, UI Animation Speed, and Safe Reboot.
- **New Brand Logo & Multi-Size App Icons:** Added `docs/assets/logo.png`, `crates/appdock-desktop/icons/icon.png`, and multi-resolution `icon.ico`.

### Changed
- **Consolidated Single Desktop Stack:** Retired the legacy `appdock-gui` (`eframe`/`egui`) crate, reducing the workspace to 8 focused Rust crates + `ui/`.

### Fixed
- Fixed authoritative post-batch `last_packages` synchronization prior to `appdock://package-delta` events across partial failures, cancellation, disconnect, and unknown outcomes.
- Fixed Escape key layering on narrow windows, Inspector loading spinner stall on ADB errors, duplicate APK install error notices, independent per-toast timers, and clipboard error reporting.

## [1.0.0-alpha] - 2026-12-28

### Added
- Initial 8-crate Pure-Rust ADB client (`appdock-adb`), Android multi-user package scanner (`appdock-android`), SQLite WAL store (`appdock-store`), mandatory `SafetyEngine` (`appdock-safety`), 6-tier clean-room `Apache-2.0` classifier + opt-in isolated UAD-NG (`GPL-3.0`) adapter (`appdock-classify`), `DryRunPlanner` + `BatchExecutor` (`appdock-core`), `appdock-desktop`, and companion `appdock-cli`.
