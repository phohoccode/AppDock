# Contributing to AppDock

Thank you for your interest in contributing to **AppDock**!

## License & Clean-Room Policy (Mandatory)

AppDock source code is dual-licensed under `MIT OR Apache-2.0`. Clean-room catalog rules (`catalog/`) are licensed under `Apache-2.0`.

1. **No Copyleft Code or Data Copying**:
   - Do **not** copy source code from GPL-3.0 or LGPL-3.0 repositories (including UAD, UAD-NG, or Canta).
   - Do **not** copy package descriptions, lists, or JSON entries from `uad_lists.json` (GPL-3.0) into AppDock's repository or `catalog/`.
2. **Dependency Hygiene**:
   - Every new crate dependency must pass `cargo deny check` (`deny.toml`).
   - Avoid unnecessary dependencies or abstractions outside the current phase's scope.
3. **Safety-First Engineering**:
   - All package mutation features (Phase 2+) must pass through `SafetyEngine` and `ValidatedExecutionPlan`.
   - `unsafe` code is forbidden (`unsafe_code = "forbid"`).
   - Production code must avoid `.unwrap()`, `panic!()`, `todo!()`, and `dbg!()`.

## Development Workflow

Before opening a Pull Request, ensure all checks pass locally:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

## Commit & PR Guidelines

- Keep PRs focused on a single phase or component.
- Include unit tests and Mock ADB TCP tests for any protocol, parser, safety, or storage change.
- Never claim real-device compatibility or performance numbers without reproducible test evidence.
