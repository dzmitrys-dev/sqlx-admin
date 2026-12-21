---
phase: 06-umbrella-macros-demos-release
plan: 01
subsystem: api
tags: [umbrella, features, re-exports, facade]

requires:
  - phase: 05-security-guardrails-audit
    provides: The complete engine
provides:
  - The `sqlx-admin` facade with axum/actix/macros/audit-log features
  - Feature matrix compile proof and adapter isolation
affects: [06-02, 06-03]

actuals:
  tokens: 3500
  tasks: 1
  commits: 1

tech-stack:
  added: []
  patterns:
    - "The facade is a glob re-export of core plus feature-gated adapter traits"

key-files:
  created: []
  modified:
    - crates/sqlx-admin/Cargo.toml
    - crates/sqlx-admin/src/lib.rs
    - Cargo.lock

key-decisions:
  - "audit-log is a no-op feature because the audit trail always compiles in core; documented rather than pretending a gate exists."
  - "hmac/sha2 were aligned to the versions sqlx already resolves (0.13/0.11), removing duplicate majors instead of pinning older ones."

requirements-completed: [RELEASE-01]

coverage:
  - id: D1
    description: "Every feature combination compiles and one adapter never pulls the other framework"
    requirement: RELEASE-01
    verification:
      - kind: other
        ref: "cargo check -p sqlx-admin for none/axum/actix/macros/audit-log/all + cargo tree isolation checks"
        status: pass
    human_judgment: false

duration: 20 min
completed: 2026-12-21
status: complete
---

# Phase 6 Plan 1: Umbrella Facade Summary

**One crate exposes the engine, either adapter and the derive behind features - every combination compiles and the two frameworks never meet in one tree**

## Performance

- **Duration:** 20 min
- **Tasks:** 1
- **Files modified:** 3

## Evidence

- `cargo check -p sqlx-admin` passes with no features, `axum`, `actix`, `macros`, `audit-log` and all features.
- `cargo tree -p sqlx-admin --features axum` contains no `actix-web` (and the reverse).
- `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps` passes after fixing redundant doc links.
- `cargo deny check` reports bans/licenses/sources/advisories ok; `cargo audit` reports the one allowed dev-tool warning.

## Task Commit

1. **Task 1** - `3ee1aee` (feat, also carries the doc-link fixes), `3efdabb` (crypto version alignment)

**Plan metadata:** this SUMMARY commit (docs).

## Deviations

- hmac/sha2 moved from the SPEC's 0.12/0.10 to 0.13/0.11 to match sqlx's graph (fewer duplicate majors); the SPEC itself is untouched.

## Issues Encountered

- The umbrella crate triggers `multiple_crate_versions` across the combined graph; allowed with the same documented rationale as core, and `cargo deny` confirms the policy.

---
*Phase: 06-umbrella-macros-demos-release*
*Completed: 2026-12-21*
