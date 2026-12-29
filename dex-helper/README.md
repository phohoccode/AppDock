# AppDock Read-Only DEX Helper (`protocol_version = 1`)

License: `MIT OR Apache-2.0` (clean-room source, zero GPL/LGPL code).

This optional helper runs on-demand through Android `app_process` from `/data/local/tmp/appdock-helper.dex` to read:
- Localized app labels from `PackageManager`
- Adaptive & `VectorDrawable` launcher icons rendered to bounded `64×64` PNGs
- Package version & APK size without pulling full APKs over USB/Wi-Fi

## Security Model
- **Strictly read-only:** Only accepts `meta` and `icon` commands; zero mutation APIs, zero generic shell execution, zero network/storage writes.
- **Non-persistent:** Exits immediately after printing one bounded JSON line (`<= 1 MiB` enforced on host).
- **SHA-256 verified:** Rust refuses to push or execute any `.dex` artifact whose SHA-256 does not match the configured digest.
- **Graceful fallback:** End users do **not** need JDK or Android SDK. When no prebuilt `.dex` is bundled or an OEM ROM blocks `app_process`, AppDock transparently falls back to its built-in Pure-Rust `AndroidManifest.xml` / `resources.arsc` + `.png`/`.webp` APK extractor.

## Reproducible Build Instructions

Prerequisites: JDK 17+ (`javac`), Android SDK `platforms/android-XX/android.jar`, and `build-tools/XX/d8`.

```powershell
# Windows (PowerShell)
.\dex-helper\build.ps1
```

```bash
# Linux / macOS
./dex-helper/build.sh
```

Outputs `dex-helper/dist/appdock-helper.dex` and `dex-helper/dist/appdock-helper.dex.sha256`.
