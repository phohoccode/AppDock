# AppDock — Installation, User & Troubleshooting Guide

## 1. Installation

### Option A: Build from Source (Windows, Linux, macOS)

Prerequisites: Rust `1.89+` (Edition 2024) and [Android SDK Platform Tools (`adb`)](https://developer.android.com/tools/releases/platform-tools).

```bash
git clone https://github.com/phohoccode/AppDock.git
cd AppDock
cargo build --release --locked -p appdock-gui -p appdock-cli
```

Binaries are written to `target/release/appdock` (`.exe` on Windows) and `target/release/appdock-cli`.

### Option B: Portable Archive (Windows `x86_64`)

When running a portable release archive (`AppDock-v1.0.0-windows-x86_64.zip`):

1. Verify the archive SHA-256 checksum against `SHA256SUMS.txt`:
   ```powershell
   Get-FileHash .\AppDock-v1.0.0-windows-x86_64.zip -Algorithm SHA256
   ```
2. Extract to any writable folder (for example `C:\Tools\AppDock\`). No installer or administrator rights are required.
3. Ensure **Android Platform Tools (`adb.exe`)** is available via one of:
   - Your system `PATH`
   - Android Studio (`%LOCALAPPDATA%\Android\Sdk\platform-tools`)
   - `%LOCALAPPDATA%\AppDock\tools\platform-tools\`

### How AppDock Handles ADB Server (Non-Interference Policy)

- If an ADB server is already listening on `127.0.0.1:5037` (or `ANDROID_ADB_SERVER_PORT`), AppDock connects directly to it without modifying it.
- AppDock **never** runs `adb kill-server` or restarts a server owned by Android Studio, `scrcpy`, or another tool.
- If no server is running, AppDock starts `adb start-server` silently without flashing a console window. If `adb` is missing, AppDock reports `ADB binary not found on this system`.

---

## 2. Preparing Your Android Device

1. Enable **Developer Options** (`Settings → About phone → tap Build number 7 times`).
2. Enable **USB Debugging** in Developer Options.
   - **OPPO / ColorOS:** Make sure USB connection mode is set to **File Transfer (Android Auto)** rather than *Charging only* or *MIDI* (otherwise ColorOS hides the ADB interface). If installing APKs via ADB is blocked, enable **Disable permission monitoring** near the bottom of Developer Options.
   - **Xiaomi / MIUI / HyperOS:** If installing APKs via ADB is blocked, enable **Install via USB** in Developer Options.
3. Connect the phone and accept the **Allow USB debugging** RSA prompt on the phone screen.
4. **Optional Wireless Debugging (Android 11+):** Enable **Wireless debugging** in Developer Options, open **AppDock → Settings → Wireless Connection**, enter the **Pair** endpoint + 6-digit code (once), then connect using the Wireless Debugging IP:Port. You can unplug the USB cable once connected over Wi-Fi.

---

## 3. Desktop GUI Workflows

AppDock is organized into 4 workspaces in the left sidebar:

- **Apps:** Unified app list with search, quick segments (`All`, `Safe to Clean`, `User`, `System`, `Disabled`), optional `Filters`, Hybrid App Icons (`30×30` in list, `44×44` in Inspector), and the collapsible right-hand Inspector.
- **Recovery:** Removed System Apps browser, Saved States (Snapshots) diff & restore, Recent Activity undo, and offline Emergency Recovery Script export (`.bat` / `.sh`).
- **Profiles:** Save and apply portable `.appdock-profile.json` cleanup profiles across devices with automatic compatibility warnings and Safety Engine revalidation.
- **Settings:** Light/Dark theme, English/Tiếng Việt language, Safe/Expert Mode, Wireless Connection, App Recognition Database (clean-room + optional UAD-NG), and collapsible **Diagnostics** (ADB server info, scan timing, and `Clear Icon Cache`).

### Safe Cleanup Workflow
1. Verify the top bar shows the intended **Device** and **Android User/Profile** (e.g. `User 0` vs Work Profile).
2. Confirm the sidebar footer shows **Protection Active** (green shield icon).
3. Click **Save State** before making changes.
4. Switch to **Safe to Clean** (or browse **All** and inspect individual apps in the right Inspector).
5. Select desired apps and click **Disable** (or **Remove**).
6. Carefully check every line in the **Review Changes** confirmation sheet (target device, Android user, effective action, reversibility, and skipped protected items), check any required acknowledgments, and click **Apply Changes**.

### APK & Split APK Install / Export
- **Install:** Click **+ Install APK** in the top bar and pick one `.apk`, multiple split `.apk` files, or a `.apks` / `.xapk` / `.apkm` bundle. AppDock checks ZIP header consistency, Zip-Slip paths, ZIP-bomb ratios, duplicate splits, and binary `AndroidManifest.xml` before staging.
- **Export:** Select any installed app and click **Export APK** in the Inspector (or **Technical Details → Export Split Folder...**).

### Hybrid App Icons & Cache
- AppDock renders instant pastel category/monogram squircles immediately (`0 ms`), then lazily pulls raster `.png`/`.webp` launcher icons from `base.apk` for visible rows (`<= 25 MB` over Wi-Fi, `<= 60 MB` over USB, max 2 concurrent pulls) and caches `64×64` PNGs in SQLite LRU (`50 MB / 1,000 icons`).
- For apps larger than the automatic cap, click **Load Real Icon** inside the Inspector if you want to pull their icon on demand. Clear disk cache anytime via **Settings → Diagnostics → Clear Icon Cache**.

### Optional External Community Catalog (UAD-NG, `GPL-3.0`)
- By default, AppDock operates **100% offline** using its bundled clean-room `Apache-2.0` catalog (`catalog/rules/baseline_v1.json`).
- To expand OEM/bloatware coverage, open **Settings → App Recognition Database**, read the **GPL-3.0** notice, check the explicit consent box, and click **Import Local JSON...** (offline) or **Download Latest (HTTPS)**.
- External catalog files are isolated in `<app_data>/catalogs/external/uad-ng/` and can be disabled, rolled back, or removed anytime with zero device mutations.

---

## 4. Safety Warnings & Recovery Limitations

> **Read Carefully Before Modifying Packages**
> 1. **Saved State (Snapshot) ≠ Full App Data Backup:** Snapshots record only `Enabled`, `Disabled`, and `UninstalledForUser` package states. They do **not** back up photos, messages, game saves, or private `/data/data` databases.
> 2. **APK Export ≠ App Data Backup:** Exporting `.apk`/`.apks` saves installable binaries only, never user data.
> 3. **Removing User Apps Permanently Deletes Data:** Uninstalling a user-installed app permanently deletes its local data and cannot be undone by a Saved State.
> 4. **Prefer Disable for System Apps:** In Safe Mode, AppDock automatically converts system-app removal to `Disable` (`pm disable-user`), which is instantly reversible via `Enable`.
> 5. **Unknown Apps Are Never Assumed Safe:** Do not remove `Unknown` packages unless you know what they do.
> 6. **External Recommendations Are Informational:** Community rules can be wrong for specific OEM ROMs. AppDock's immutable Hard Blocklist and live Dynamic Protections always win.
> 7. **Emergency Recovery Scripts (`.bat` / `.sh`):** Export from **Recovery → Export Script...** before large cleanups. Scripts verify `ro.serialno` and target Android user before running and restore system packages only.

---

## 5. Troubleshooting

| Symptom | Likely Cause | Resolution |
| :--- | :--- | :--- |
| `ADB binary not found on this system` | Android Platform Tools not installed or missing from `PATH`. | Install Platform Tools and add `platform-tools` to `PATH` (or `<app_data>/tools/platform-tools/`). |
| Phone plugged in via USB but `No Device Connected` | Phone USB mode is set to *Charging Only* or *MIDI* (common on OPPO/ColorOS), or USB Debugging is off. | Pull down the notification shade on the phone, switch USB mode to **File Transfer**, toggle **USB Debugging** on, tap **Allow**, then click **Refresh**. |
| Device shows as `Unauthorized` | RSA USB debugging prompt not accepted on phone. | Unlock phone, check **"Always allow from this computer"**, tap **Allow**, then click **Refresh**. |
| Sidebar shows **Safety Lock On** (red shield) | One or more mandatory dynamic probes (Launcher, IME, WebView, MDM) could not be read. | Reconnect cable/Wi-Fi, unlock the phone screen, and click **Refresh**. Destructive actions remain fail-closed until probes succeed. |
| `SELinux denied reading '/system_ext/overlay/...'` during APK Export | Non-root ADB cannot read restricted OEM overlay partitions. | Normal Android security boundary; user apps and readable system APKs export normally without root. |
| `INSTALL_FAILED_USER_RESTRICTED` on Xiaomi or OPPO | OEM blocks ADB installs by default. | Enable **Install via USB** (Xiaomi) or **Disable permission monitoring** (OPPO) in Developer Options. |
| Operation marked `Needs Check` after disconnect | Connection dropped mid-mutation; AppDock never blindly retries. | Reconnect device, open **Recovery**, and click **Sync Device** to reconcile against live device state. |
| Blank window or OpenGL error on Windows Server / RDP | Virtual GPU lacks OpenGL 2.1+ ICD driver. | Install vendor GPU drivers or place Mesa3D software `opengl32.dll` next to `appdock.exe`. |

---

## 6. Known Limitations

1. **No Root / No `/data/data` Backup:** AppDock does not use root and cannot back up private app data.
2. **Vector-Only APK Icons & Localized Labels:** APKs with only XML vector icons (no `.png`/`.webp` raster asset) render AppDock's category squircle/monogram; an optional on-device read-only DEX agent is planned for `v1.1+`.
3. **Host Pre-Install APK Signing:** Host checks ZIP consistency, Zip-Slip, ZIP-bomb, duplicate splits, and `AndroidManifest.xml`; APK Signature Scheme v2/v3 verification is delegated to Android's `PackageManager`.
4. **Upstream UAD-NG Signatures:** Upstream `uad_lists.json` does not ship Ed25519 signatures; AppDock validates HTTPS TLS, 8 MiB size limit, and strict JSON schema, using local SHA-256 strictly as a cache integrity guard.
5. **Multi-OEM Physical QA Coverage:** Real-device testing has been executed on OPPO Reno6 5G (ColorOS / Android 13); multi-OEM physical lab verification is tracked in [REAL_DEVICE_MUTATION_TEST_PLAN.md](REAL_DEVICE_MUTATION_TEST_PLAN.md).
