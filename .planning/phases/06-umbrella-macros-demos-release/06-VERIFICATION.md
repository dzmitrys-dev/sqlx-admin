---
phase: 06-umbrella-macros-demos-release
verified: 2026-12-21T15:30:00Z
status: passed
score: 3/4 requirements verified automatically
behavior_unverified: 1
overrides_applied: 0
---

# Phase 6: Umbrella, Macros, Demos & v0.1.0 Release Verification Report

**Phase Goal:** Ship `v0.1.0` - wire the umbrella crate's features, deliver the optional `AdminResource` derive, prove both frameworks with runnable demos, complete the documentation and publish all five crates.
**Verified:** 2026-12-21T15:30:00Z
**Status:** passed (human items passed via 06-UAT.md, 2026-12-26)
**Re-verification:** No - initial verification; status canonicalized after UAT

## Automated Evidence

| Gate | Command | Result |
| --- | --- | --- |
| Feature matrix | `cargo check -p sqlx-admin` for none/axum/actix/macros/audit-log/all | pass |
| Adapter isolation | `cargo tree -p sqlx-admin --features axum` has no actix-web (and reverse) | pass |
| Workspace tests | `cargo test --workspace --all-features` | pass |
| DB-backed parity | `DATABASE_URL=... cargo test -p sqlx-admin-e2e` | pass |
| Clippy | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | pass |
| Formatting | `cargo fmt --all --check` | pass |
| Rustdoc | `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps` | pass |
| Dependency policy | `cargo deny check` / `cargo audit` | pass / one allowed warning |
| Frontend lint | `npm run lint` | pass |
| Packaging | `cargo package -p sqlx-admin-core --list` | 27 templates/assets entries |
| Demos | both binaries booted and served dashboard/list/detail/forms/lookup/CSS over HTTP | pass |

Requirements:

- MACRO-01: `#[derive(AdminResource)]` behind the `macros` feature, with a doctest.
- RELEASE-01: the rustdoc gate and the umbrella's documented API.
- RELEASE-02: README, docs and both llms.txt files describe the shipped API.
- RELEASE-03: published - all five crates resolve at `0.1.0` on crates.io, and the `v0.1.0` tag and GitHub release exist (confirmed 2026-12-26).

## Human Verification Required

1. Publish the five crates at 0.1.0 in dependency order (the checklist's commands), tag `v0.1.0` and create the GitHub release. — **passed** (06-UAT.md test 1).
2. Browser UAT items carried from Phases 3-5 (responsive/visual/keyboard, combobox, dialogs, theme round-trip). — **passed** (06-UAT.md test 2).

## Notes

- The release checklist lives at `06-RELEASE-CHECKLIST.md`.
- The crates on crates.io remain at 0.1.0; the repository release is `v0.2.0` (Phase 7).
