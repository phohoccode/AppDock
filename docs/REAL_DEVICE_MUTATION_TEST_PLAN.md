# AppDock — Controlled Real-Device Mutation Test Plan

> **STATUS: AWAITING USER CONFIRMATION — DO NOT EXECUTE WITHOUT EXPLICIT APPROVAL**
>
> This test plan covers controlled end-to-end mutation verification on a real Android device using a **dedicated, throwaway test APK** (`com.appdock.testfixture` or an approved dummy user app containing zero personal data).
>
> **Strict Rule:** NEVER disable, uninstall, or modify any system application on the user's daily-driver **OPPO Reno6 5G** without explicit written confirmation and a dedicated test device or emulator for system-package tests.

---

## 1. Test Scope & Safety Preconditions

1. **Target Fixture (User App):** A self-built or user-approved throwaway test APK (`<= 5 MiB`, zero personal data, no account login, e.g., a minimal test APK or user-chosen disposable app).
2. **Pre-Test Safety Check:**
   - Record host `adb.exe` PID before starting (verify unchanged after).
   - Capture an initial **Package State Snapshot** (`appdock-cli snapshot --user 0 --label "Pre-Mutation Baseline"`).
   - Export **Emergency Recovery Scripts** (`.bat` and `.sh`) before any test begins.
   - Verify `Safety Shield: Dynamic Probes OK` (`all_mandatory_verified == true`).

---

## 2. Controlled User-App Mutation Sequence (Safe on Daily-Driver Device with User Approval)

| Step | Operation | Verification Criteria |
|---|---|---|
| **M-01** | **APK Install** (`appdock-cli install --user 0 test.apk`) | `pm install-create/write/commit` succeeds; `/data/local/tmp/appdock_stage_*` cleaned; WAL journal `Committed`; package appears in `scan`. |
| **M-02** | **Split APK Install** (if split fixture provided: `.apks` or multi-`.apk`) | All splits streamed via `sync:SEND`, committed atomically; `pm path` lists all splits. |
| **M-03** | **APK / Split Export** (`appdock-cli export --user 0 --out <dir> <pkg>`) | Pulled file(s) match SHA-256 of installed APK; `includes_app_data = false` reported. |
| **M-04** | **Package State Snapshot** (`appdock-cli snapshot`) | Snapshot records `<pkg>` as `User / Enabled`; UI explicitly states app data is NOT backed up. |
| **M-05** | **Dry Run Preview: Disable** (`appdock-cli plan --action disable <pkg>`) | Zero mutations on device; shows exact `pm disable-user --user 0 <pkg>` and `am force-stop --user 0 <pkg>`. |
| **M-06** | **Execute Disable + Post-Verification** (`appdock-cli apply --action disable --confirm <pkg>`) | WAL journal `Pending -> Executing -> Committed`; live state confirmed `Disabled`; GUI delta updates without full rescan. |
| **M-07** | **Execute Enable (Restore)** (`appdock-cli apply --action enable --confirm <pkg>`) | Live state confirmed `Enabled`; Undo Proposal / History reflects both steps cleanly. |
| **M-08** | **Mid-Operation Disconnect & Live Recovery** | Toggle Airplane mode / unplug USB right during a disable operation (or Wi-Fi disconnect) -> Batch halts cleanly, marks `Uncertain`/`Interrupted` with **0 blind retries** -> reconnect -> `appdock-cli reconcile` reconciles exact live device state. |
| **M-09** | **Uninstall User App (Irreversible Data-Loss Gate)** | Without `--ack-user-data-loss`, Safety Engine rejects; with `--ack-user-data-loss --confirm`, uninstalls `<pkg>`, post-check confirms `Absent`, Snapshot Diff lists `<pkg>` under `unrestorable_user_apps`. |
| **M-10** | **Reinstall from Exported APK** (`appdock-cli install <exported.apk>`) | Reinstalls cleanly from M-03 export; final uninstall cleans fixture so device returns to exact pre-test state. |

---

## 3. System Package Tests (`UninstallForUser` & `RestoreExisting`) — Dedicated Test Device / Emulator Only

> **STATUS: MANUAL VERIFICATION PENDING (Requires dedicated test device or Android Emulator — DO NOT run on daily-driver OPPO Reno6 5G unless explicitly approved for a non-critical package).**

| Step | Operation | Target Environment |
|---|---|---|
| **S-01** | Safe Mode automatic downgrade (`UninstallForUser` on enabled system bloat -> `Disable`) | Android Emulator (API 33/34) or spare OEM device |
| **S-02** | Expert Mode `UninstallForUser` (`pm uninstall --user 0`) -> `UninstalledForUser` + `cmd package install-existing --user 0` restore | Android Emulator (API 33/34) or spare OEM device |
| **S-03** | Multi-OEM matrix: Pixel/AOSP, Samsung One UI, Xiaomi MIUI/HyperOS, Work Profile (MDM) | Physical test lab devices |
