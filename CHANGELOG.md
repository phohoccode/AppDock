# Changelog

All notable changes to **AppDock** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [2.1.0] - 2026-12-29

### Added
- **Apple HIG–Inspired Flat UI Redesign:** Standardized the entire Desktop v2 interface (`Tauri v2 + React 19 + TypeScript + Tailwind CSS v4`) on clean flat surfaces, `1px` hairlines, restrained semantic color accents, and Light/Dark/System theme parity — keeping backdrop depth strictly for floating overlays (`ContextMenu`, `Popover`, `Modal Sheet`, `ToastStack`).
- **Streamlined 3-Space Navigation + Contextual Recovery Sheet:** Consolidated the desktop app into 3 core destinations (`Apps`, `System`, `Settings`) plus a focused contextual **Recovery & Undo** sheet (`Ctrl+H`) for restoring removed system apps and undoing recent operations.
- **System Tools (`System` Tab):** Added real-time **Device Health** (Battery, RAM, Internal Storage), **Popup Ad Culprit Finder** (foreground activity & overlay window detection), **Running Processes & RAM Monitor** (with Stop / Restrict Background), **Private DNS** ad-blocking presets, **UI Animation Speed** (`0.5×` / `1×` / `0×`), and single-button **Safe Reboot** — all strictly safety-gated through sealed Rust plans.
- **New Brand Logo & Multi-Size App Icons:** Added minimalist Apple HIG squircle icon (`docs/assets/logo.png`, `crates/appdock-desktop/icons/icon.png`, multi-resolution `icon.ico`) and synchronized vector brand mark.
- **Global README Showcase:** Updated `README.md` and `README.vi.md` with Light/Dark responsive screenshots and verified architecture/feature matrices.

### Changed
- **Focused Product Scope (Feature Pruning):** Removed redundant/rarely-used desktop UI clutter (`.appdock-profile.json` export/import UI, redundant static template cards, 9-column table customization, manual Snapshot Diff / offline `.bat`/`.sh` script UI, raw 8-dropdown AppOps wall, 5-button Standby Bucket selector, Per-App Logcat, Display DPI tweak, Screenshot button, Recovery/Bootloader reboot buttons, redundant `-k` / `-d` / `-g` dialogs, and dev ADB telemetry) while preserving 100% of `appdock-core`, `appdock-safety`, `appdock-store`, and `appdock-cli`.
- **Tightened Desktop IPC Surface:** Reduced frontend-callable Tauri IPC endpoints from 47 to **32 strictly typed commands** matching the UI 1-to-1.
- **Clarified App Knowledge Database UX:** Renamed catalog settings to **App Knowledge Database** (*Từ điển nhận diện ứng dụng*) with plain-language explanation that entries are reference-only (never auto-disabling apps) and consolidated UAD-NG secondary actions into a compact overflow menu.
- **Consolidated Single Desktop Stack:** Retired the legacy `appdock-gui` (`eframe`/`egui`) crate, reducing the workspace to 8 focused Rust crates + `ui/`.

### Fixed
- Fixed authoritative post-batch `last_packages` synchronization prior to `appdock://package-delta` events across partial failures, cancellation, disconnect, and unknown outcomes.
- Fixed Escape key layering on narrow windows so closing a modal sheet never closes the underlying Inspector drawer.
- Fixed Inspector loading spinner stall on ADB errors (added `appdock://package-details-error` + Retry), duplicate APK install error notices, independent per-toast timers, and clipboard error reporting.

## [1.0.0-alpha] - 2026-12-28

### Added
- Initial 8-crate Pure-Rust ADB client (`appdock-adb`), Android multi-user package scanner (`appdock-android`), SQLite WAL store (`appdock-store`), mandatory `SafetyEngine` (`appdock-safety`), 6-tier clean-room `Apache-2.0` classifier + opt-in isolated UAD-NG (`GPL-3.0`) adapter (`appdock-classify`), `DryRunPlanner` + `BatchExecutor` (`appdock-core`), `appdock-desktop`, and companion `appdock-cli`.
