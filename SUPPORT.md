# Support & Getting Help

Need help installing, connecting a device, or troubleshooting **AppDock**? Start here:

## 1. Check the Documentation First

- [User Guide & Troubleshooting](docs/USER_GUIDE.md) — covers ADB setup, OPPO/Xiaomi OEM quirks, safety warnings, recovery limitations, and common errors.
- [CLI Reference](docs/CLI_REFERENCE.md) — complete guide to `appdock-cli` commands, flags, and exit codes.
- [Safety & Recovery Design](docs/SAFETY_AND_RECOVERY.md) — explains Hard Blocklists, fail-closed Dynamic Protections, WAL journaling, and Snapshot scope.

## 2. Opening a GitHub Issue

If your question or issue is not covered in the docs:

- **Bug Reports:** Use the [Bug Report form](https://github.com/phohoccode/AppDock/issues/new?template=bug_report.yml) and include your OS, Android version/OEM, connection method (USB or Wi-Fi), and steps to reproduce.
- **Feature Requests:** Use the [Feature Request form](https://github.com/phohoccode/AppDock/issues/new?template=feature_request.yml).
- **Security Vulnerabilities:** Do **not** post publicly — follow [SECURITY.md](SECURITY.md).

## 3. Privacy Reminder Before Posting

Before attaching logs or screenshots to a public issue, please remove:
- Wireless Debugging pairing codes and local IP addresses.
- Personal device serial numbers (`ro.serialno`) or personal Android profile names.
- Private or commercial APK files.
