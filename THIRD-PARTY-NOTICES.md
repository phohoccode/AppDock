# Third-Party Notices & Attributions

AppDock is dual-licensed under `MIT OR Apache-2.0`.
Clean-room AppDock debloat catalog rules (`catalog/`, Phase 3+) are licensed under `Apache-2.0`.

## Selectively Adapted Source Code

### iDock (`https://github.com/phohoccode/iDock`)
- **License**: `MIT OR Apache-2.0`
- **Copyright**: `Copyright (c) 2026 iDock Contributors` / `Copyright (c) phohoccode`
- **What was selectively adapted (not linked as a path or runtime dependency)**:
  - `crates/appdock-adb/src/client.rs` & `crates/appdock-adb/src/discovery.rs`: Selected smart-socket framing (`send_command`, `read_adb_status`, `read_adb_length_prefixed`), `parse_devices_l`, `discover_adb_binary`, `start_local_adb_server` (`CREATE_NO_WINDOW`), and non-interference server policy adapted from `iDock`'s `crates/idock-android/src/adb.rs`, and extended with `host:track-devices-l`, `host:features`, `shell,v2`, streaming `sync:SEND`/`RECV`, `sync:STA2`, per-command timeouts, and cancellation.
  - `crates/appdock-adb/src/wireless.rs`: Selected mDNS Wireless Debugging discovery (`_adb-tls-connect._tcp.local.`, `_adb-tls-pairing._tcp.local.`) and explicit user-initiated `pair`/`enable_tcpip` separation adapted from `iDock`'s `crates/idock-android/src/wireless.rs`.
  - `crates/appdock-android/src/device.rs`: Single-round-trip `getprop` probing pattern and `physical_serial` vs `transport_serial` separation adapted from `iDock`'s `crates/idock-android/src/device.rs`.
  - `crates/appdock-store/src/fs.rs`: CWD-independent Unicode-safe platform path resolution and Windows-safe `atomic_write_file` adapted from `iDock`'s `crates/idock-core/src/platform_paths.rs`.

## Embedded Icon & Fallback Fonts

- **Lucide Icons (`lucide-icons`, `https://lucide.dev`)**: `ISC` / `MIT` license (`Copyright (c) for portions of Lucide are held by Cole Bemis 2013-2022 as part of Feather (MIT). All other copyright (c) for Lucide are held by Lucide Contributors 2022.`). Embedded as a vector glyph font for desktop UI icons.
- The desktop GUI (`appdock-gui`) loads the host OS Unicode system font at runtime (e.g., Segoe UI Regular & Semibold on Windows) and retains `egui` / `epaint_default_fonts` fallback fonts:
  - **Hack** monospace font (`MIT` / `Bitstream Vera`)
  - **Ubuntu-Light** proportional font (`Ubuntu-font-1.0`, Canonical Ltd.)
  - **Emoji / icon fallback fonts** (`OFL-1.1` / `Apache-2.0`)

## Zero Copyleft Code or Data Bundled

AppDock does **not** incorporate source code or bundled data files from GPL-3.0 or LGPL-3.0 projects (including `Universal-Debloater-Alliance/universal-android-debloater-next-generation`, `0x192/universal-android-debloater`, or `samolego/Canta`). Users may optionally import their own external UAD-NG `uad_lists.json` file at runtime after acknowledging the upstream GPL-3.0 notice. All third-party crate dependencies are verified automatically via `cargo-deny` (`deny.toml`).
