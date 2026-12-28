# Contributing to AppDock

Thank you for your interest in contributing to **AppDock**!

## Code of Conduct

Participation in this repository is governed by our [Code of Conduct](CODE_OF_CONDUCT.md).

---

## Mandatory Licensing & Clean-Room Policy

AppDock source code is dual-licensed under **`MIT OR Apache-2.0`** ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)). The bundled baseline catalog (`catalog/`) is licensed under **`Apache-2.0`** ([catalog/LICENSE](catalog/LICENSE)).

1. **No Copyleft Source or Data Copying:**
   - Do **not** copy source code from GPL-3.0 or LGPL-3.0 projects (including UAD, UAD-NG, or Canta).
   - Do **not** copy package lists, descriptions, or JSON entries from `uad_lists.json` (`GPL-3.0`) into AppDock's repository or `catalog/`.
2. **Dependency License Enforcement:**
   - Every added or updated crate must pass `cargo deny check` (`deny.toml`).
   - Avoid unnecessary dependencies or abstractions outside the task scope.
3. **Safety-First Engineering:**
   - All package mutations must go strictly through `SafetyEngine`, `DryRunPlanner`, and sealed `ValidatedExecutionPlan`.
   - Expert Mode must **never** bypass the Hard Blocklist or Dynamic Protections.
   - `unsafe` code is forbidden workspace-wide (`unsafe_code = "forbid"`).
   - Production code must avoid `.unwrap()`, `panic!()`, `todo!()`, `unimplemented!()`, and `dbg!()` (enforced by workspace Clippy lints in `Cargo.toml`).

---

## Development Setup

### Prerequisites
- Rust `1.89+` (`rustup` uses [rust-toolchain.toml](rust-toolchain.toml) with `rustfmt` and `clippy`).
- [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) for license and RustSec advisory audits.
- [Android SDK Platform Tools (`adb`)](https://developer.android.com/tools/releases/platform-tools) for optional live-device testing (not required for the 72 automated unit & Mock ADB TCP tests).

### Workspace Map
- `crates/appdock-adb` — Pure-Rust ADB smart-socket client, `shell,v2`, `sync`, Wireless mDNS.
- `crates/appdock-android` — Read-only device fingerprinting, multi-user discovery, package scanner.
- `crates/appdock-store` — SQLite WAL (`synchronous=FULL`) migrations, journal, snapshots, LRU icon cache.
- `crates/appdock-safety` — Hard Blocklist, live Dynamic Protection probes, sealed `ValidatedExecutionPlan`.
- `crates/appdock-classify` — 6-tier offline classifier, clean-room catalog, isolated external UAD-NG updater.
- `crates/appdock-core` — `DryRunPlanner`, `BatchExecutor`, `SnapshotEngine`, `RecoveryEngine`, APK install/export, Profiles.
- `crates/appdock-gui` — Native desktop GUI (`eframe` + `egui` + `glow`, Lucide icons, Hybrid APK icons).
- `crates/appdock-cli` — Standalone CLI sharing 100% of `appdock-core` and `SafetyEngine`.

---

## Local Verification Checklist

Before opening a Pull Request, run the exact checks enforced by CI ([.github/workflows/ci.yml](.github/workflows/ci.yml)):

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets --locked
cargo deny check
```

If you changed dependencies, update `Cargo.lock` intentionally and verify `THIRD-PARTY-NOTICES.md` if any embedded asset, font, or adapted code was added.

---

## Branching, Commits & Pull Requests

1. Branch from `main` using a descriptive name (e.g., `fix/apk-export-path`, `feat/profile-filter`, `docs/cli-examples`).
2. Keep commits and PRs focused on a single concern.
3. Add unit tests or stateful Mock ADB TCP integration tests for protocol, parser, safety, classification, or storage changes.
4. For GUI changes, include before/after screenshots (ensure no personal profile names, device serials, or Wi-Fi pairing codes appear in public screenshots).
5. Never claim real-device compatibility or benchmark improvements without reproducible measurements.

---

## Reporting Bugs & Requesting Features

- **Bugs:** Open an issue using the [Bug Report template](.github/ISSUE_TEMPLATE/bug_report.yml).
- **Features:** Open an issue using the [Feature Request template](.github/ISSUE_TEMPLATE/feature_request.yml).
- **Security Vulnerabilities:** Do **not** open a public issue; see [SECURITY.md](SECURITY.md).
