---
phase: 02-dual-framework-walking-skeleton
plan: 04
subsystem: documentation
tags: [docs, markdown, mount-api, adapters, parity]

# Dependency graph
requires:
  - phase: 02-dual-framework-walking-skeleton
    plan: 01
    provides: "AdminPanelAxumExt::into_axum_router(base_path) and the sqlx-admin-e2e harness"
  - phase: 02-dual-framework-walking-skeleton
    plan: 03
    provides: "The full 19-case parity matrix over four prefixes and the adapter LOC guards"
  - phase: 02-dual-framework-walking-skeleton
    plan: 05
    provides: "AdminPanelActixExt::into_actix_scope(base_path)"
provides:
  - "D-01 mount snippets in README.md, docs/getting-started.md and llms.txt"
  - "sqlx-admin-e2e documented in README.md and docs/architecture.md as an unpublished member"
  - "cargo test -p sqlx-admin-e2e in docs/development.md plus the dual-framework pointer to the e2e crate"
  - "Adapter READMEs without the placeholder line, naming the mount entry point"
affects: ["Phase 6 demos", "Phase 6 release documentation"]

# Actuals (#2632) - same estimateTokens scale (chars/4) as the plan estimate.
# 8112 diff characters over the seven committed files.
actuals:
  tokens: 2028
  tasks: 2
  commits: 2
plan_head_before: 548ede8b5db85532f0b13c18678699db61f0aef0
plan_head_after: e4f63e3467f966e8472029868eaa53788c19d6ab

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Mount snippets are copied from the shipped adapter API: the base path is an argument and the returned router/scope is already mounted"
    - "The e2e crate is documented as internal (unpublished) on every surface that lists crates - no page claims a published crate"

key-files:
  created: []
  modified:
    - README.md
    - docs/getting-started.md
    - docs/architecture.md
    - docs/development.md
    - llms.txt
    - crates/sqlx-admin-axum/README.md
    - crates/sqlx-admin-actix/README.md

key-decisions:
  - "docs/llms.txt was verified unchanged: no documentation page was added, so only the repository llms.txt needed the mount-API note (the PR checklist records 'not needed because ...')"
  - "The e2e crate is listed with status 'Internal (unpublished)' and the pre-release note stays - no page claims a published crate"
  - "The stale nested-router snippet is replaced everywhere with axum::Router::new().merge(admin.into_axum_router(\"/admin\")); the Actix snippet keeps its .service(admin.into_actix_scope(\"/admin\")) shape"

patterns-established:
  - "Documentation describes only what the code proves: the mount API, the e2e crate and the adapter boundary are taken from the shipped sources, never from SPEC.md's earlier zero-arg sketch"

requirements-completed: [ADAPT-01, ADAPT-02, ADAPT-04]

coverage:
  - id: D1
    description: "README, getting-started and llms.txt show the D-01 mount API (base path as an argument, already-mounted return value) and no longer contain the pre-D-01 nested-router snippet"
    requirement: ADAPT-04
    verification:
      - kind: other
        ref: "grep -c 'into_axum_router(\"/admin\")' README.md docs/getting-started.md llms.txt (>= 1 each) and grep -c '.nest(\"/admin\", admin.into_axum_router())' (== 0 each)"
        status: pass
    human_judgment: false
  - id: D2
    description: "The e2e crate is documented: a README Workspace row, an architecture Crates row, the parity command in development.md and the dual-framework pointer"
    requirement: ADAPT-03
    verification:
      - kind: other
        ref: "grep -c 'sqlx-admin-e2e' README.md docs/architecture.md and grep -c 'cargo test -p sqlx-admin-e2e' docs/development.md (>= 1 each)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Architecture documents the implemented adapter boundary: extension-trait mount APIs, strip_mount as the single prefix source and the nest_service/OriginalUri deviation"
    requirement: ADAPT-01
    verification:
      - kind: other
        ref: "grep -c 'strip_mount' docs/architecture.md (>= 1)"
        status: pass
    human_judgment: true
    rationale: "Whether the prose accurately describes the adapter boundary is a judgment call over architecture text; the automated checks only prove the terms are present."
  - id: D4
    description: "Both adapter READMEs are real: the placeholder line is gone and the first paragraph names the mount entry point"
    verification:
      - kind: other
        ref: "grep -c 'Pre-release placeholder' crates/sqlx-admin-{axum,actix}/README.md (== 0), grep -c 'into_axum_router' / 'into_actix_scope' (>= 1)"
        status: pass
    human_judgment: false

# Metrics
duration: 2 min
completed: 2026-12-20
status: complete
---

# Phase 2 Plan 4: Documentation Sync Summary

**Every documentation surface now shows the shipped D-01 mount API - `into_axum_router("/admin")` returns an already-mounted router - documents the unpublished `sqlx-admin-e2e` parity suite and its command, and the adapter READMEs no longer call themselves placeholders.**

## Performance

- **Duration:** 2 min
- **Started:** 2026-12-20T19:26:14Z
- **Completed:** 2026-12-20T19:28:20Z
- **Tasks:** 2
- **Files modified:** 7

## Accomplishments

- `README.md`: the Axum quickstart is now `axum::Router::new().merge(admin.into_axum_router("/admin"))` (the Actix block keeps `.service(admin.into_actix_scope("/admin"))`), and the Workspace table gained the `sqlx-admin-e2e` row with status "Internal (unpublished)". The pre-release note is untouched.
- `docs/getting-started.md`: the same Axum snippet fix in "3a. Mount in Axum 0.8", and the "panel discovers its own base path" sentence is replaced by the D-03 truth: the mount prefix is whatever you pass to the mount call, the adapter writes it into the panel, and links and redirects are rendered from that single value.
- `llms.txt`: the public-API note now shows `into_axum_router("/admin")` / `into_actix_scope("/admin")` and states that the returned router/scope already carries the mount prefix.
- `docs/architecture.md`: a `sqlx-admin-e2e` row in the Crates table; the adapter rows name the extension-trait mount APIs; a new paragraph documents `AdminConfig::strip_mount` as the single source of truth for the mount prefix and the `nest_service` + `OriginalUri` deviation from the literal `nest` wording (trailing-slash parity with Actix's `web::scope`). The "fewer than 500 lines" statement is kept.
- `docs/development.md`: `cargo test -p sqlx-admin-e2e` added to the workspace commands, and the dual-framework verification section now points at the e2e crate (one table through both adapters, `tests/parity.rs` asserting Axum == Actix-web == `AdminPanel::handle`).
- Both adapter READMEs: the "Pre-release placeholder" blockquote is gone and the first paragraph names `AdminPanelAxumExt::into_axum_router` / `AdminPanelActixExt::into_actix_scope`.
- `docs/llms.txt` was verified unchanged - no documentation page was added, so the docs index has nothing new to list. This is the "not needed because ..." note for the PR checklist.

## Task Commits

Each task was committed atomically:

1. **Task 1: Mount snippets, workspace table and llms.txt** - `2767c5a` (docs)
2. **Task 2: Architecture, development docs and adapter READMEs** - `e4f63e3` (docs)

**Plan metadata:** `docs(02-04): complete documentation sync plan` (commit follows this SUMMARY)

## Files Created/Modified

- `README.md` - D-01 Axum snippet, `sqlx-admin-e2e` Workspace row
- `docs/getting-started.md` - D-01 Axum snippet, corrected base-path sentence
- `docs/architecture.md` - e2e row, implemented adapter boundary, strip_mount, nest_service/OriginalUri deviation
- `docs/development.md` - parity suite command, dual-framework pointer to the e2e crate
- `llms.txt` - mount API note with the base-path argument
- `crates/sqlx-admin-axum/README.md` - placeholder removed, `into_axum_router` named
- `crates/sqlx-admin-actix/README.md` - placeholder removed, `into_actix_scope` named

## Decisions Made

- The mount snippets are copied from the shipped adapter sources (not SPEC.md's zero-arg sketch), so a developer wiring the panel from the docs alone gets the working call.
- `docs/llms.txt` stays unchanged; the repository `llms.txt` is the one that describes the API, and the docs index only lists pages.
- The e2e crate is marked "Internal (unpublished)" rather than "Planned": it exists in the workspace but is never published.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

- The first Task 2 commit was rejected by commitlint (a body bullet exceeded 120 characters); the message was shortened and the commit retried - normal hook handling.
- `gsd_run` is not a shell command in this environment; state and roadmap updates go through the `gsd` tool namespace (same note as the Phase 1 and earlier Phase 2 plans).
- The protected-branch probe reports `main` as protected while the project sets `git.branching_strategy: "none"` and this executor was dispatched sequentially on the main working tree; the commits landed on `main` as dispatched (same note as 02-01).
- Untracked pre-existing `.planning/intel/` and `.planning/state.json` were left untouched.

## Threat Flags

None - this plan adds no code, network, auth or file-access surface. T-02-07 is mitigated by describing only shipped behavior: the mount API is taken from the adapter sources, the e2e crate is marked unpublished and no page claims a published crate or an unimplemented security control. T-02-SC is untouched: no dependency was added, markdownlint ran via `npx --no-install` against installed dev tooling.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- All documentation surfaces now match the Phase 2 API; Phase 3 UI work can extend the docs from this baseline.
- The parity command is discoverable from `docs/development.md`, so later phases can extend `cases()` and rerun `cargo test -p sqlx-admin-e2e`.
- ADAPT-01, ADAPT-02 and ADAPT-04 are declared complete by this plan; the shared-ID gate decides when each is marked in REQUIREMENTS.md (all declaring plans now have summaries).

---

*Phase: 02-dual-framework-walking-skeleton*
*Completed: 2026-12-20*

## Self-Check: PASSED

- All seven documented files and `02-04-SUMMARY.md` exist on disk
- `2767c5a`, `e4f63e3` and the metadata commit are ancestors of HEAD
