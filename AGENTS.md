# AppDock — AI Coding Agent & Developer Workflow Rules

This repository is a 9-crate Rust workspace (`MIT OR Apache-2.0`) paired with a React + TypeScript + Tailwind CSS frontend (`ui/`), targeting fast local iteration, deterministic locked builds, and strict Android safety invariants.

- **Official Desktop Stack:** `appdock-desktop` (Tauri v2 thin Rust host) + `ui/` (React 19 + TypeScript + Tailwind CSS v4 + Zustand + Motion).
- **Legacy Desktop Crate:** `appdock-gui` (`eframe` + `egui` + `glow`) is retained only until formal retirement approval; do not add new features there.

---

## 1. Mandatory 5-Level Build & Verification Workflow

Always start at the lowest verification level required by the change and escalate only when appropriate:

| Level | When to use | Command | Notes |
|---|---|---|---|
| **Level 1 — Fast Check** | After any small edit or refactor | `cargo fc -p <crate>` (or `cargo fc`)<br>`npm --prefix ui run typecheck` | Never run `--release` for routine compilation checks. |
| **Level 2 — Logic Tests** | After modifying business logic or helpers | `cargo test --locked -p <crate> --lib`<br>`npm --prefix ui run test` | Fast unit-test feedback loop using optimized `dev` profile & `lld` (Rust) and Vitest (UI). |
| **Level 3 — Interactive UI / App Check** | When inspecting GUI behavior, layout, or end-to-end UX | `cargo dev-desktop` (or Vite HMR: `npm --prefix ui run dev` + `cargo dev-desktop-hmr`) | Launches `appdock-desktop` in `dev` profile; do not build `--release` just to test UI tweaks. |
| **Level 4 — Pre-Commit / Pre-PR Gate** | Before committing, pushing, or opening a PR | `cargo fmt --all -- --check`<br>`cargo verify-lint`<br>`cargo verify-test`<br>`cargo deny check`<br>`npm --prefix ui run typecheck && npm --prefix ui run test && npm --prefix ui run build` | Runs formatting, `clippy --all-targets -D warnings`, all workspace unit & integration tests, license/advisory audit, and React/TS verification. |
| **Level 5 — Release / Benchmark Gate** | Benchmarks, release milestones, or portable packaging only | `npm --prefix ui run build` then `cargo build-desktop-rel` | Full LTO + symbol-stripped release build (`appdock-desktop` + `appdock-cli`). |

---

## 2. Build Cache & Linker Hygiene (Hard Rules)

- **Do NOT run `cargo clean` casually.** Deleting `target/` destroys the incremental build cache and forces multi-minute full rebuilds. Only clean build outputs when disk space is genuinely constrained or explicitly requested by the user.
- **Do NOT mix commands with and without `--target`.** Mixing explicit `--target <triple>` and implicit host-target invocations splits Cargo's artifact cache and recompiles all dependencies from scratch.
- **Do NOT churn `RUSTFLAGS` or Cargo profiles.** Changing `RUSTFLAGS` or switching profiles repeatedly invalidates the entire dependency cache.
- **Dev linker (`x86_64-pc-windows-gnu`):** `crates/appdock-desktop/build.rs`, `crates/appdock-gui/build.rs`, and `crates/appdock-cli/build.rs` automatically select the sysroot-bundled `ld.lld.exe` for `dev`/`test` builds and retain standard GNU `ld` for `--release`. `crates/appdock-desktop/build.rs` also places `WebView2Loader.dll` beside the target binary. Set `USE_GNU_LD=1` if you need to force GNU `ld` during debugging.
- **Full debug symbols:** When using GDB/LLDB and full DWARF symbols are needed, use `cargo build --profile dev-full-debug -p <crate>` instead of editing `[profile.dev]` in `Cargo.toml`.
- **Keep dependencies minimal:** Prefer `default-features = false` with explicit feature lists, place test-only crates strictly under `[dev-dependencies]`, and never add dependencies or upgrade `Cargo.lock` speculatively.

---

## 3. Product & Safety Invariants (Non-Negotiable)

- **Repository isolation:** AppDock is fully standalone; never depend on or modify external repositories (such as `iDock`).
- **ADB Server Non-Interference:** Never kill or restart a running host ADB server.
- **Safety Engine gating:** Every package mutation must go through `appdock-safety` (`DryRunPlanner` -> sealed `ValidatedExecutionPlan`) and `appdock-core` (`BatchExecutor` + SQLite WAL journal). Never bypass Hard Blocklist or Dynamic Protections.
- **Real devices:** Never mutate packages on a real connected Android device without explicit user approval.
- **Licensing:** Keep the clean-room catalog strictly `Apache-2.0` and isolate optional external GPL-3.0 feeds (such as UAD-NG) behind explicit user consent.
