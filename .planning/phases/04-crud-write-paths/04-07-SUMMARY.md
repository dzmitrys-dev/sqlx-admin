---
phase: 04-crud-write-paths
plan: 07
subsystem: security
tags: [masking, delete-confirmation, dialog, read-only, csrf]

requires:
  - phase: 04-crud-write-paths
    provides: Writes and gate (04-03), constraint mapping (04-04), composite keys (04-06)
provides:
  - mask_columns config and server-side MaskedColumn rejection
  - Delete confirmation dialog (with a noscript form)
  - Read-only-aware list/detail controls (New, Edit, Delete hidden)
affects: [04-08]

actuals:
  tokens: 3757
  tasks: 3
  commits: 1

tech-stack:
  added: []
  patterns:
    - "Destructive UI uses a native <dialog> with a noscript form fallback"
    - "`writable` view fields derive from AdminConfig::read_only_value"

key-files:
  created: []
  modified:
    - crates/sqlx-admin-core/src/config.rs
    - crates/sqlx-admin-core/src/panel.rs
    - crates/sqlx-admin-core/src/query/detail.rs
    - crates/sqlx-admin-core/src/query/list.rs
    - crates/sqlx-admin-core/src/ui/templates.rs
    - crates/sqlx-admin-core/templates/list.html
    - crates/sqlx-admin-core/templates/detail.html
    - crates/sqlx-admin-core/assets/js/admin.js
    - crates/sqlx-admin-core/assets/css/admin.css
    - crates/sqlx-admin-core/tests/query.rs

key-decisions:
  - "Masked columns are rejected by the panel before any SQL; display masking stays SEC-04 in Phase 5."
  - "The delete confirmation is a native dialog driven by one Alpine component, with a noscript form that posts the same CSRF-protected route."

requirements-completed: [CRUD-07, CRUD-08, SEC-02]

coverage:
  - id: D1
    description: "Masked columns reject create and update before SQL"
    requirement: CRUD-08
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#masked_columns_reject_writes"
        status: pass
    human_judgment: false
  - id: D2
    description: "Delete is behind an explicit confirmation with a CSRF-protected form"
    requirement: CRUD-07
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#delete_removes_one_record"
        status: pass
      - kind: unit
        ref: "templates render the dialog and the noscript form (read_only_hides_mutation_controls)"
        status: pass
    human_judgment: true
    rationale: "The modal interaction itself needs a browser; the markup and the underlying route are machine-checked."
  - id: D3
    description: "read_only hides the mutation controls while core still answers 403"
    requirement: SEC-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#read_only_hides_mutation_controls"
        status: pass
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#read_only_rejects_every_mutation"
        status: pass
    human_judgment: false

duration: 20 min
completed: 2026-12-21
status: complete
---

# Phase 4 Plan 7: Masked Writes, Delete Confirmation and Read-Only UI Summary

**Masked columns are unwritable in core, deletion needs a confirmed CSRF-protected dialog, and read-only panels render no mutation controls**

## Performance

- **Duration:** 20 min
- **Tasks:** 3
- **Files modified:** 10

## Accomplishments

- `AdminConfig::mask_columns` and a `reject_masked` gate: a submitted value for a masked column is `403 MaskedColumn` before SQL, proven for create and update.
- The detail page offers Edit and a Delete dialog (native `<dialog>` + Alpine `recordActions`) with a noscript form; both post the CSRF token.
- `writable` view fields hide New/Edit/Delete under `read_only(true)`; the render test and the 403 test together prove SEC-02.

## Task Commit

1. **Tasks 1-3** - `782c096` (feat)

**Plan metadata:** this SUMMARY commit (docs).

## Deviations

- The plan's second task listed a wrong read path and a placeholder verify command; corrected in the plan file before execution.

## Issues Encountered

- Clippy rejected a `&mut Vec` argument and a shadowed test helper; both fixed.

---
*Phase: 04-crud-write-paths*
*Completed: 2026-12-21*
