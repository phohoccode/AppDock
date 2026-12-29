# AppDock CLI Reference (`appdock-cli`)

`appdock-cli` is the standalone command-line interface for AppDock. It shares 100% of `appdock-core`, `appdock-safety`, `appdock-classify`, `appdock-store`, `appdock-android`, and `appdock-adb` with the desktop GUI.

Every package state mutation flows strictly through `DryRunPlanner` → `SafetyEngine` → sealed `ValidatedExecutionPlan` → `BatchExecutor` with SQLite WAL journaling and post-verification.

---

## Global Options

These flags can be passed before or after any subcommand:

| Option | Description |
| :--- | :--- |
| `--adb-addr <HOST:PORT>` | Override ADB server address (default: `127.0.0.1:5037`, or `127.0.0.1:$ANDROID_ADB_SERVER_PORT`). |
| `--catalogs-dir <PATH>` | Override the isolated catalogs root directory. |
| `--db-path <PATH>` | Override the SQLite WAL database file path. |
| `-h`, `--help` | Print help information. |
| `-V`, `--version` | Print the CLI version. |

### Environment Variables

| Variable | Effect |
| :--- | :--- |
| `ANDROID_ADB_SERVER_PORT` | Overrides the default local ADB port (`5037`) when `--adb-addr` is omitted. |
| `RUST_LOG` | Controls log verbosity (`warn` by default, e.g., `RUST_LOG=info` or `RUST_LOG=debug`). |

### Exit Codes

- `0`: Command completed successfully.
- `1`: Validation, connection, safety rejection, or execution error (printed to `stderr` prefixed with `error:`).

---

## Commands

### `devices`

List connected USB and Wireless Android devices, deduplicated by hardware `ro.serialno`.

```bash
appdock-cli devices [--json]
```

### `scan`

Read-only scan of packages for a target device and Android user/profile.

```bash
appdock-cli scan [--serial <SERIAL>] [--user <USER_ID>] [--json]
```

### `classify`

Read-only 6-tier offline classification and coverage summary for a target device and user.

```bash
appdock-cli classify [--serial <SERIAL>] [--user <USER_ID>] [--json]
```

### `snapshot`

Capture a **Package State Snapshot** (`Enabled`, `Disabled`, `UninstalledForUser` states only — **not** an application data backup).

```bash
appdock-cli snapshot [--serial <SERIAL>] [--user <USER_ID>] [--label <LABEL>]
```

### `plan`

Zero-mutation **Dry-Run** preview validated by `SafetyEngine`. Shows effective actions, reversibility, warnings, and blocked packages without modifying the device.

```bash
appdock-cli plan [--serial <SERIAL>] [--user <USER_ID>] \
  --action <disable|enable|uninstall|uninstall-keep-data|restore|reset-updates> \
  [--expert] [--no-downgrade-system] \
  <PACKAGE>...
```

### `apply`

Execute a Safety-Engine-validated operation. Requires `--confirm` and applicable safety acknowledgment flags. Expert Mode **never** bypasses the Hard Blocklist or live Dynamic Protections.

```bash
appdock-cli apply [--serial <SERIAL>] [--user <USER_ID>] \
  --action <disable|enable|uninstall|uninstall-keep-data|restore|reset-updates> \
  --confirm \
  [--expert] [--ack-expert] [--ack-user-data-loss] [--ack-system-uninstall] \
  [--no-snapshot] \
  <PACKAGE>...
```

| Flag | When Required / Purpose |
| :--- | :--- |
| `--confirm` | Mandatory explicit execution gate (without it, `apply` refuses to mutate). |
| `--expert` + `--ack-expert` | Enables Expert Mode and acknowledges Expert Mode execution. |
| `--ack-user-data-loss` | Required when uninstalling User Apps (confirms irreversible loss of `/data/data`). |
| `--ack-system-uninstall` | Required when directly uninstalling system packages instead of disabling them. |
| `--no-snapshot` | Skips the automatic pre-operation Package State Snapshot (not recommended). |

### `reconcile`

Reconcile interrupted or `Uncertain` WAL journal items against live device package state.

```bash
appdock-cli reconcile [--serial <SERIAL>]
```

### `install`

Install a single `.apk`, multiple split `.apk` files, or a `.apks`/`.xapk`/`.apkm` bundle for a target Android user.

```bash
appdock-cli install [--serial <SERIAL>] [--user <USER_ID>] \
  [--allow-downgrade] [--grant-permissions] \
  <FILE>...
```

### `export`

Read-only export of installed APK / Split APK files from the device (**install binaries only — excludes `/data/data` app data**).

```bash
appdock-cli export [--serial <SERIAL>] [--user <USER_ID>] \
  --out <DIR> [--format <auto|apks|dir>] \
  <PACKAGE>
```

| `--format` Value | Output |
| :--- | :--- |
| `auto` *(default)* | Single `.apk` for single-APK apps, or `.apks` bundle for split-APK apps. |
| `apks` | Always writes a `.apks` archive bundle. |
| `dir` | Writes individual `.apk` split files plus `manifest.json` with SHA-256 digests. |

### `catalog`

Manage bundled clean-room (`Apache-2.0`) and optional isolated external UAD-NG (`GPL-3.0`) classification catalogs. Performs **zero** device mutations.

```bash
appdock-cli catalog list [--json]
appdock-cli catalog import-uad <PATH_TO_UAD_LISTS_JSON> --ack-gpl
appdock-cli catalog download-uad [--url <URL>] --consent-gpl
appdock-cli catalog enable-external
appdock-cli catalog disable-external
appdock-cli catalog rollback-external
appdock-cli catalog remove-external
```

---

## Safe Workflow Example

```bash
# 1. Confirm connected device & physical serial
appdock-cli devices

# 2. Preview disabling a recommended OEM bloatware package (zero changes)
appdock-cli plan --user 0 --action disable com.facebook.system

# 3. Execute safely (captures an automatic pre-operation Package State Snapshot)
appdock-cli apply --user 0 --action disable --confirm com.facebook.system

# 4. Re-enable anytime if needed
appdock-cli apply --user 0 --action enable --confirm com.facebook.system
```
