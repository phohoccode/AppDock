## Summary

<!-- Briefly describe what this Pull Request changes and why. -->

## Related Issues

<!-- e.g., Fixes #123 -->

## Type of Change

- [ ] Bug fix
- [ ] New feature
- [ ] UI / UX improvement
- [ ] Documentation update
- [ ] Refactoring / Maintenance

## Verification & Safety Checklist

- [ ] `cargo fmt --all -- --check` passes
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes
- [ ] `cargo test --workspace --all-targets --locked` passes
- [ ] `cargo deny check` passes (`MIT OR Apache-2.0` dependency compatibility)
- [ ] **Clean-room compliance:** No GPL/LGPL source code or `uad_lists.json` data copied into the repo
- [ ] **Safety invariants:** Any package mutation routes strictly through `SafetyEngine` & `ValidatedExecutionPlan` (no Hard Blocklist / Dynamic Protection bypass)
- [ ] Documentation / `CHANGELOG.md` updated if user-facing behavior changed
- [ ] Screenshots attached for GUI changes (sanitized: no personal serials, profile names, or pairing codes)
