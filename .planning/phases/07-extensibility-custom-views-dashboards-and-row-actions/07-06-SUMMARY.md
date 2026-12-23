---
phase: 07-extensibility-custom-views-dashboards-and-row-actions
plan: 06
subsystem: ui
tags: [rust, askama, extension-api, field-renderers, masking, html-escaping]

# Dependency graph
requires:
  - phase: 07
    plan: 01
    provides: the Html newtype (escaping by construction), the Handler<T> identity wrapper and the kit conventions
provides:
  - FieldRenderer registration type with table/column identity and a typed Html handler
  - AdminConfig field_renderer, field_renderers_value and first-match field_renderer_for
  - CellView::html and CellView::for_cell applying the renderer after masking
  - DetailField::html built from the same lookup on the already-masked cell
  - the list.html and detail.html |safe slots that render only the typed Html value
affects: [07-07 docs and e2e parity]

# Actuals (#2632) - same chars/4 scale as the plan estimate, measured from the realized diff.
actuals:
  tokens: 5960
  tasks: 2
  commits: 3

tech-stack:
  added: []
  patterns:
    - "A field renderer is one more composable registration: exact (table, column) lookup, first registration wins"
    - "Renderer output is a typed Html value stored as a string; the template inserts only that value with |safe"
    - "Masking runs before the renderer on both paths, so a renderer can never see a masked column's real value"

key-files:
  created: []
  modified:
    - crates/sqlx-admin-core/src/ext.rs
    - crates/sqlx-admin-core/src/config.rs
    - crates/sqlx-admin-core/src/ui/templates.rs
    - crates/sqlx-admin-core/src/query/list.rs
    - crates/sqlx-admin-core/src/query/detail.rs
    - crates/sqlx-admin-core/templates/list.html
    - crates/sqlx-admin-core/templates/detail.html

key-decisions:
  - "FieldRenderer stores its handler behind Handler<T> like every registration, so AdminConfig keeps PartialEq/Eq without comparing closures"
  - "field_renderer_for keeps the first registration of a pair, the same rule as custom_view_named and template_named"
  - "CellView::for_cell keeps From<Cell> as the default path and only overlays html, so non-config callers and the text-based key/cursor code are untouched"
  - "detail_field is a small function so the renderer lookup and the JSON formatting live in one place the test can exercise without a database"
  - "detail.html applies the renderer only in the plain-text branch: NULL display and foreign-key links keep precedence, so the renderer cannot hide them"

patterns-established:
  - "Custom cell rendering contract: mask first, look up by (table, column), store Html as the only trusted markup slot"

requirements-completed: [EXT-02]

coverage:
  - id: D1
    description: "A renderer registers per (table, column); lookup matches only that pair and a duplicate keeps the first registration"
    requirement: EXT-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/config.rs#config::tests::field_renderer_for_matches_only_the_registered_pair"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/config.rs#config::tests::field_renderers_keep_the_first_registration"
        status: pass
    human_judgment: false
  - id: D2
    description: "CellView::for_cell applies the matching renderer to one cell only, hands it the decoded cell and owning TableInfo, and keeps text escaped unless the renderer returns Html::raw"
    requirement: EXT-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#ui::templates::tests::field_renderer_sets_the_cell_html_only_for_the_matching_column"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#ui::templates::tests::field_renderer_output_is_escaped_unless_raw"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ext.rs#ext::tests::field_renderer_receives_the_decoded_cell_and_the_table"
        status: pass
    human_judgment: false
  - id: D3
    description: "The list and detail pages render the registered renderer in its column only, the renderer receives masked text (never the sentinel), and NULL fields, links and JSON keep their existing rendering"
    requirement: EXT-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#ui::templates::tests::field_renderer_renders_the_custom_html_in_one_column_only"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#ui::templates::tests::field_renderer_never_sees_a_masked_value"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#ui::templates::tests::field_renderer_renders_a_detail_field_html_slot"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/detail.rs#query::detail::tests::field_renderer_builds_the_detail_html_from_the_masked_cell"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/query/detail.rs#query::detail::tests::field_renderer_leaves_unregistered_detail_fields_unrendered"
        status: pass
    human_judgment: false
  - id: D4
    description: "The renderer slot reads correctly in both themes at 375/768/1024/1440 px across every cell state (renderer, default, NULL, link, JSON, masked)"
    requirement: EXT-02
    verification: []
    human_judgment: true
    rationale: "Visual quality and responsive behaviour need a real browser; this executor has no browser harness, and the change introduces no new CSS to assert against"

duration: 6min
completed: 2026-12-23
status: complete
plan_head_before: 0378a6fca2250bd49e18914928fadf307127390e
plan_head_after: c68b755d24a49e10a0c7bfa7c33bbefdcc0a2010
---

# Phase 7 Plan 06: Custom Field Renderers Summary

**A per-(table, column) `FieldRenderer` registration resolved first-match on `AdminConfig`, applied to list cells through `CellView::for_cell` and to detail fields through one shared lookup - both after masking, both inserting only the typed `Html` value with `|safe`**

## Performance

- **Duration:** 6 min
- **Started:** 2026-12-23T09:05:40Z
- **Completed:** 2026-12-23T09:11:12Z
- **Tasks:** 2
- **Files modified:** 7 (0 created, 7 modified)

## Accomplishments

- `FieldRenderer` is a normal registration: `new(table, column, handler)` behind `Handler<T>` identity, a manual `Debug` with `finish_non_exhaustive`, `Clone/PartialEq/Eq`, and `table()/column()/run()` accessors. A renderer receives the decoded `Cell` and the owning `TableInfo` and returns `Html` - escaped by the kit unless it opts into raw markup.
- `AdminConfig::field_renderer` registers in order; `field_renderer_for(table, column)` resolves the first registration for an exact pair, documented with the same first-wins rule as `custom_view_named` and `template_named`.
- `CellView` gained `html: Option<String>`; `for_cell(config, table, column, cell)` keeps the default conversion and overlays only the matching renderer's output. `DetailField::html` is built by `detail_field` from the same lookup.
- The list page maps every masked value to a cell by column index (after `mask_cells`), and the detail page's field builder does the same on each masked cell - a masked column reaches a renderer only as `********`.
- `list.html` renders `{% if let Some(html) = cell.html %}{{ html|safe }}` inside the existing `td` (title and null class kept); `detail.html` does the same in the plain-text branch only, so NULL display, foreign-key links and the JSON details block are unaffected.

## Task Commits

Each task was committed atomically (Task 1 is TDD, so it carries a RED and a GREEN commit):

1. **Task 1: FieldRenderer registration, config lookup and CellView application** - `a5cc1ce` (test, RED) then `895e256` (feat, GREEN)
2. **Task 2: Wire the renderer into the list and detail render paths** - `c68b755` (feat)

**Plan metadata:** the SUMMARY/STATE/ROADMAP commit that follows this file.

## TDD Gate Compliance

| Task | RED evidence | GREEN |
|------|--------------|-------|
| 1 | `a5cc1ce`: `cargo test -p sqlx-admin-core renderer` -> FAILED, 1 passed / 4 failed. `field_renderer_for_matches_only_the_registered_pair` failed on `assertion failed: config.field_renderer_for("users", "name").is_some()`; `field_renderers_keep_the_first_registration` on `the pair resolves`; `field_renderer_sets_the_cell_html_only_for_the_matching_column` on `left: None right: Some("[ada]")`; `field_renderer_output_is_escaped_unless_raw` on `left: None right: Some("&#60;b&#62;")`. `field_renderer_receives_the_decoded_cell_and_the_table` passed in RED: the handler-passing plumbing is correct by construction, only lookup and application were stubbed | `895e256`: same command -> 5 passed, 0 failed |

Semantic assessment: every failing target test executed and failed on the planned assertion (stub lookup returning `None`, stub `for_cell` keeping the default), not on setup, import or fixture faults. The RED commit carries a compiling skeleton (struct, builder, accessors, field) with two temporary `#[allow(dead_code)]` markers so the pre-commit clippy gate stays green; the GREEN commit replaced the stubs and task 2 removed the remaining allows by wiring the call sites. No target test was missing, skipped or unexpectedly green.

Note on format: `cargo test` emits neither TAP nor JUnit, and `gsd_run check tdd-red-evidence` was not available, so no machine-readable RED record reached the evidence classifier; the RED commit and the output above are the durable record (the same limitation 07-01, 07-03, 07-04 and 07-05 recorded).

## Files Created/Modified

- `crates/sqlx-admin-core/src/ext.rs` - `FieldRenderFn`, `FieldRenderer` (new/table/column/run, manual `Debug`) and its unit test.
- `crates/sqlx-admin-core/src/config.rs` - `field_renderers` field, `field_renderer`, `field_renderers_value`, `field_renderer_for`, and two tests (pair match, first-wins).
- `crates/sqlx-admin-core/src/ui/templates.rs` - `CellView::html`/`for_cell`, `DetailField::html`, and three render/application tests.
- `crates/sqlx-admin-core/src/query/list.rs` - cell mapping by column index through `for_cell` after masking.
- `crates/sqlx-admin-core/src/query/detail.rs` - `detail_field` builds `html` from `field_renderer_for` on the masked cell; two tests.
- `crates/sqlx-admin-core/templates/list.html` - the `cell.html` `|safe` slot inside the existing `td`.
- `crates/sqlx-admin-core/templates/detail.html` - the `field.html` `|safe` slot inside the plain-text `dd` branch.

## UI Design Pass

Interface work per AGENTS.md; both design references consulted:

- **ui-ux-pro-max** (loaded; `ux` search "table cell inline content overflow long text"): the relevant guidance is table overflow on mobile (use the horizontal-scroll wrapper), long-token wrapping with `overflow-wrap: anywhere` instead of `white-space: nowrap`, and truncation only with an expand option. The change adds no CSS: the renderer HTML sits inside the existing `td`/`dd` and inherits the design-system text styles, `.table-wrap` already scrolls the table, and no truncation is introduced (full value stays in the title attribute).
- **open-ui**: read `AI.md`, then the Grafana and Linear app guides as the two matching examples for data-dense admin surfaces. Applied: preserve hierarchy in a static composition, check readability at narrow widths, settle on a stable resting position. The slot is static content with no new motion, so no arm/anchor discipline changes; `docs/interactions.md` needs no new row.

States covered: renderer present, renderer absent (default text), NULL, foreign-key link, JSON details, masked value, escaped vs raw renderer output. Themes and breakpoints: no new colors or motion (the tokens are inherited), inline content wraps inside the cell, and the table keeps its documented horizontal-scroll behaviour at 375/768 px while the detail list is single-column at every breakpoint.

Not verifiable here: a real browser/device pass of the slot at the four breakpoints in both themes - recorded as human judgment in the coverage block and in 07-VALIDATION.md's manual-only table. Per the plan, 07-07 records the durable decision in `docs/frontend.md`.

## Decisions Made

- First registration wins for a duplicate `(table, column)` renderer, matching the existing named-lookup convention (`custom_view_named`, `template_named`).
- `CellView::for_cell` keeps `From<Cell>` as the default path and only overlays `html`, so `anchor_cursor`, `row_primary_key` and `attach_pk_link` keep reading `text` unchanged.
- `detail_field` is a small private function so the JSON formatting and the renderer lookup sit in one testable place without a database.
- The detail template applies the renderer only in the plain-text branch: a NULL or resolved foreign key keeps its own rendering, so a renderer can decorate but never hide them.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking issue] Dead-code lints on the TDD scaffold**
- **Found during:** Task 1 (RED and GREEN clippy)
- **Issue:** the compiling skeleton's `FieldRenderer::run`, `CellView::for_cell` and the `html` field have no non-test caller until the task-2 wiring, and the workspace denies dead code under `-D warnings`.
- **Fix:** scoped `#[allow(dead_code)]` markers with a comment naming the wiring commit; all three removed in `c68b755` when the call sites landed.
- **Files modified:** `crates/sqlx-admin-core/src/ext.rs`, `crates/sqlx-admin-core/src/ui/templates.rs`
- **Verification:** `cargo clippy --all-targets --all-features -- -D warnings` passes at every commit.
- **Committed in:** `a5cc1ce` (added) and `c68b755` (removed)

**2. [Rule 1 - Bug] The masked-cell detail test initially masked nothing**
- **Found during:** Task 2 (first renderer run)
- **Issue:** `mask_cells` masks by column index; passing a one-element slice for the second column meant the mask never applied, so the test failed on the renderer seeing `sentinel`.
- **Fix:** the test now masks the full decoded row and takes the secret cell by index, exactly like the page does.
- **Files modified:** `crates/sqlx-admin-core/src/query/detail.rs`
- **Verification:** `cargo test -p sqlx-admin-core renderer` -> 10 passed.
- **Committed in:** `c68b755`

**3. [Rule 2 - Missing critical functionality] The detail renderer test lives beside its module**
- **Found during:** Task 2 (test placement)
- **Issue:** the plan names templates.rs and ext.rs for tests, but `detail_field` is private to `query::detail`; testing the real function beats duplicating its logic in another module.
- **Fix:** a `#[cfg(test)] mod tests` in `query/detail.rs` with `field_renderer`-prefixed names so `cargo test -p sqlx-admin-core renderer` still selects them (it does - 10 tests).
- **Files modified:** `crates/sqlx-admin-core/src/query/detail.rs`
- **Verification:** the full suite and clippy pass; the test list above proves selection.
- **Committed in:** `c68b755`

---

**Total deviations:** 3 auto-fixed (1 blocking, 1 bug, 1 missing critical)
**Impact on plan:** All three are local correctness or test-placement fixes; no scope creep, and no file outside the plan's declared scope was touched.

## Issues Encountered

- The pre-commit HEAD guard describes `main` as protected, and this project has no `git.allow_default_branch_commits` override - but the orchestrator dispatched this plan as a sequential executor on the main working tree with `branching_strategy: none`, exactly as every earlier wave ran (all prior plan commits sit on `main`). Commits were therefore made on `main` as dispatched; the guard conflict is recorded here rather than self-routed around.
- `gsd_run` is not on `PATH`; the state/roadmap handlers were invoked through `/home/dzmitry/.config/opencode/gsd-core/bin/gsd_run` directly.
- Commit hooks rejected nothing this time; `rustfmt`, `clippy` and `commitlint` passed on both task commits.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- The extension surface is now complete for this phase: a developer registers `FieldRenderer::new(table, column, handler)` on `AdminConfig` and both list and detail pages honour it, with masking, NULL display and links intact.
- 07-07 owns the docs pass: `docs/extensibility.md` (field renderer API), `docs/frontend.md` (this slot decision) and the e2e parity cases.
- Remaining manual-only item: a browser pass of the renderer slot at 375/768/1024/1440 px in both themes (in 07-VALIDATION.md's manual table).

---

*Phase: 07-extensibility-custom-views-dashboards-and-row-actions*
*Completed: 2026-12-23*

## Self-Check: PASSED
