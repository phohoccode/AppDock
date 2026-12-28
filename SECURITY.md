# Security Policy

## Scope

AppDock operates **local-first & offline** and interacts with Android devices strictly through the local Android Debug Bridge (`adb`) protocol without requiring device root.

Security-sensitive boundaries in AppDock include:
1. **ADB Shell Injection Prevention**: All package names must be validated via `PackageId` before constructing any device shell command; untrusted device strings must never be interpolated unsafely into shell commands.
2. **Device & User Target Binding**: All operations must bind to verified `(physical_serial, transport_serial, user_id)` rather than ambient ADB defaults or hardcoded user `0`.
3. **Untrusted Input Limits**: Strict bounds on payload size, timeouts, memory allocation, and archive path traversal (zip-slip) when reading ADB streams, APKs, ZIPs, or JSON catalogs.
4. **ADB Server Non-Interference**: AppDock never terminates or restarts an existing host ADB server owned by another tool.
5. **No Hidden Network Calls**: AppDock makes zero background network connections without explicit user action.

## Reporting a Vulnerability

If you discover a security issue (such as shell command injection, safety blocklist bypass, zip-slip vulnerability, or unauthorized device target execution):

1. **Do not** open a public issue with exploit details.
2. Report privately via GitHub Security Advisories on the AppDock repository, including:
   - Affected crate/module and version/commit.
   - Minimal reproduction steps (preferably with a Mock ADB test case).
   - Potential impact on device integrity or host security.

We aim to acknowledge reports within 72 hours and provide a fix or mitigation guidance promptly.
