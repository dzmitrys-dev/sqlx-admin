---
phase: 07-extensibility-custom-views-dashboards-and-row-actions
plan: 05
subsystem: core
tags: [rust, sqlx, bulk-actions, extension-api, csrf, askama, alpine]

# Dependency graph
requires:
  - phase: 07
    plan: 04
    provides: the layered write API (write/write_owned/audit/typed ops) and the shared masked gate the bulk context reuses
  - phase: 07
    plan: 02
    provides: the action rendering conventions (danger style, confirm, data attributes) the bulk buttons mirror
provides:
  - Route::BulkAction and the `actions` second-segment reservation
  - BulkAction, BulkActionContext and the shared write helpers per selected key
  - AdminConfig bulk registration (bulk_action, bulk_actions_value/for, visible_bulk_actions_for, bulk_action_named)
  - the list selection column, the external bulk form and the bulk bar (with and without JavaScript)
affects: [07-07 docs and e2e parity]

# Actuals (#2632) - same chars/4 scale as the plan estimate, measured from the realized diff.
actuals:
  tokens: 12412
  tasks: 3
  commits: 4

tech-stack:
  added: []
  patterns:
    - "The bulk form lives outside the table; every checkbox joins it with form=, so selection submits without JavaScript"
    - "Dedupe runs on decoded keys and keeps the first submission position"
    - "Every selected key is decoded and arity-checked against the graph-owned table before the handler runs"
    - "Read-only hides every bulk action because every bulk action is a POST mutation"

key-files:
  created: []
  modified:
    - crates/sqlx-admin-core/src/route.rs
    - crates/sqlx-admin-core/src/ext.rs
    - crates/sqlx-admin-core/src/config.rs
    - crates/sqlx-admin-core/src/panel.rs
    - crates/sqlx-admin-core/src/ui/templates.rs
    - crates/sqlx-admin-core/src/query/list.rs
    - crates/sqlx-admin-core/templates/list.html
    - crates/sqlx-admin-core/assets/js/admin.js

key-decisions:
  - "The RED commit adds the Route::BulkAction variant (documented, no parse arm, no method change) so the target tests fail on assertions instead of a compile error - the 07-04 precedent"
  - "Dedupe compares decoded PrimaryKeys, not raw form strings, so two spellings of one key collapse into the first submission position"
  - "BulkActionContext derives Clone for the same reason ActionContext does: the write closure borrows the context, so a handler clones it to audit inside the transaction"
  - "The list error re-render sets has_bulk false: the page has no rows, so there is nothing to select and no form to submit"
  - "BulkActionView.name renders as data-bulk-action on each button (the field would otherwise be dead code and fail -D warnings); it mirrors the row action's data-action-id"

patterns-established:
  - "External-form selection: checkboxes carry form=\"bulk-form\" while the CSRF input and per-action buttons live in one form before the table"
  - "Bulk dispatcher order: graph table -> named action -> authorize_mutation -> body parse -> decode/dedupe/arity -> context -> handler"

requirements-completed: [DATA-02]

coverage:
  - id: D1
    description: "The route grammar parses /{table}/actions/{name} as Route::BulkAction"
    requirement: DATA-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/route.rs#route::tests::bulk_action_route_parses"
        status: pass
    human_judgment: false
  - id: D2
    description: "The actions second segment is reserved ahead of edit/delete, while /{table}/actions stays the row whose key is actions and /{table}/42/edit stays Edit"
    requirement: DATA-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/route.rs#route::tests::the_actions_segment_is_reserved_before_edit_and_delete"
        status: pass
    human_judgment: false
  - id: D3
    description: "The bulk route is POST-only: a GET answers 405 with Allow: POST"
    requirement: DATA-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/route.rs#route::tests::bulk_action_is_post_only"
        status: pass
      - kind: integration
        ref: "crates/sqlx-admin-core/src/panel.rs#panel::tests::bulk_action_route_rejects_get_with_allow_post"
        status: pass
    human_judgment: false
  - id: D4
    description: "Bulk actions register per table, keep registration order and are all hidden from the UI in read-only mode"
    requirement: DATA-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/config.rs#config::tests::bulk_actions_register_per_table"
        status: pass
    human_judgment: false
  - id: D5
    description: "A bulk POST without the CSRF pair is rejected with CsrfInvalid and the handler never runs"
    requirement: DATA-02
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/src/panel.rs#panel::tests::bulk_action_without_csrf_is_rejected"
        status: pass
    human_judgment: false
  - id: D6
    description: "The handler receives every selected key in submission order, and a duplicate key reaches it once in its first position"
    requirement: DATA-02
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/src/panel.rs#panel::tests::bulk_action_runs_with_every_selected_key_in_submission_order"
        status: pass
      - kind: integration
        ref: "crates/sqlx-admin-core/src/panel.rs#panel::tests::bulk_action_dedupes_a_key_into_its_first_position"
        status: pass
    human_judgment: false
  - id: D7
    description: "Read-only mode rejects a bulk action with ReadOnly before any key is decoded"
    requirement: DATA-02
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/src/panel.rs#panel::tests::bulk_action_is_rejected_in_read_only_mode"
        status: pass
    human_judgment: false
  - id: D8
    description: "An unknown action is a 404 and an unknown table renders the not-found page"
    requirement: DATA-02
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/src/panel.rs#panel::tests::an_unregistered_bulk_action_is_404"
        status: pass
      - kind: integration
        ref: "crates/sqlx-admin-core/src/panel.rs#panel::tests::a_bulk_action_on_an_unknown_table_renders_not_found"
        status: pass
    human_judgment: false
  - id: D9
    description: "An undecodable key, an arity mismatch (naming the expected count) and an empty selection are typed 400s"
    requirement: DATA-02
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/src/panel.rs#panel::tests::an_undecodable_bulk_key_is_a_typed_400"
        status: pass
      - kind: integration
        ref: "crates/sqlx-admin-core/src/panel.rs#panel::tests::an_arity_mismatch_is_a_typed_400_naming_the_expected_count"
        status: pass
      - kind: integration
        ref: "crates/sqlx-admin-core/src/panel.rs#panel::tests::an_empty_bulk_selection_is_a_typed_400"
        status: pass
    human_judgment: false
  - id: D10
    description: "The list page renders the selection header, one checkbox per keyed row, the CSRF form and one formaction button per action"
    requirement: DATA-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#ui::templates::tests::bulk_actions_render_the_selection_column_the_csrf_form_and_one_button_each"
        status: pass
    human_judgment: false
  - id: D11
    description: "Without bulk actions no selection column renders, and an unkeyed row renders no checkbox"
    requirement: DATA-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#ui::templates::tests::without_bulk_actions_no_selection_column_renders"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#ui::templates::tests::an_unkeyed_row_renders_no_checkbox"
        status: pass
    human_judgment: false
  - id: D12
    description: "The selection column and bulk bar look and feel right in both themes at 375/768/1024/1440 px with 44 px touch targets"
    requirement: DATA-02
    verification: []
    human_judgment: true
    rationale: "Visual and interaction quality can only be judged in a real browser on real devices; this executor has no browser, and the checkbox touch-target size needs admin.css, which is outside this plan's files_modified scope."

duration: 10min
completed: 2026-12-23
status: complete
plan_head_before: e4d7ac46d85560948145ecfc00b3ed58b28e5c22
plan_head_after: 0c375b11ef3849b0bd46e75870ae60b8dab6375d
---

# Phase 7 Plan 05: Bulk Actions Summary

**Multi-select bulk actions end to end: a POST-only `/{table}/actions/{name}` route, a registered `BulkAction` whose handler receives every selected key decoded, deduped, arity-checked and in submission order, and a no-JS list form whose checkboxes submit through one CSRF-checked external form**

## Performance

- **Duration:** 10 min (commit span 11:53-12:00 +03:00)
- **Tasks:** 3
- **Files modified:** 8 (0 created, 8 modified)
- **Commits:** 4 (one TDD task produced a RED and a GREEN commit)

## Accomplishments

- `Route::BulkAction { table, action }` is part of the typed grammar, POST-only, with the `actions` reservation documented and tested as a second segment that wins over the `edit`/`delete` literals.
- `BulkAction` registers through `AdminConfig` (builder + async closure, `Handler` identity, manual `Debug`), and `BulkActionContext` carries the owned request state, the graph snapshot, all decoded keys and the full 07-04 write surface (`write`, `write_owned`, `audit` per key, typed `create`/`update`/`delete`, `form_fields`, `parse_form`).
- The dispatcher branch resolves the table through the graph, finds the registered action, runs `authorize_mutation` (read-only, then HMAC CSRF) before touching the body, and only then decodes, dedupes and arity-checks each `pk` - no raw form string ever reaches the handler.
- The list page renders a selection column, one external bulk form with the CSRF input and one `formaction` button per registered action, a select-all enhancement and a live count; every control works without JavaScript.

## Task Commits

Each task was committed atomically (Task 1 is TDD, so it carries a RED and a GREEN commit):

1. **Task 1: Route grammar: the bulk action path** - `2d438de` (test, RED) then `2a30e19` (feat, GREEN)
2. **Task 2: BulkAction registration, context and dispatch** - `9fb9ac3` (feat)
3. **Task 3: List selection column, bulk form and bulk bar** - `0c375b1` (feat)

**Plan metadata:** the SUMMARY/STATE/ROADMAP commit that follows this file.

## TDD Gate Compliance

| Task | RED evidence | GREEN |
|------|--------------|-------|
| 1 | `2d438de`: `cargo test -p sqlx-admin-core route` -> FAILED, 31 passed / 3 failed. `bulk_action_route_parses` panicked on `Err(NotFound)`; `the_actions_segment_is_reserved_before_edit_and_delete` failed `left: Some(Edit { table: "users", pk: "actions" }) right: Some(BulkAction { table: "users", action: "edit" })`; `bulk_action_is_post_only` failed `assertion failed: bulk.allows(&Method::POST)` | `2a30e19`: same command -> 34 passed, 0 failed |

Semantic assessment: all three target tests executed and failed on the planned behavior (missing parse arm, wrong precedence, missing method set), not on setup, import or fixture faults. The RED commit adds the `BulkAction` variant to the enum so the tests compile - a missing variant would be refused as a build failure; `a_trailing_slash_on_the_bulk_path_redirects` passed in RED because canonicalization already handles it (it is a regression guard, not a target).

Note on format: `cargo test` emits neither TAP nor JUnit, and `gsd_run check tdd-red-evidence` is not available in this runtime, so no machine-readable RED record was produced for the evidence classifier; the RED commit and the output above are the durable record (the same limitation 07-01, 07-03 and 07-04 recorded).

## Files Created/Modified

- `crates/sqlx-admin-core/src/route.rs` - `Route::BulkAction`, the reserved `[actions, action]` parse arm ahead of edit/delete, `allowed_methods` POST-only, module-doc reservation note and 4 tests.
- `crates/sqlx-admin-core/src/ext.rs` - `BulkActionFn`, `BulkAction` (new/danger/confirm/accessors/run), `BulkActionContext` (owned accessors, write helpers, `redirect_to_list`, `see_other`, internal gate/pool/audit helpers) and the registration-defaults test.
- `crates/sqlx-admin-core/src/config.rs` - `bulk_actions` field plus `bulk_action`, `bulk_actions_value`, `bulk_actions_for`, `visible_bulk_actions_for`, `bulk_action_named` and the registration/read-only test.
- `crates/sqlx-admin-core/src/panel.rs` - the `Route::BulkAction` dispatch branch and 10 `bulk`-prefixed tests (CSRF, order, dedupe, read-only, 405, 404 action, 404 table page, undecodable key, arity, empty selection).
- `crates/sqlx-admin-core/src/ui/templates.rs` - `BulkActionView` (+ `for_table`), `RowView::key`, `ListPage::bulk_actions`/`has_bulk`, and 3 render tests.
- `crates/sqlx-admin-core/src/query/list.rs` - rows carry `key` from the decoded primary key; the list page carries the visible bulk views and `has_bulk`; the error re-render carries neither.
- `crates/sqlx-admin-core/templates/list.html` - the external `#bulk-form`, selection header cell, per-row checkboxes, select-all enhancement and count span.
- `crates/sqlx-admin-core/assets/js/admin.js` - `dataTable` gains `bulkCount`, `bulkLabel`, `refreshBulk()` and `toggleAll()`.

## UI Design Pass

Interface work per AGENTS.md, both references consulted:

- **ui-ux-pro-max** (loaded; `ux` search "bulk selection checkbox table actions"): checkbox column + action bar, confirm before destructive actions, disable controls during in-flight work, horizontal-scroll wrapper for wide tables. All four are met (`.table-wrap` already scrolls, danger buttons carry native `confirm`, `:disabled` follows the count).
- **open-ui**: read `AI.md` and the `guides/index.json` structure. The applied pattern is multi-select list + bulk action bar with the persistent anchor being the selected-row set; no arm/confirm morph was added because the plan specifies the native `confirm` path for bulk buttons (the bulk action is not a row action).

States covered: unchecked, checked, select-all checked, select-all indeterminate, zero selected (buttons disabled with JavaScript), danger style, confirm message, read-only (no bulk UI at all), no-JS (external form + native confirm), no registered actions (no column), unkeyed row (no checkbox).

Themes and breakpoints: no new colors or motion are introduced - the bar uses the existing tokens (`--muted-fg`, `--destructive`, `--control-border`), the global 2 px focus ring covers checkbox and button, and the existing `prefers-reduced-motion` rules apply. The selection cell is the first column, so the sticky actions column keeps working while `.table-wrap` scrolls at 375/768 px; the bar wraps through `.toolbar`'s flex-wrap at every breakpoint; the table remains the documented horizontal-scroll case.

Not verifiable here: a real browser/device pass, and the 44x44 px touch target for the checkbox itself - `admin.css` is outside this plan's `files_modified`, so the checkbox keeps the global 14 px control style inside the table cell padding. Flagged for 07-07's frontend record (buttons already grow to 44 px on coarse pointers through the shipped `.button` rules).

## Decisions Made

- RED commit shape: the `BulkAction` variant is test scaffolding in the RED commit (documented, no arm, no method change); the parse arm, method set and module doc land in GREEN.
- Dedupe on decoded keys (semantic identity) keeps the first submission position.
- `BulkActionContext: Clone`, mirroring `ActionContext`, so `ctx.audit(tx, &key, ...)` works inside `ctx.write`'s closure.
- The error re-render of the list page renders no bulk UI (no rows to select).
- The bulk form is one external form: checkboxes join by `form="bulk-form"`, buttons override the target with `formaction`, so a browser without JavaScript submits exactly the same pairs.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing critical functionality] `BulkActionView.name` would be dead code**
- **Found during:** Task 3 (list selection column)
- **Issue:** the plan specifies a `name` field on `BulkActionView`, but the template only needed the precomputed `url`; an unread field fails the workspace `-D warnings` build.
- **Fix:** the button renders `data-bulk-action="{{ action.name }}"`, mirroring the row action's `data-action-id` and giving the field a real DOM purpose.
- **Files modified:** `crates/sqlx-admin-core/templates/list.html`
- **Verification:** `cargo build -p sqlx-admin-core` and clippy are warning-free.
- **Committed in:** `0c375b1`

**2. [Rule 3 - Blocking issue] `clippy::struct_excessive_bools` on `ListPage`**
- **Found during:** Task 3 (clippy gate)
- **Issue:** adding `has_bulk` gave `ListPage` four independent bools (`writable`, `has_actions`, `has_bulk`, `nav_is_empty`), tripping the lint under `-D warnings`.
- **Fix:** a scoped `#[allow(clippy::struct_excessive_bools)]` with a comment explaining that the bools are independent template conditions, not a state machine. Refactoring them into enums would touch unrelated template branches outside this plan's scope.
- **Files modified:** `crates/sqlx-admin-core/src/ui/templates.rs`
- **Verification:** `cargo clippy --workspace --all-targets --all-features -- -D warnings` passes.
- **Committed in:** `0c375b1`

---

**Total deviations:** 2 auto-fixed (1 missing critical, 1 blocking)
**Impact on plan:** Both are local correctness fixes; no scope creep, no behavior change beyond the plan.

## Issues Encountered

- Commit hooks: `rustfmt` rejected the first Task 2 commit attempt (formatting of the new code) and `commitlint` rejected several message drafts for body lines over 120 characters. Both were fixed and committed - `cargo fmt --all` and shorter bullets - no code changes resulted.
- `gsd_run` is not installed in this runtime, so the SDK state handlers could not run; `STATE.md` and `ROADMAP.md` were updated by hand with the same fields the handlers maintain.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- 07-06 (custom field renderers) can build on `RowView`/`ListPage`; the selection column and the actions column coexist (selection first, actions last).
- 07-07 owns the docs pass: `docs/extensibility.md` (bulk action API), `docs/frontend.md` (bulk bar design record), `docs/interactions.md` (bulk-bar interaction row) and the e2e parity cases.
- Deferred to that pass: the checkbox touch-target sizing note (needs `admin.css`) and a real-browser check of the bar at the four breakpoints.

---

*Phase: 07-extensibility-custom-views-dashboards-and-row-actions*
*Completed: 2026-12-23*

## Self-Check: PASSED
