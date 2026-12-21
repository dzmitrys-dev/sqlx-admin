---
phase: 05-security-guardrails-audit
plan: 02
subsystem: security
tags: [masking, sentinel-sweep, render-guard, forms]

requires:
  - phase: 05-security-guardrails-audit
    provides: Table scoping (05-01)
  - phase: 04-crud-write-paths
    provides: Masked-write rejection and every read route
provides:
  - mask_cells applied on list, detail, edit, lookup and FK display resolution
  - Disabled masked form controls
affects: [05-03, 05-04]

actuals:
  tokens: 4500
  tasks: 2
  commits: 1

tech-stack:
  added: []
  patterns:
    - "Masking happens on decoded cells, before any view model"

key-files:
  created:
    - crates/sqlx-admin-core/src/mask.rs
  modified:
    - crates/sqlx-admin-core/src/lib.rs
    - crates/sqlx-admin-core/src/query/list.rs
    - crates/sqlx-admin-core/src/query/detail.rs
    - crates/sqlx-admin-core/src/query/lookup.rs
    - crates/sqlx-admin-core/src/form.rs
    - crates/sqlx-admin-core/src/ui/templates.rs
    - crates/sqlx-admin-core/templates/form.html
    - crates/sqlx-admin-core/tests/query.rs

key-decisions:
  - "One helper masks cells at every decode site, including the FK parent display resolution."
  - "Masked fields render a disabled unnamed input, so the mask can never be submitted."

requirements-completed: [SEC-04]

coverage:
  - id: D1
    description: "The sentinel in a masked column appears in no response body (list, detail, edit, lookup, search, filter, sort, dashboard)"
    requirement: SEC-04
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#masked_values_never_render"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/mask.rs#only_the_masked_column_is_replaced"
        status: pass
    human_judgment: false

duration: 20 min
completed: 2026-12-21
status: complete
---

# Phase 5 Plan 2: Render-Time Masking Summary

**Masked columns are replaced with ******** at every decode site, so a sentinel stored in the database appears in no response of any route**

## Performance

- **Duration:** 20 min
- **Tasks:** 2
- **Files modified:** 9

## Accomplishments

- `mask_cells` runs on the decoded cells of the list, detail, edit form, FK lookup and FK parent display resolution.
- A sentinel sweep over eight routes (including search, filter, sort and the dashboard) finds the secret in no body.
- Masked form controls are disabled and unnamed, so the mask is never submitted; masked writes stay 403.

## Task Commit

1. **Tasks 1-2** - `780cf47` (feat)

**Plan metadata:** this SUMMARY commit (docs).

## Deviations

- None.

## Issues Encountered

- The first mask insertion landed in the FK resolution helper; fixed by masking the parent cells there too and adding the detail-page mask explicitly.

---
*Phase: 05-security-guardrails-audit*
*Completed: 2026-12-21*
