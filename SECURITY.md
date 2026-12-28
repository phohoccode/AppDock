# Security Policy

## Supported Versions

AppDock is currently in pre-release development on the `main` branch (`Cargo.toml` workspace version `1.0.0`, no published release tags yet). Security fixes are applied directly to `main`.

| Branch / Version | Supported |
| :--- | :---: |
| `main` (current development) | Yes |
| Earlier commits | No |

---

## Security & Privacy Boundaries

AppDock is designed as a **local-first, offline-first** desktop and CLI tool interacting with non-rooted Android devices strictly over Android Debug Bridge (`adb`).

Key security invariants enforced in code:

1. **ADB Shell Injection Prevention:** All package identifiers are validated by `PackageId` and remote paths are validated against strict allowlists before building shell or sync commands.
2. **Device & User Target Binding:** Every package mutation binds to verified `(physical_serial, transport_serial, session_generation, user_id)` and revalidates live state immediately before execution (TOCTOU protection).
3. **Immutable Safety Gates:** Neither the GUI nor CLI can bypass `SafetyEngine`, the Hard Blocklist, or fail-closed live Dynamic Protection probes (Launcher, IME, WebView, MDM Device/Profile Owner), including in Expert Mode.
4. **Untrusted Input Limits:** Bounded memory, payload sizes, timeouts, ZIP local/central header consistency, Zip-Slip path traversal checks, and ZIP-bomb ratio defenses apply to ADB streams, APKs, profiles, and JSON catalogs.
5. **ADB Server Non-Interference:** AppDock never kills or restarts an existing host ADB server.
6. **Network Exposure & Zero Telemetry:**
   - AppDock collects **no telemetry, analytics, or crash reports** and makes zero background network connections.
   - Local ADB traffic stays on loopback (`127.0.0.1:5037` or `ANDROID_ADB_SERVER_PORT`). Wireless ADB connections are strictly user-initiated on the local network; users should disable Android **Wireless debugging** on untrusted networks.
   - The only optional outbound HTTPS request is downloading the community UAD-NG catalog (`uad_lists.json`) over TLS (`rustls` + `webpki-roots`), triggered exclusively after explicit user consent.
7. **Sensitive Data Handling:** Do not share device pairing codes, personal Android profile names, or private APK binaries when reporting issues.

---

## Reporting a Vulnerability

If you discover a security vulnerability (such as shell command injection, Safety Engine bypass, Zip-Slip/path traversal, or unintended target execution):

1. **Do not** open a public GitHub issue with exploit details.
2. Report it privately using **GitHub Security Advisories** (`Security → Advisories → Report a vulnerability`) on the [AppDock repository](https://github.com/phohoccode/AppDock/security/advisories).
3. Please include:
   - Affected crate/module and commit hash.
   - Minimal reproduction steps (a Mock ADB test case is ideal).
   - Potential impact on the Android device or host OS.

Maintainers will review reports and coordinate a fix and responsible disclosure.
