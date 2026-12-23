---
phase: 07-extensibility-custom-views-dashboards-and-row-actions
plan: 03
subsystem: ui
tags: [rust, askama, svg-charts, accessibility, dashboard-widgets, sqlx, extension-api]

# Dependency graph
requires:
  - phase: 07
    plan: 01
    provides: Html newtype, kit helpers, RenderContext and the Handler<T> identity convention
  - phase: 06
    provides: the shipped extension surface (CustomView, ViewContext, /views/{name})
provides:
  - ChartData/DataPoint/ChartKind with bar, line, sparkline and donut SVG plus an accessible data table
  - Widget/WidgetContext/WidgetOutput/WidgetSlot/WidgetSize and the declarative counter, counter_exact, link and badge constructors
  - AdminConfig widget registration (dashboard_widget, dashboard_widgets_value)
  - impl From<&WidgetContext> for RenderContext
  - Dashboard widget gathering in the dispatcher (after the home_view short-circuit)
  - WidgetView plus the top/main/side DashboardPage fields, the grid template and its styles
affects: [07-07 docs, any later dashboard or chart surface]

# Actuals (#2632) - same chars/4 scale as the plan estimate, measured from the realized diff.
actuals:
  tokens: 12256
  tasks: 3
  commits: 5

tech-stack:
  added: []
  patterns:
    - "One ChartData generates both the SVG geometry and the data table, so the visual and tabular forms cannot disagree"
    - "Declarative widgets build the same Widget as closure widgets: the grid renders WidgetOutput, never a markup branch"
    - "Widget table names are validated against the SchemaGraph snapshot before any SQL; a missing relation or pool renders a muted Html state"
    - "Dynamic SQL is wrapped in sqlx::AssertSqlSafe only around a graph-validated, quoted identifier"

key-files:
  created:
    - crates/sqlx-admin-core/src/ext/chart.rs
    - crates/sqlx-admin-core/src/ext/widget.rs
  modified:
    - crates/sqlx-admin-core/src/ext.rs
    - crates/sqlx-admin-core/src/ext/registry.rs
    - crates/sqlx-admin-core/src/config.rs
    - crates/sqlx-admin-core/src/panel.rs
    - crates/sqlx-admin-core/src/ui/templates.rs
    - crates/sqlx-admin-core/templates/dashboard.html
    - crates/sqlx-admin-core/assets/css/admin.css

key-decisions:
  - "Chart geometry uses presentation attributes (currentColor, opacity) instead of new CSS, so charts theme for free and admin.css only carries the grid"
  - "A counter validates the table through the graph before looking at the pool: an unknown relation says so even without a database"
  - "Widget accessors are slot_value()/size_value() - Rust forbids an accessor and a builder sharing one name, and the _value suffix matches AdminConfig"
  - "DashboardPage partitions WidgetOutput by slot in registration order; no widgets means no grid wrapper at all, keeping the old page byte-identical"
  - "The 768 px collapse uses a max-width query like the rest of admin.css; the one-column DOM order (top, main, side, index) is already the mobile-first reading order"
  - "The dashboard grid joins the 1440 px max-width cluster so widgets align with the cards below"

patterns-established:
  - "Chart contract: SVG role=img with a title, one shape per point from the same vector as the table rows"
  - "Widget contract: one async WidgetFn behind Handler<T>, producing WidgetOutput { title, slot, size, html }"

requirements-completed: [EXT-04]

coverage:
  - id: D1
    description: "Charts render inline SVG (bar, line, sparkline, donut) with an accessible data table generated from the same points; a zero-total donut shows the empty ring, empty data shows the documented sentence, and hostile labels stay escaped in both forms"
    requirement: EXT-04
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ext/chart.rs#ext::chart::tests"
        status: pass
    human_judgment: false
  - id: D2
    description: "Widgets register in order on the config, default to the main slot at medium size, run with a context carrying config/graph/pool/request/CSRF, and degrade to muted states without a pool or relation"
    requirement: EXT-04
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ext/widget.rs#ext::widget::tests"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/config.rs#config::tests::dashboard_widgets_register_in_order"
        status: pass
      - kind: integration
        ref: "crates/sqlx-admin-core/src/panel.rs#panel::tests::dashboard_widgets_run_on_the_built_in_dashboard"
        status: pass
      - kind: integration
        ref: "crates/sqlx-admin-core/src/panel.rs#panel::tests::a_home_view_short_circuits_before_the_widgets"
        status: pass
    human_judgment: false
  - id: D3
    description: "The dashboard renders widgets in their slot section in registration order, keeps the table index below the grid, and renders the pre-widget page when no widget is registered"
    requirement: EXT-04
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#ui::templates::tests::dashboard_widgets_render_in_their_slot_in_registration_order"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#ui::templates::tests::the_table_index_renders_below_the_widget_grid"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#ui::templates::tests::the_dashboard_without_widgets_is_unchanged"
        status: pass
    human_judgment: false
  - id: D4
    description: "The widget grid reads well at 375/768/1024/1440 px in both themes with every widget state (closure, counter, link, badges, chart)"
    requirement: EXT-04
    verification: []
    human_judgment: true
    rationale: "Responsive layout and visual quality need a browser; the workspace has no browser harness, so this stays in the manual-only table of 07-VALIDATION.md"

duration: 10min
completed: 2026-12-23
status: complete
plan_head_before: add3699fd3dc98961dc49227211c6ed908bc7bad
plan_head_after: ce66e03f2d3413c947b97e98ce64d746b6115f67
---

# Phase 7 Plan 03: Composable Dashboard Widgets and Accessible Charts Summary

**A widget registry (closure, counter, link, badge) rendering into a top/main/side dashboard grid around the intact table index, with SVG charts that carry their own accessible data table**

## Performance

- **Duration:** 10 min
- **Started:** 2026-12-23T08:27:29Z
- **Completed:** 2026-12-23T08:36:21Z
- **Tasks:** 3
- **Files modified:** 9 (2 created, 7 modified)

## Accomplishments

- `ext/chart.rs`: `ChartData`/`DataPoint`/`ChartKind` render bar, line, sparkline and donut as inline SVG (`role="img"`, `<title>`) plus a `<details>` data table generated from the same points - no new dependency. Flat scales fall back to the baseline / empty ring, never a NaN coordinate.
- `ext/widget.rs`: `Widget` registrations behind `Handler<T>` with `WidgetSlot`/`WidgetSize` placement, an owned `WidgetContext` (config, graph snapshot, pool, request, CSRF), and `WidgetOutput` as the one grid input. Declarative `counter` (approximate `reltuples`), `counter_exact`, `link` and `badges` constructors share the closure path.
- `AdminConfig::dashboard_widget` stores widgets in registration order; `impl From<&WidgetContext> for RenderContext` lets widgets render registered templates too.
- The dispatcher gathers widgets only after the `home_view` short-circuit, passing an owned schema snapshot so no read guard is held across a widget `await`; errors propagate.
- The dashboard template renders the top row, the two columns and then the unchanged full-width table index; the grid keeps the monochrome tokens through `.card`, collapses at 768 px and centers with the cards at 1440 px.

## Task Commits

Each task was committed atomically (TDD tasks carry a RED and a GREEN commit):

1. **Task 1: Chart kit: one data source drives SVG and the data table** - `deb1df0` (test, RED) then `027b4e8` (feat, GREEN)
2. **Task 2: Widget registration, context, declarative widgets and dispatch gathering** - `eb618f7` (test, RED) then `718475e` (feat, GREEN)
3. **Task 3: Dashboard grid: top/main/side widgets around the table index** - `ce66e03` (feat)

**Plan metadata:** the SUMMARY/STATE/ROADMAP commit that follows this file.

## TDD Gate Compliance

| Task | RED evidence | GREEN |
|------|--------------|-------|
| 1 | `deb1df0`: `cargo test -p sqlx-admin-core chart` -> FAILED, 0 passed / 6 failed (stub output; e.g. `a_bar_chart_renders_one_rect_per_point` on `matches("<rect").count() == 3`, `empty_data_renders_the_empty_state_sentence` on the missing sentence) | `027b4e8`: same command -> 6 passed |
| 2 | `eb618f7`: `cargo test -p sqlx-admin-core widget` -> FAILED, 4 passed / 5 failed (`a_closure_widget_defaults_to_main_and_medium`, `a_counter_without_a_pool_renders_the_muted_state`, `dashboard_widgets_register_in_order`, `dashboard_widgets_run_on_the_built_in_dashboard`, `a_widget_error_propagates_from_the_dashboard`) | `718475e`: same command -> 10 passed |

Semantic assessment: every failing target test ran and failed on the planned assertion (stub bodies / ignored builder inputs), not on setup, import or fixture faults; the tests that passed in RED were the already-correct plumbing (`WidgetContext` accessors, the `RenderContext` conversion, the `home_view` short-circuit, which is vacuous while no widget runs). No target test was missing, skipped or unexpectedly green.

Note on format: `cargo test` emits neither TAP nor JUnit, so no machine-readable RED record reached the evidence classifier; the RED commits and the outputs above are the durable record (the same limitation 07-01 recorded).

## Files Created/Modified

- `crates/sqlx-admin-core/src/ext/chart.rs` - `DataPoint`, `ChartData`, `ChartKind`, SVG geometry per kind, the data table, and the scale/format helpers; six unit tests
- `crates/sqlx-admin-core/src/ext/widget.rs` - `WidgetSlot`, `WidgetSize`, `WidgetContext`, `Widget`, `WidgetOutput`, declarative constructors, the counter body; six unit tests
- `crates/sqlx-admin-core/src/ext.rs` - chart/widget submodules and their public re-exports
- `crates/sqlx-admin-core/src/ext/registry.rs` - `impl From<&WidgetContext> for RenderContext`
- `crates/sqlx-admin-core/src/config.rs` - `widgets` field, `dashboard_widget`, `dashboard_widgets_value`, the order test
- `crates/sqlx-admin-core/src/panel.rs` - widget gathering after the home_view check, dashboard hand-off, four dispatcher tests
- `crates/sqlx-admin-core/src/ui/templates.rs` - `WidgetView`, the three `DashboardPage` fields, slot partition in `dashboard_page`, three render tests
- `crates/sqlx-admin-core/templates/dashboard.html` - the grid wrapper and per-slot sections above the unchanged table index
- `crates/sqlx-admin-core/assets/css/admin.css` - `.dashboard-grid`, `.dashboard-widgets*`, `.widget--large`, chart/widget body styles, the 768 px collapse, the 1440 px centering

## Decisions Made

- Chart geometry is expressed with SVG presentation attributes (`currentColor`, `opacity`) rather than new CSS: charts inherit both themes for free and `admin.css` only gains the grid and small body styles.
- A counter checks the graph first, then the pool: with no database, a graph-owned table says "Not connected to a database" while an unknown relation says "No table named ... in the schema" - which also proves no SQL was attempted for it.
- `Widget` accessors are `slot_value()`/`size_value()`: Rust rejects two inherent methods sharing a name, and the `_value` suffix follows the `AdminConfig` convention.
- The exact counter wraps only the graph-validated quoted identifier in `sqlx::AssertSqlSafe` (sqlx 0.9 refuses a non-literal SQL string otherwise), with the audit comment the codebase already uses in `audit.rs` and the test harness.
- `dashboard_page` partitions `WidgetOutput` into the three vectors; the grid wrapper renders only when at least one widget exists, so the pre-widget page stays byte-identical.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] sqlx 0.9 rejects the interpolated count query**
- **Found during:** Task 2 (counter body)
- **Issue:** `sqlx::query_scalar(&format!(...))` fails the `SqlSafeStr` bound ("dynamic SQL strings should be audited for possible injections").
- **Fix:** audited the single dynamic part (a `TableId::quoted` identifier already validated against the graph) and wrapped it in `sqlx::AssertSqlSafe`, matching `query/audit.rs`.
- **Files modified:** `crates/sqlx-admin-core/src/ext/widget.rs`
- **Verification:** `cargo test -p sqlx-admin-core widget` + clippy.
- **Committed in:** `718475e`

**2. [Rule 3 - Blocking] Workspace lints on the new code**
- **Found during:** Tasks 1-2
- **Issue:** `clippy::arithmetic_side_effects` on a `usize` index calculation, `clippy::default_numeric_fallback` on unsuffixed float literals, and the style lints on the first draft.
- **Fix:** `saturating_add` in the test helper, `_f64` suffixes on every float literal, `cargo fmt`.
- **Files modified:** `crates/sqlx-admin-core/src/ext/chart.rs`
- **Verification:** `cargo clippy --workspace --all-targets --all-features -- -D warnings` clean.
- **Committed in:** `deb1df0` (saturating add) and `027b4e8` (suffixes)

**3. [Rule 1 - Bug] The no-pool counter test used an empty graph**
- **Found during:** Task 2 (GREEN run)
- **Issue:** the test rendered "No table named" because the graph was empty, not the intended "Not connected" muted state.
- **Fix:** gave the test a graph owning `public.users`; the graph-before-pool ordering is now covered by its own test.
- **Files modified:** `crates/sqlx-admin-core/src/ext/widget.rs`
- **Verification:** `cargo test -p sqlx-admin-core widget` -> 10 passed.
- **Committed in:** `718475e`

---

**Total deviations:** 3 auto-fixed (2 blocking, 1 bug)
**Impact on plan:** All fixes keep the planned behavior under the real toolchain and lint policy. No scope creep; no file outside the plan's scope was touched.

## Issues Encountered

- The plan names both `slot()`/`size()` builders and `slot()`/`size()` accessors; Rust forbids duplicate inherent method names. The builders keep the planned names, the accessors became `slot_value()`/`size_value()`.
- The live open-ui reference could not be fetched (`webfetch` is denied in this environment); the open-ui rules already recorded in `docs/interactions.md` were used instead. The grid is a layout-only surface - no new interaction - so the recorded disciplines (anchor stability, no motion without meaning) apply unchanged.
- `gsd_run` is not on `PATH`; the state/roadmap handlers were invoked through `/home/dzmitry/.config/opencode/gsd-core/bin/gsd_run` directly.
- `docs/frontend.md` is deliberately untouched: per the plan, 07-07's docs task owns the durable record of the grid decisions.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- The widget registry and chart kit are ready for the docs page (07-07) and for any later dashboard surface: register on `AdminConfig`, return `Html` from the handler, place with `.slot(...).size(...)`.
- The responsive grid at 375/768/1024/1440 px and the visual settle of each widget state remain in the manual-only table of 07-VALIDATION.md.

---

*Phase: 07-extensibility-custom-views-dashboards-and-row-actions*
*Completed: 2026-12-23*

## Self-Check: PASSED

All created files and all five task commits verified present.
