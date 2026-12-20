---
phase: 01-workspace-foundation-core-contract
plan: 02
subsystem: infra
tags: [rust, cargo-workspace, docsrs-metadata, cargo-deny, github-actions, framework-separation]

# Dependency graph
requires: []
provides:
  - "docs.rs metadata ([package.metadata.docs.rs] all-features = true) on the sqlx-admin, -axum, -actix and -macros manifests"
  - "deny.toml [bans].skip with a documented { crate = \"hashbrown\" } entry for sqlx's internal duplicate"
  - "quality.yml 'Framework separation' step: guarded cargo tree -p sqlx-admin-core -e normal,dev check that fails if axum or actix-web appears"
affects: ["01-05", "Phase 2 adapters (http 0.2 duplicate skip)"]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "CORE-03 enforced in CI over normal AND dev edges, not just normal dependencies"
    - "Dependency-policy duplicates are skipped per crate with a rationale comment; multiple-versions itself stays deny"

key-files:
  created: []
  modified:
    - crates/sqlx-admin/Cargo.toml
    - crates/sqlx-admin-axum/Cargo.toml
    - crates/sqlx-admin-actix/Cargo.toml
    - crates/sqlx-admin-macros/Cargo.toml
    - deny.toml
    - .github/workflows/quality.yml

key-decisions:
  - "hashbrown skip is targeted ({ crate = \"hashbrown\" }) with a comment; multiple-versions = \"deny\" is untouched"
  - "Framework-separation step uses the plan's inline form (out=$(cargo tree ...); ! grep -Eq ...) so the exact command stays greppable in the workflow"
  - "No http skip added now - it belongs to Phase 2 when actix-http's http 0.2 arrives (RESEARCH Pitfall 3)"

# Actuals (#2632) - same estimateTokens scale (chars/4) as the plan estimate.
# 2333 diff characters over the six hand-edited files.
actuals:
  tokens: 583
  tasks: 2
  commits: 2
plan_head_before: 7e4c79ec02e986e39bb2a87d6a4e3eef6618ddb1
plan_head_after: 0e12c3db6f824c2abe63351be02feefb2e24dff7

requirements-completed: [SETUP-02, SETUP-03, CORE-03]

coverage:
  - id: D1
    description: "All four remaining crate manifests declare [package.metadata.docs.rs] all-features = true and pass taplo lint"
    requirement: SETUP-02
    verification:
      - kind: other
        ref: "grep -l '[package.metadata.docs.rs]' crates/sqlx-admin/Cargo.toml crates/sqlx-admin-axum/Cargo.toml crates/sqlx-admin-actix/Cargo.toml crates/sqlx-admin-macros/Cargo.toml | wc -l -> 4"
        status: pass
      - kind: other
        ref: "npx --no-install taplo lint <four manifests> -> exit 0"
        status: pass
    human_judgment: false
  - id: D2
    description: "deny.toml carries a documented hashbrown skip while multiple-versions stays deny"
    requirement: SETUP-03
    verification:
      - kind: other
        ref: "grep -c 'crate = \"hashbrown\"' deny.toml -> 1; grep -n 'multiple-versions = \"deny\"' deny.toml -> present"
        status: pass
      - kind: other
        ref: "npx --no-install taplo lint deny.toml -> exit 0"
        status: pass
    human_judgment: true
    rationale: "cargo-deny is not installed locally; the real deny verdict runs in CI's rust-policy job, so only the skip shape (grep/taplo) is proven here."
  - id: D3
    description: "quality.yml has a guarded framework-separation step over normal+dev edges, and the check passes on the current tree"
    requirement: CORE-03
    verification:
      - kind: other
        ref: "out=$(cargo tree -p sqlx-admin-core -e normal,dev) && ! grep -Eq ' (axum|actix-web) v[0-9]' <<<\"$out\" -> exit 0"
        status: pass
      - kind: other
        ref: "grep -c 'Framework separation' .github/workflows/quality.yml -> 1; grep -c 'cargo tree -p sqlx-admin-core -e normal,dev' .github/workflows/quality.yml -> 1"
        status: pass
    human_judgment: false

# Metrics
duration: 1 min
completed: 2026-12-20
status: complete
---

# Phase 1 Plan 2: Workspace Plumbing - docs.rs Metadata, Deny Policy and CORE-03 CI Gate Summary

**All five crate manifests now carry docs.rs all-features metadata, `cargo deny` has a documented hashbrown skip for sqlx's internal duplicate, and CI proves framework separation over normal and dev edges.**

## Performance

- **Duration:** 1 min
- **Started:** 2026-12-20T09:12:41Z
- **Completed:** 2026-12-20T09:14:09Z
- **Tasks:** 2
- **Files modified:** 6

## Accomplishments

- `[package.metadata.docs.rs] all-features = true` added to `sqlx-admin`, `sqlx-admin-axum`, `sqlx-admin-actix` and `sqlx-admin-macros` (core already had it in plan 01-01), completing SETUP-02's docs.rs half for the next publish.
- `deny.toml` `[bans].skip` now documents `{ crate = "hashbrown" }` with the sqlx hashlink/indexmap rationale while `multiple-versions = "deny"` stays intact.
- `quality.yml` gained a guarded "Framework separation" step that runs `cargo tree -p sqlx-admin-core -e normal,dev` and fails if `axum` or `actix-web` appears - the automated CORE-03 proof, dev-dependencies included.
- Verified: the framework-separation command exits 0 on the current tree, `cargo build/test --workspace --all-features` pass, and `taplo fmt --check`/`lint` are clean.

## Task Commits

Each task was committed atomically:

1. **Task 1: Add docs.rs metadata to the four remaining crate manifests** - `dccd9d2` (chore)
2. **Task 2: Deny-policy hashbrown skip and framework-separation CI gate** - `0e12c3d` (chore)

**Plan metadata:** `docs(01-02): complete workspace plumbing plan` (commit follows this SUMMARY)

## Files Created/Modified

- `crates/sqlx-admin/Cargo.toml` - docs.rs metadata for the umbrella crate
- `crates/sqlx-admin-axum/Cargo.toml` - docs.rs metadata for the Axum adapter
- `crates/sqlx-admin-actix/Cargo.toml` - docs.rs metadata for the Actix-web adapter
- `crates/sqlx-admin-macros/Cargo.toml` - docs.rs metadata for the derive crate
- `deny.toml` - documented hashbrown skip in `[bans]`
- `.github/workflows/quality.yml` - "Framework separation" step in the `rust` job

## Decisions Made

- Kept the deny policy strict: only a targeted per-crate skip, never a downgrade of `multiple-versions`.
- Used the plan's inline shell form for the CI step so the exact `cargo tree -p sqlx-admin-core -e normal,dev` invocation is greppable (acceptance criterion).
- Deferred the `http` 0.2 skip to Phase 2, when actix-http enters the graph.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

- `cargo-deny` and `yamllint` are not installed locally, so `cargo deny check` and the YAML lint could not run here; CI's `rust-policy` and `docs-config` jobs cover them. The workflow YAML was parsed with PyYAML as a local sanity check.
- The protected-branch probe reports `main` as protected, while this project sets `git.branching_strategy: "none"` (same note as plan 01-01). Commits were made on `main` as dispatched in sequential mode.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Workspace plumbing for Phase 1 is complete; plans 01-03/01-04/01-05 build on the core module tree.
- Phase 2 must add a `{ crate = "http" }` deny skip (with rationale) when the Actix adapter pulls http 0.2.

---
*Phase: 01-workspace-foundation-core-contract*
*Completed: 2026-12-20*

## Self-Check: PASSED
