# AppDock — Installation, User & Troubleshooting Guide

## 1. Installation Guide (Windows Portable)

1. Download `AppDock-v1.0.0-windows-x86_64.zip` and verify its SHA-256 checksum against `SHA256SUMS.txt`:
   ```powershell
   Get-FileHash .\AppDock-v1.0.0-windows-x86_64.zip -Algorithm SHA256
   ```
2. Extract the archive to any writable directory (for example `C:\Tools\AppDock\`). No installer or administrator privileges are required.
3. **Install Android Platform Tools (`adb`)** if not already installed:
   - Download official Android SDK Platform Tools from <https://developer.android.com/tools/releases/platform-tools>.
   - Either add the `platform-tools` folder to your Windows `PATH`, install via Android Studio (`%LOCALAPPDATA%\Android\Sdk\platform-tools`), or place `platform-tools\adb.exe` inside `%LOCALAPPDATA%\AppDock\tools\platform-tools\`.
4. **How AppDock Handles ADB Server (Non-Interference Policy):**
   - If an ADB server is already listening on `127.0.0.1:5037` (or `ANDROID_ADB_SERVER_PORT`), AppDock connects directly to it without touching it.
   - AppDock **never** runs `adb kill-server` or restarts a server owned by Android Studio, `scrcpy`, or another tool.
   - If no ADB server is listening, AppDock launches `adb start-server` on demand without flashing a console window. If `adb.exe` is missing, AppDock reports `ADB binary not found on this system`.

---

## 2. Preparing Your Android Device

1. Enable **Developer Options** (`Settings → About phone → tap Build number 7 times`).
2. Enable **USB Debugging** (and **Wireless Debugging** on Android 11+ if connecting over Wi-Fi).
3. On Xiaomi MIUI/HyperOS, if you plan to install APKs via ADB, you may also need **Install via USB** in Developer Options.
4. Connect the phone and accept the **Allow USB debugging** RSA prompt on the phone screen.

---

## 3. Core Workflows

### Safe Debloating (Recommended Flow)
1. Launch `appdock.exe` and verify the top bar shows your intended **Device** and **Android User/Profile** (e.g. `User 0` vs Work Profile).
2. Confirm the left sidebar **Safety Shield** shows `Dynamic Probes OK`.
3. Capture a **Snapshot State** before making any changes.
4. Filter packages by `Recommended` (or inspect individual packages in the right-hand Inspector).
5. Select desired packages and click **Dry Run: Disable**.
6. Review the **Dry Run Preview** modal (target device, Android user, exact effective actions, reversibility, and blocked items) and click **Execute** only after verifying every line.

### APK & Split APK Installation / Export
- **Install:** Click **Install APK / Split APK...** and pick one `.apk`, multiple split `.apk` files, or a single `.apks` / `.xapk` / `.apkm` archive. AppDock validates ZIP header consistency, Zip-Slip paths, ZIP-bomb ratios, and binary `AndroidManifest.xml` before staging.
- **Export:** Select any installed package and click **Export APK / .apks...** or **Export Split Folder...**. Exported `.apks` bundles can be reinstalled directly by AppDock.

### Optional External Community Catalog (UAD-NG, GPL-3.0)
- By default, AppDock runs **100% offline** using its bundled clean-room `Apache-2.0` baseline catalog.
- To increase package coverage, open **Catalogs & Coverage**, review the **GPL-3.0** license and integrity notice, check the explicit consent box, and either **Import Local `uad_lists.json` (Offline)** or **Download Latest UAD-NG (HTTPS)**.
- External catalog files are stored in isolated user cache (`%LOCALAPPDATA%\AppDock\catalogs\external\uad-ng\`). You can **Disable**, **Rollback**, or **Remove** the external catalog at any time with zero device mutations.

---

## 4. Safety Warnings & Recovery Limitations

> **Read Carefully Before Modifying Packages**
> 1. **Package State Snapshot is NOT a Full App Data Backup:** Snapshots record only whether packages were `Enabled`, `Disabled`, or `UninstalledForUser`. They do **not** back up photos, chats, saves, or private app databases in `/data/data`.
> 2. **APK Export is NOT an App Data Backup:** Exporting `.apk`/`.apks` saves only the installable binaries, never user data.
> 3. **Uninstalling User Apps Permanently Deletes Data:** Unless you have exported your data separately inside the app or cloud, uninstalling a user-installed app cannot be undone by AppDock Snapshot.
> 4. **System Packages — Prefer Disable Before Uninstall:** In Safe Mode, AppDock automatically downgrades system-app uninstall to `Disable` (`pm disable-user`), which is instantly reversible via `pm enable`.
> 5. **Unknown Packages Are NOT Safe:** Never assume an `Unknown` package is bloatware.
> 6. **External Catalog Recommendations Are Informational:** Community lists can contain mistakes for specific OEM ROMs. AppDock's Hard Blocklist and Live Dynamic Protections always take precedence, and conflicts are highlighted in the UI.
> 7. **Emergency Recovery Scripts (`.bat` / `.sh`):** Export scripts from **Recovery & History** before heavy debloating. These scripts verify `ro.serialno` and `pm list users` before running, and restore disabled / uninstalled-for-user **system** packages only (never uninstalled user apps or `/data/data`).

---

## 5. Troubleshooting Guide

| Symptom | Likely Cause | Resolution |
|---|---|---|
| `ADB binary not found on this system` | Android Platform Tools not installed or not in `PATH`. | Install Android Platform Tools and add `platform-tools` to `PATH` (or `%LOCALAPPDATA%\AppDock\tools\platform-tools\`). |
| Device shows as `Unauthorized` | USB debugging RSA prompt not accepted on phone. | Unlock phone, check **"Always allow from this computer"**, tap **Allow**, then click **Refresh**. |
| `Safety Shield: FAIL-CLOSED ACTIVE` | One or more mandatory dynamic probes (Launcher, IME, WebView, MDM) could not be read. | Reconnect cable/Wi-Fi, unlock the phone screen, and click **Rescan**. Destructive actions remain blocked while fail-closed. |
| `SELinux denied reading '/system_ext/overlay/...'` during APK Export | Non-root ADB lacks read access to restricted OEM overlay partitions. | Normal Android security boundary; user apps and readable system APKs export normally without root. |
| `INSTALL_FAILED_USER_RESTRICTED` on Xiaomi | MIUI/HyperOS blocks ADB install by default. | Enable **Install via USB** in Developer Options on the phone. |
| `Interrupted` / `Uncertain` operation after cable disconnect | Connection dropped mid-mutation; AppDock intentionally never retries blindly. | Reconnect device, open **Recovery & History**, and click **Reconcile Journal with Device** to verify actual device state. |
| Blank window or OpenGL error on Windows Server / RDP | Virtual GPU lacks OpenGL 2.1+ ICD driver. | Install vendor GPU drivers or place Mesa3D software `opengl32.dll` next to `appdock.exe`. |

---

## 6. Known Issues & Limitations (v1.0.0)

1. **No Root / No `/data/data` Access:** AppDock intentionally does not use root and cannot back up private application data.
2. **Pure-Shell Metadata Mode:** App labels and Adaptive/VectorDrawable icons from an optional on-device DEX agent are deferred to v1.1; v1.0 displays authoritative `PackageId`, `dumpsys package` metadata (version, SDK, APK size, split count, installer, granted permissions), and bilingual catalog explanations.
3. **Pre-Install APK Signing Inspection:** AppDock validates ZIP header consistency, Zip-Slip, ZIP-bomb bounds, duplicate splits, and binary `AndroidManifest.xml` on the host; full APK Signature Scheme v2/v3 certificate verification is delegated to Android's `PackageManager` at commit time.
4. **Upstream External Feed Signatures:** Upstream UAD-NG (`uad_lists.json`) does not publish Ed25519 signatures; AppDock verifies HTTPS TLS + 8 MiB limit + strict schema and uses local SHA-256 solely for cache tamper detection (not as upstream source authenticity proof).
5. **Multi-OEM Real-Device Lab Coverage:** Read-only hardware testing has been completed on OPPO Reno6 5G (ColorOS / Android 13); physical-device mutation testing across Samsung One UI, Xiaomi MIUI/HyperOS, Pixel/AOSP, and Work Profile MDM remains tracked in [REAL_DEVICE_MUTATION_TEST_PLAN.md](REAL_DEVICE_MUTATION_TEST_PLAN.md).
