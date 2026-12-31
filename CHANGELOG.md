# Changelog

All notable changes to **AppDock** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [1.3.1] - 2026-12-31

### Fixed & Improved
- **Bilingual Toast Notifications & Zero Raw Technical Errors (`appdock-desktop`, `ui`):**
  - Added `humanize_error_cause_bilingual` and `NoticeDto::error_for_action` in `appdock-desktop` so all 22 Rust error notices map USB/Wi-Fi/QR pairing, authorization, timeout, OEM lock, Deep Sleep, APK/XAPK, network, and filesystem errors into clear English & Vietnamese messages while logging technical details to `tracing::warn!`.
  - Expanded `formatErrorNotice` in `ui` to cover 22+ error patterns, replaced the raw passthrough fallback with a clean bilingual fallback, added defense-in-depth technical trace detection in `prefsSlice`, and localized `ToastStack`'s dismiss button label.
- **Restored Fluid UI Animations for Upgrading Users (`ui`):**
  - Ignored any stale `reducedEffects: true` persisted in `localStorage` from pre-`v1.3.0` builds after the manual toggle was removed, while continuing to respect the operating system's `prefers-reduced-motion` accessibility setting.

## [1.3.0] - 2026-12-30

### Highlights
- **Intelligent Android Management (Phases 1–4):** Activity Limits / Tamed Mode (`Gentle` / `Balanced` / `Aggressive`) with exact SQLite WAL baseline restoration, standalone Restricted Settings unlock (Android 13+), lazy Dependency Analyzer, OEM Smart Assistant, Post-Debloat Health Check, binary-search Culprit Finder, Pre-OTA / Post-OTA Re-apply, Multi-Profile Audit, and Android TV Launcher Wizard.
- **Pre-Install APK / XAPK / APKS Version Check:** Inspects `package`, `versionCode`, and `versionName` locally before sending any bytes over ADB; when an app is already installed, opens a confirmation dialog comparing installed vs. APK versions (`Update`, `Reinstall`, or `Downgrade` warning with `-d` opt-in).
- **Samsung Deep Sleep Detection & Clearer Diagnostics:** Detects apps auto-disabled by Samsung One UI Deep Sleep (`enabled=4` / `lastDisabledCaller: auto_disabler`), surfaces accurate **Deep Sleep / Nghỉ sâu** badges, Inspector advisories, and 1-click **Open App Settings**, and preserves full multi-line `SecurityException` diagnostics.
- **Refined Desktop UI, Offline IBM Plex Typography & Fluid Motion:** Self-hosted offline **IBM Plex Sans Variable** + **IBM Plex Mono** fonts, user-selectable **Text Size** (`Standard` / `Medium` / `Large`), restrained risk-semantic button palette with built-in loading spinners, unified **Speed & RAM** panel, expanded Device Vitals telemetry, calibrated spring/ease animations across all modals & tabs, and `120s` timeouts for heavy `ClearData` / `ClearCache` operations.

### Added
- **Intelligent Android Management (Phases 1–4):**
  - **Activity Limits / Tamed Mode (`Gentle`, `Balanced`, `Aggressive`) & Exact Baseline Untame (`appdock-safety`, `appdock-core`, `appdock-store`, `ui`):** Checks SDK & ROM capabilities (`am set-standby-bucket`, `Restricted` bucket on SDK 30+ with `Rare` fallback, `RUN_ANY_IN_BACKGROUND` vs `RUN_IN_BACKGROUND`, `POST_NOTIFICATION`, `START_FOREGROUND`) and enforces protection of Hard Blocklist, MDM, active/last Launcher, IME, WebView, Dialer, SMS, Active Settings, TV Core services, and Accessibility/VPN services across every level. Persists exact pre-tame `AppOps`, `RuntimePermissions`, and `StandbyBucket` baselines in SQLite WAL schema v2 (`tame_baselines`) without overwriting original baselines when switching levels; `Untame` restores exact saved values and preserves external drift.
  - **Standalone Restricted Settings Unlock (`ControlAction::AllowRestrictedSettings`):** Independent SDK 33+ action gated by `validate_control_plan` with mandatory security warning and explicit confirmation (`requires_expert_ack`), never bundled into Activity Limits or auto-executed.
  - **Lazy Dependency Analyzer (`appdock-android`, `appdock-core`, `ui`):** Extracts `usesLibraries`, `usesOptionalLibraries`, `usesStaticLibraries`, `sharedUserId`, and `overlayTarget` from existing `dumpsys package` output without extra ADB round-trips, classifying edges into `ConfirmedDependency`, `PotentialDependency` (strictly for `sharedUserId`), and `Unknown`.
  - **OEM Smart Assistant (`appdock-core`, `ui`):** ROM-specific advisories (`HyperOS/MIUI`, `ColorOS/RealmeUI/OxygenOS`, `OneUI`, `Android TV`) translating vendor lock/permission errors into safety-gated actions.
  - **Post-Debloat Health Check (`appdock-core`, `ui`):** Evaluates Launcher, IME, WebView, PackageInstaller, DownloadManager, Telephony roles, Browser, and TV core services with `Healthy`, `Warning`, `Critical`, `Unknown`, and `Unsupported` statuses — separating package enabled state from live runtime capability (explicitly marking runtime FCM/notification delivery as `Unknown`).
  - **Smart Rollback & Binary-Search Culprit Finder (`appdock-store`, `appdock-core`, `ui`):** Persists bisect sessions in SQLite WAL schema v2 (`bisect_sessions`), supporting multiple culprits, flaky/intermittent results (`Inconclusive`), durable pause/cancel/resume, and explicit user review before re-disabling cleared packages.
  - **Pre-OTA Restore & Post-OTA Re-apply (`appdock-core`, `ui`):** Captures `Pre-OTA Checkpoint` snapshots with `build_fingerprint`, generates safety-gated restore plans prior to OS updates, and re-validates Post-OTA re-apply against the live ROM, `user_id`, and `SafetyEngine` as a brand-new sealed `ValidatedExecutionPlan`.
  - **Multi-Profile Audit & Android TV Launcher Wizard (`appdock-core`, `ui`):** Audits accessible user profiles (`Owner`, `WorkProfile`, `Guest`, `CloneOrDualApp`) strictly within each `(physical_serial, user_id)` scope without unlocking locked profiles or synchronizing mutations across users, and adds a 4-step Android TV Launcher Wizard verifying an enabled alternative launcher is active Home and TV protections are verified before permitting a reversible `Disable` plan for the stock launcher.
- **Pre-Install APK / XAPK / APKS Version Inspection (`appdock-core`, `appdock-desktop`, `ui`):**
  - Parses `<manifest>` (`package`, `split`, `versionCode`, 64-bit `versionCodeMajor`, `versionName`) from binary `AndroidManifest.xml` / `resources.arsc` and `.xapk` `manifest.json` locally before any ADB transfer.
  - Installs new apps immediately with zero extra prompts; when already installed on the active device/user, opens `ApkInstallConfirmModal` comparing installed vs. APK versions (`Update`, `Reinstall`, or `Downgrade` warning passing `-d`).
- **Samsung One UI Deep Sleep Detection (`appdock-android`, `appdock-core`, `appdock-desktop`, `ui`):**
  - Parses `enabled=4` (`DISABLED_UNTIL_USED`) and `lastDisabledCaller: auto_disabler` from `dumpsys package` (zero extra round-trips in Inspector; targeted read-only check when `Enable` fails with `SecurityException`).
  - Surfaces an early **In Deep Sleep Mode** advisory card in the Inspector and an accurate **Deep Sleep / Nghỉ sâu** badge with 1-click **Open App Settings** in the completion dialog.

### Improved & Fixed
- **Desktop Typography, Text Size & Button Hierarchy (`ui`):** Replaced Inter/JetBrains Mono with self-hosted offline **IBM Plex Sans Variable** + **IBM Plex Mono** (Latin + Vietnamese), added 3-level persisted **Text Size** (`Standard` / `Medium` / `Large`) with dynamic virtualized row heights, unified a clean 3-role button palette with built-in loading spinners (`aria-busy`), and removed trailing `...` from button labels.
- **Fluid Animations & UI Cleanup (`ui`):** Calibrated GPU-only modal/tab/toast motion presets across all 7 dialogs and sub-tabs, added smooth Running → Completion state transitions and animated `ErrorCrossmark` / `WarningBadgeMotion`, merged Smart Lag Audit + Top RAM Apps into **Speed & RAM**, expanded Device Vitals telemetry, streamlined Wireless QR/Wi-Fi setup, removed duplicate Recovery settings rows, and added explicit feedback for previously silent actions.
- **Large App `ClearData` / `ClearCache` Timeout & Error Parsing (`appdock-core`, `appdock-desktop`):** Raised `ClearData` / `ClearCache` ADB timeouts from `20s` to `120s` (`recommended_control_timeout`), fixed `classify_oem_command_error` so multi-line `java.lang.SecurityException` details are never truncated after `Exception occurred while executing '...':`, and corrected `enable` `SecurityException` notices so user apps are not mislabeled as locked system apps.

### Verification Status
- Verified via `cargo fmt --all -- --check`, `cargo verify-lint` (`clippy --all-targets -D warnings`), full Rust workspace & Mock ADB tests (`cargo verify-test`), `cargo deny check`, React TypeScript typecheck, Vitest (`54` tests), and Vite production build.
- **Real-Device Notes:** `ClearData` timeout handling, QR Wi-Fi pairing, APK/XAPK pre-install version inspection, and read-only Samsung Deep Sleep detection were checked on physical Samsung SM-S908E (Android 16 / One UI). Physical Android TV / Tablet hardware flows and full Intelligent Android Management mutation flows remain verified via automated Rust, Mock ADB, and UI test suites.

## [1.2.0] - 2026-12-30

### Highlights
- **Android TV, Google TV, Android TV Box & Tablet Support:** Full form-factor & capability detection, dual `LAUNCHER` + `LEANBACK_LAUNCHER` scanning/launching, dedicated TV Safety Engine protections, and a clean-room `Apache-2.0` TV bloatware catalog (`43` rules).
- **Partial APK Metadata & Icon Extraction for Large APKs (`> 45/60 MiB`):** Reads `AndroidManifest.xml`, `resources.arsc`, and raster launcher icons directly on-device via binary-safe ADB `shell,v2,raw:` streaming (`unzip -p`) without downloading full 100–300+ MiB APKs — making large OEM and third-party apps (such as **Soloop Cut**, **O Relax**, **Chrome**, and **Snapseed**) immediately searchable by their real Android display name and cached in SQLite.
- **Clear Bilingual System-App & OEM-Blocked Feedback (EN / VI):** Replaced raw `Post-condition mismatch` / `0 succeeded` jargon with plain-language bilingual completion titles (`Could not disable App Market` / `Không thể tắt App Market`), accurate **`Blocked by phone` / `Hãng khóa`** pills, bilingual protected-app explanations in **Review Changes**, and an optional collapsed **Technical Details** disclosure.
- **Keyboard Shortcuts & Streamlined Filtering UX:** Enabled global shortcuts (`Ctrl+1/2/3`, `Ctrl+I`, `Ctrl+H`, `Ctrl+\`, `Ctrl+R`) while the `Ctrl+K` Quick Commands bar is open and on Vietnamese keyboard layouts (`e.code`), hid the duplicate toolbar **Filters** button while the left Facet Tree is expanded (adding a contextual **Reset** button at the top of the tree), and removed visual noise dots from the **Recommendation** column.

### Added
- **Android TV, Google TV, Android TV Box & Tablet Support:**
  - **Evidence-Based Device Form Factor & Capability Detection:** Automatically classifies `Phone`, `Tablet`, `AndroidTv`, `GoogleTv`, `TvBox`, and `Unknown` in a single ADB round-trip using Android system properties, `pm list features`, active `CATEGORY_HOME`, display metrics (`sw >= 600dp`), and battery presence, with session-scoped fingerprint caching invalidated on disconnect or `transport_id` change.
  - **Dual-Category Package Scanner & Leanback App Launch:** Queries both `LAUNCHER` and `LEANBACK_LAUNCHER` in the existing single scan round-trip with deduplication, preserves non-launcher services, and resolves `LEANBACK_LAUNCHER` first with fallback to `LAUNCHER` on TV environments (scoped to `--user <id>`, zero hardcoded OEM activities).
  - **TV Safety Engine & Fail-Closed TV Probes:** Activates TV protections from either form factor or observed TV capabilities (`has_leanback`, `has_live_tv`, `has_tv_tuner`, `has_hdmi_cec`), adds conditional TV dynamic probes (`LEANBACK_HOME`, active `SETTINGS`, `TvInputService`, `IBluetooth`, `DEVICE_INITIALIZATION_WIZARD`) that incur zero overhead on phones, protects TV core packages (`com.android.tv.settings`, `com.android.bluetooth`, `com.android.providers.tv`, `com.google.android.tv.remote.service`, `com.google.android.gms`, `com.google.android.gsf`, `setupwraith`), and fails closed if mandatory TV probes are missing.
  - **Clean-Room `Apache-2.0` TV Bloatware Catalog (`catalog/rules/tv_v1.json`):** Added 43 conservative, evidence-backed rules covering Sony, TCL, Xiaomi TV / Mi Box, Chromecast with Google TV, Nvidia Shield, Philips Android TV, and common TV Boxes (Amlogic/Rockchip), separating promo/ad apps, preloaded streaming apps, OEM utilities, and essential TV core services.
  - **Capability-Aware UI & Multi-Port Wireless ADB:** Displays device type labels and `Smartphone` / `Tablet` / `Tv` icons, includes Leanback apps in the **Home Screen** filter, renders **AC Power** on mains-powered TV/TV Box devices without internal batteries, gates Private DNS and QR Code pairing strictly on observed capabilities, and supports TCP/IP ADB on any custom port.
  - **Verification Note:** Android Phone flows were regression-checked read-only on real hardware (OPPO A3x / ColorOS); Android TV, Google TV, TV Box, and Tablet flows passed automated mock ADB & UI test suites and have **not yet been verified on physical TV or Tablet hardware**.
- **Binary-Safe Bounded ADB `shell_bytes` & Partial APK Extractor (`appdock-adb`, `appdock-core`, `appdock-desktop`):**
  - Enforces pre-allocation packet, `stdout`, `stderr`, and decoded image dimension caps alongside strict APK path & ZIP entry allowlists (blocking shell injection and glob wildcards).
  - Decouples label extraction from icon extraction so real Android names are always persisted and searchable even on vector-only APKs, with automatic cache invalidation on APK update, locale change, or parser version (`vi:v3`).

### Improved & Fixed
- **System-App Completion & Blocked Notices:** Added bilingual classification for `Post-condition mismatch` (Disable / Remove / Enable), `TOCTOU drift`, `Failure [-1000]`, `DELETE_FAILED_*`, `SecurityException`, and connection drops; fixed `0 succeeded` batches displaying "Partially completed"; localized `BlockedItem` explanations in **Review Changes**.
- **Desktop Keyboard Shortcuts:** Fired navigation/command shortcuts cleanly from the `Ctrl+K` search input (closing the dropdown automatically) and matched both `e.key` and physical `e.code` for Vietnamese IME compatibility while keeping regular form inputs guarded.
- **Apps Workspace Polish:** Removed circular dots from the **Recommendation** column, showed the 3-group **Filters** popover only when the left Facet Tree is collapsed or the window is narrow (`< 900px`), and added an inline **Reset** action at the top of the Facet Tree when filters are active.

## [1.1.0] - 2026-12-30

### Highlights
- **Major Runtime Performance Optimization (Rust Core + React 19 UI):** Eliminated icon-burst UI jank, SQLite connection churn, unbounded protocol threads, and background warmup contention across large package lists (500 to 5,000 packages), verified with symmetric Release benchmarks and a 10-minute interactive soak test on real Android hardware.
- **Formatted Markdown Release Notes in Settings:** Rendered GitHub release notes cleanly as structured Markdown directly inside the Settings update checker.
- **Clean Modular Architecture (Zero API/Safety Regression):** Decomposed monolithic Rust desktop/store/core/CLI modules and React store/pages/components into focused, domain-oriented modules while preserving 100% of IPC contracts, event payloads, UI design, and non-bypassable Safety Engine invariants.

### Performance Improvements (Release Profile, 3-Run Medians)
- **Smooth Icon Burst & Scroll Pacing (5,000 packages):** Chromium compositor `rAF` frame interval dropped from **34.6 ms → 7.1 ms (P50)** and **48.6 ms → 14.1 ms (P95/P99)** with **0 dropped frames > 33.3 ms** (down from 8), while React icon-burst render count dropped **95%** (`202 → 10`) and total commit duration improved **102×** (`11,201 ms → 108.8 ms`).
- **Bounded Icon Pipeline & Persistent SQLite Worker:** Replaced per-request `std::thread::spawn` in `appdock-icon://` with bounded async concurrency (`Semaphore(16)`, queue cap `256`), introduced a single persistent `IconDbWorker` connection (**125× faster** icon cache touches on a real 4.5 MB DB copy, eliminating 99.5% of SQLite opens), and throttled background icon warmup (**4.4× faster** cold icon loading and **91.5% fewer** ADB `sync:STA2` calls at 5,000 packages).
- **Lower Desktop Memory & Thread Footprint:** Reduced live Windows Release process-tree memory (including WebView2) by **17 MB Working Set** (`450.8 → 433.7 MB`) and **14.6 MB Private Memory** (`239.7 → 225.1 MB`) with fewer OS threads (`177.5 → 172.9`).

### Fixed & Hardened
- **HTTP 503 Icon Recovery:** Added bounded backoff retry (`250ms` → `750ms`) with timer cleanup in `AppIcon` so transient `appdock-icon://` backpressure never leaves icons stuck on fallback placeholders.
- **Graceful Worker Shutdown & Disconnect Cleanup:** Broke the `DesktopActor` shutdown reference cycle so `IconDbWorker` drains pending SQLite writes and joins its OS thread cleanly on exit; cancelled live Ad Trap and released cached labels, package buffers, and `IconStore` registrations on device disconnect.
- **Self-Healing PNG Cache Integrity:** Added structural PNG header + `IEND` trailer validation (`verify_cached_icon_png_file`) that automatically removes and unregisters truncated or corrupted cache files without full-file decode overhead.
- **Rules of Hooks Fix:** Removed a latent conditional `useMemo` call in `SystemPage` by moving process PSS calculation into `ProcessesPanel`.

### Architecture & Maintainability
- Modularized `appdock-desktop` (`bridge/` 9 modules, `dto/` 7 modules), `appdock-store` (`db/` 6 modules), `appdock-core` (`apk_label/` 4 modules + `executor.rs` helpers), `appdock-android` (`system_tools/` 5 modules), and `appdock-cli` (`main.rs`, `args.rs`, `handlers.rs`).
- Modularized React UI into unified 5-slice Zustand store (`ui/src/store/slices/*`), custom app hooks (`useDesktopEvents`, `useWindowChrome`, `useGlobalShortcuts`), and domain panels/components for `SystemPage`, `SettingsPage`, `PackageInspector`, and `TitleBar`.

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
