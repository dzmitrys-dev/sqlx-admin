---
phase: 06-umbrella-macros-demos-release
plan: 04
subsystem: docs
tags: [release, version-bump, packaging, docs.rs, checklist]

requires:
  - phase: 06-umbrella-macros-demos-release
    provides: Umbrella, derive and demos (06-01..06-03)
provides:
  - Workspace at 0.1.0 with pinned path dependencies
  - Packaging proof (templates/assets included) and docs.rs metadata on all five crates
  - The release documentation sync and the publication checklist
affects: []

actuals:
  tokens: 4200
  tasks: 2
  commits: 2

tech-stack:
  added: []
  patterns:
    - "Publication is the only remaining step, owned by a written checklist"

key-files:
  created:
    - .planning/phases/06-umbrella-macros-demos-release/06-RELEASE-CHECKLIST.md
  modified:
    - Cargo.toml
    - Cargo.lock
    - crates/*/Cargo.toml
    - examples/*/Cargo.toml
    - README.md
    - llms.txt
    - docs/llms.txt
    - docs/security.md
    - docs/development.md

key-decisions:
  - "The version bump to 0.1.0 happens now; only `cargo publish`, the tag and the GitHub release remain for the maintainer."
  - "The demo path dependencies carry the version too, so cargo-deny's wildcard rule stays satisfied."

requirements-completed: [RELEASE-02]

coverage:
  - id: D1
    description: "The workspace is 0.1.0, packages with its templates/assets and has docs.rs metadata on all five crates"
    requirement: RELEASE-02
    verification:
      - kind: other
        ref: "cargo package -p sqlx-admin-core --list (27 templates/assets lines); cargo deny check ok"
        status: pass
    human_judgment: false
  - id: D2
    description: "Publish all five crates at v0.1.0 in dependency order"
    requirement: RELEASE-03
    verification: []
    human_judgment: true
    rationale: "Publication needs the maintainer's crates.io token; the checklist records the exact commands."

duration: 20 min
completed: 2026-12-21
status: complete
---

# Phase 6 Plan 4: Release Preparation Summary

**The workspace is 0.1.0, every crate packages with its templates and assets, docs.rs metadata is present, and a written checklist owns the token-gated publication**

## Performance

- **Duration:** 20 min
- **Tasks:** 2
- **Files modified:** 14

## Evidence

- `cargo package -p sqlx-admin-core --list` lists 27 `templates/`+`assets/` entries.
- All five publishable crates carry `[package.metadata.docs.rs]`.
- `cargo deny check` is ok; `cargo audit` has the one allowed dev warning.
- README, both llms.txt files and the security/development pages describe the shipped API and never claim publication.

## Task Commits

1. **Task 1: the 0.1.0 bump** - `3f585b5` (chore)
2. **Task 2: release documentation** - `a393e26` (docs)

**Plan metadata:** this SUMMARY commit (docs).

## Deviations

- None.

## Issues Encountered

- `cargo deny` flagged the demos' unversioned path dependency; pinned to 0.1.0.

---
*Phase: 06-umbrella-macros-demos-release*
*Completed: 2026-12-21*
