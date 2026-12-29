# AppDock Read-Only DEX Helper & Metadata Architecture

License: `MIT OR Apache-2.0`

## Purpose

AppDock ships a **hybrid metadata & icon architecture**:

1. **Primary built-in extractor (Pure Rust, zero JDK/SDK needed):**
   - `crates/appdock-core/src/apk_label.rs` parses binary `AndroidManifest.xml` (AXML) and `resources.arsc` (ARSC) with Vietnamese/English locale priority.
   - `crates/appdock-core/src/icons.rs` extracts `.png`/`.webp` launcher icons normalized to `64×64` RGBA8 and caches them in SQLite LRU (`50 MiB / 1,000 icons`).
   - `crates/appdock-android/src/metadata.rs` reads `dumpsys diskstats` for batch App/Data/Cache storage breakdowns in **1 read-only ADB round-trip**.

2. **Optional On-Device Read-Only DEX Helper (`dex-helper/`):**
   - Source: `dex-helper/src/io/appdock/helper/AppDockHelper.java`
   - Rust client: `crates/appdock-core/src/dex_helper.rs`
   - Protocol: `protocol_version = 1` line-delimited JSON (`<= 2 MiB` bounded response, sanitized control chars, timeout + cancellation).
   - Security: Strictly read-only (`meta` / `icon` commands only), non-persistent (`app_process` exits immediately), SHA-256 verified before push.
   - Purpose: Adaptive/VectorDrawable icon rendering and localized labels without pulling full APKs.

## Build Status & Honest Compatibility

- Build script: `dex-helper/build.ps1` (Windows) and `dex-helper/build.sh` (Linux/macOS).
- Requires JDK 17+ (`javac`) and Android SDK `android.jar` + `d8` **only for contributors compiling the optional `.dex`**. End users never need JDK or SDK.
- **Current host status:** `javac` was not installed on this development machine (`d8.bat` and `android-37.0/android.jar` were present), so `appdock-helper.dex` binary compilation and on-device `app_process` runtime testing are marked **Pending**. The Rust client safely reports unsupported and falls back transparently to the built-in Pure-Rust AXML/ARSC + PNG/WebP extractor.

| Android SDK | Pure-Rust Fallback | Optional DEX Helper |
| :--- | :---: | :---: |
| Android 7.0–12 (SDK 24–32) | Supported | Eligible (Pending build & device QA) |
| Android 13–15 (SDK 33–35) | Verified on OPPO ColorOS SDK 33 | Eligible (Pending build & device QA) |
| Android < 7.0 (SDK < 24) | Supported | Unsupported (below `min-api 24`) |
