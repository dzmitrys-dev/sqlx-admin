---
phase: 06-umbrella-macros-demos-release
plan: 03
subsystem: examples
tags: [demos, axum, actix-web, seeded-schema, compose]

requires:
  - phase: 06-umbrella-macros-demos-release
    provides: The umbrella facade (06-01)
provides:
  - Runnable Axum demo on 127.0.0.1:3000
  - Runnable Actix-web demo on 127.0.0.1:3001
affects: [06-04]

actuals:
  tokens: 3200
  tasks: 2
  commits: 1

tech-stack:
  added: []
  patterns:
    - "Demo crates read DATABASE_URL, seed idempotently, connect the panel and serve it"

key-files:
  created:
    - examples/axum-saas-demo/Cargo.toml
    - examples/axum-saas-demo/src/main.rs
    - examples/actix-saas-demo/Cargo.toml
    - examples/actix-saas-demo/src/main.rs
  modified:
    - Cargo.toml
    - Cargo.lock

key-decisions:
  - "The enum is ensured in its own statement: a DO block inside the same batch cannot be seen by the parser of the following CREATE TABLE."
  - "The existence probe is `to_regtype('mood')`, not a pg_type scan: leftover test schemas made a global scan skip the creation."

requirements-completed: [RELEASE-02]

coverage:
  - id: D1
    description: "Both demos boot against the compose DB and serve the panel over HTTP"
    verification:
      - kind: e2e
        ref: "curl against the running demos: dashboard, list, detail, create/edit forms, FK lookup JSON, CSS (all 200)"
        status: pass
    human_judgment: false

duration: 25 min
completed: 2026-12-21
status: complete
---

# Phase 6 Plan 3: Runnable Demos Summary

**Two demo binaries - Axum on :3000, Actix-web on :3001 - that seed a SaaS schema and serve the panel, verified over real HTTP against the compose database**

## Performance

- **Duration:** 25 min
- **Tasks:** 2
- **Files modified:** 6

## Evidence

- Axum: `/admin/` 200, `/admin/users` 200, `/admin/users/1` 200, `/admin/users/new` 200, `/admin/users/1/edit` 200, `/admin/api/fk-lookup/organizations?q=A` -> `[{"id":"1","label":"Acme"}]`, `/admin/assets/css/admin.css` 200 `text/css; charset=utf-8`.
- Actix: `/admin/` 200, `/admin/orders` 200 (with the 20.50 row), CSS 200.

## Task Commit

1. **Tasks 1-2** - `b9dde20` (feat)

**Plan metadata:** this SUMMARY commit (docs).

## Deviations

- The demos are workspace members under `examples/*` (the SPEC layout keeps them as separate crates; the workspace already includes `crates/*`, so `examples/*` was added).

## Issues Encountered

- `CREATE TYPE IF NOT EXISTS` does not exist; a DO block in the same batch as the dependent table is still invisible to the parser - split into two statements.
- A `pg_type` scan found the enum in leftover test schemas; `to_regtype` resolves through the search path and fixes it.

---
*Phase: 06-umbrella-macros-demos-release*
*Completed: 2026-12-21*
