---
phase: 05-security-guardrails-audit
plan: 03
subsystem: security
tags: [audit-log, transactions, actor, json-diff, redaction]

requires:
  - phase: 05-security-guardrails-audit
    provides: Masking (05-02)
  - phase: 04-crud-write-paths
    provides: Transactional writes and the actor-bearing request
provides:
  - _admin_audit_logs auto-created on connect
  - Transactional, attributed audit rows with canonical before/after JSON
  - Masked-value redaction in the stored images
affects: [05-04, 05-06]

actuals:
  tokens: 5925
  tasks: 3
  commits: 1

tech-stack:
  added: []
  patterns:
    - "The audit INSERT is the last statement before commit in the same transaction"
    - "Canonical row JSON in catalog column order, masked columns redacted"

key-files:
  created:
    - crates/sqlx-admin-core/src/query/audit.rs
  modified:
    - crates/sqlx-admin-core/src/query/write.rs
    - crates/sqlx-admin-core/src/query/mod.rs
    - crates/sqlx-admin-core/src/panel.rs
    - crates/sqlx-admin-core/tests/query.rs

key-decisions:
  - "The before image of an update is read with SELECT ... FOR UPDATE inside the transaction."
  - "Create stores the RETURNING row as after; update stores the locked before and the RETURNING after; delete stores the RETURNING row as before."
  - "The actor comes from AdminRequest.actor, which the adapters fill from request extensions."

requirements-completed: [SEC-05, AUDIT-01, AUDIT-02]

coverage:
  - id: D1
    description: "One attributed audit row per successful mutation"
    requirement: AUDIT-01
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#mutations_write_one_audit_row"
        status: pass
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#update_and_delete_write_their_diffs"
        status: pass
    human_judgment: false
  - id: D2
    description: "A rejected mutation leaves no audit row"
    requirement: AUDIT-01
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#a_failed_mutation_writes_no_audit_row"
        status: pass
    human_judgment: false
  - id: D3
    description: "Masked values are redacted in the stored JSON"
    requirement: AUDIT-02
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#masked_values_are_redacted_in_the_audit_json"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/audit.rs#masked_values_are_redacted"
        status: pass
    human_judgment: false
  - id: D4
    description: "The AdminActor appears as actor_id"
    requirement: SEC-05
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#mutations_write_one_audit_row"
        status: pass
    human_judgment: true
    rationale: "The Axum extension path is covered by the request DTO; the Actix extension injection stays compile-verified (Phase 2 documented limitation), so cross-framework actor propagation is pending UAT."

duration: 20 min
completed: 2026-12-21
status: complete
---

# Phase 5 Plan 3: Transactional Audit Summary

**Every create, update and delete writes exactly one attributed audit row - canonical before/after JSON with masked values redacted - inside the same transaction as the data**

## Performance

- **Duration:** 20 min
- **Tasks:** 3
- **Files modified:** 5

## Accomplishments

- `_admin_audit_logs` is created on `AdminPanel::connect` and stays out of the schema graph.
- Writes record the actor, action, table, PK and canonical JSON images before commit; a rolled-back mutation leaves no row (tested).
- An update locks its before image with `FOR UPDATE` and stores both images; a delete stores the removed row.
- Masked columns are redacted in both images - the sentinel never enters the audit JSON.

## Task Commit

1. **Tasks 1-3** - `d3b5d76` (feat)

**Plan metadata:** this SUMMARY commit (docs).

## Deviations

- Cross-framework actor proof is limited to core (the Actix test harness cannot inject extensions; documented since Phase 2).

## Issues Encountered

- Clippy's indexing/numeric-fallback lints in the JSON assertions were fixed with `.get()` and suffixed literals.

---
*Phase: 05-security-guardrails-audit*
*Completed: 2026-12-21*
