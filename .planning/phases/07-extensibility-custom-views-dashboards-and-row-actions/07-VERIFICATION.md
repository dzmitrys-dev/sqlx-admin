---
phase: 07-extensibility-custom-views-dashboards-and-row-actions
verified: 2026-12-23T10:04:33Z
status: human_needed
score: 37/41 must-haves verified
covered_files:
  - ".planning/phases/07-extensibility-custom-views-dashboards-and-row-actions/07-01-PLAN.md"
  - ".planning/phases/07-extensibility-custom-views-dashboards-and-row-actions/07-01-SUMMARY.md"
  - ".planning/phases/07-extensibility-custom-views-dashboards-and-row-actions/07-02-PLAN.md"
  - ".planning/phases/07-extensibility-custom-views-dashboards-and-row-actions/07-02-SUMMARY.md"
  - ".planning/phases/07-extensibility-custom-views-dashboards-and-row-actions/07-03-PLAN.md"
  - ".planning/phases/07-extensibility-custom-views-dashboards-and-row-actions/07-03-SUMMARY.md"
  - ".planning/phases/07-extensibility-custom-views-dashboards-and-row-actions/07-04-PLAN.md"
  - ".planning/phases/07-extensibility-custom-views-dashboards-and-row-actions/07-04-SUMMARY.md"
  - ".planning/phases/07-extensibility-custom-views-dashboards-and-row-actions/07-05-PLAN.md"
  - ".planning/phases/07-extensibility-custom-views-dashboards-and-row-actions/07-05-SUMMARY.md"
  - ".planning/phases/07-extensibility-custom-views-dashboards-and-row-actions/07-06-PLAN.md"
  - ".planning/phases/07-extensibility-custom-views-dashboards-and-row-actions/07-06-SUMMARY.md"
  - ".planning/phases/07-extensibility-custom-views-dashboards-and-row-actions/07-07-PLAN.md"
  - ".planning/phases/07-extensibility-custom-views-dashboards-and-row-actions/07-07-SUMMARY.md"
  - "README.md"
  - "crates/sqlx-admin-core/assets/css/admin.css"
  - "crates/sqlx-admin-core/assets/js/admin.js"
  - "crates/sqlx-admin-core/src/config.rs"
  - "crates/sqlx-admin-core/src/ext.rs"
  - "crates/sqlx-admin-core/src/ext/chart.rs"
  - "crates/sqlx-admin-core/src/ext/kit.rs"
  - "crates/sqlx-admin-core/src/ext/registry.rs"
  - "crates/sqlx-admin-core/src/ext/widget.rs"
  - "crates/sqlx-admin-core/src/panel.rs"
  - "crates/sqlx-admin-core/src/query/audit.rs"
  - "crates/sqlx-admin-core/src/query/detail.rs"
  - "crates/sqlx-admin-core/src/query/list.rs"
  - "crates/sqlx-admin-core/src/query/primary_key.rs"
  - "crates/sqlx-admin-core/src/route.rs"
  - "crates/sqlx-admin-core/src/ui/templates.rs"
  - "crates/sqlx-admin-core/templates/action.html"
  - "crates/sqlx-admin-core/templates/dashboard.html"
  - "crates/sqlx-admin-core/templates/detail.html"
  - "crates/sqlx-admin-core/templates/layout.html"
  - "crates/sqlx-admin-core/templates/list.html"
  - "crates/sqlx-admin-core/tests/ext.rs"
  - "crates/sqlx-admin-e2e/src/lib.rs"
  - "crates/sqlx-admin-e2e/tests/actix.rs"
  - "crates/sqlx-admin-e2e/tests/axum.rs"
  - "crates/sqlx-admin-e2e/tests/parity.rs"
  - "docs/extensibility.md"
  - "docs/frontend.md"
  - "docs/interactions.md"
  - "docs/llms.txt"
  - "examples/axum-saas-demo/src/main.rs"
  - "llms.txt"
covered_digest: "v4:sha256:fc440182f1a7060284a5d64b466a3381a55b2c39ece5db952b9c77a2431c72fd"
behavior_unverified: 4
overrides_applied: 0
behavior_unverified_items:
  - truth: "A danger row action arms on first activation and commits on the second"
    test: "Open a list page with a danger row action, click it once, then click it again."
    expected: "First click swaps the label to the armed label and presses nothing; second click submits the form / follows the link exactly once."
    why_human: "Alpine.js state transition in a real browser - the workspace has no JavaScript test harness (package.json only carries lint scripts); the Rust render tests prove the bindings are emitted, not that they behave."
  - truth: "At most one danger control is armed at a time across the page, the record Delete arm included"
    test: "Arm a danger row action, then arm the record Delete control (and vice versa)."
    expected: "Arming one disarms the other; never two armed controls at once."
    why_human: "Runtime invariant of the shared `armedAction` Alpine store; handler ordering (document-level outside handlers) can only be observed in a browser."
  - truth: "Escape, a click outside and focus loss all disarm"
    test: "Arm a danger control, then press Escape / click elsewhere / move focus away - once per route."
    expected: "The armed state and the announcement reset on each of the three routes, and an outside click on an unarmed wrapper never disarms a different control."
    why_human: "Browser event handling; the bindings exist in action.html and detail.html but no automated test drives them."
  - truth: "The armed label swap is announced once through a live region"
    test: "With a screen reader, arm and disarm a danger control."
    expected: "The armed message is announced once per arm (not repeatedly), and the region is silent when idle."
    why_human: "Screen-reader output cannot be asserted from the codebase; the live region (`role=\"status\"`, `.sr-only`) and the store announcement are present, but AT behavior needs a human."
human_verification:
  - test: "Armed danger row action and Delete: tap arms, second tap commits, Escape/outside click/focus loss disarm, only one armed control at a time, announcement read once by a screen reader"
    expected: "Two-tap commit with no second confirm dialog; label/colour swap in place; single armed control page-wide; live region announced once"
    why_human: "JavaScript/browser behavior with no JS test harness in the workspace; also covers the screen-reader exposure of the visually hidden live region"
  - test: "Widget grid at 375/768/1024/1440 px in both themes with every widget state (closure, counter, link, badges, chart)"
    expected: "Top row full width, main/side columns above 768 px, one column below; no overflow or contrast regressions"
    why_human: "Responsive layout and visual quality need a real browser"
  - test: "Bulk selection column and bulk bar at the four breakpoints in both themes; checkbox touch targets; select-all indeterminate state; disabled buttons at zero selected"
    expected: "Readable bar, usable 44x44 targets on coarse pointers, correct counts and disabled states"
    why_human: "Visual/interaction quality has no browser harness here"
  - test: "Field-renderer slot on list and detail pages across every cell state (renderer, default, NULL, link, JSON, masked) at the four breakpoints in both themes"
    expected: "Registered HTML replaces only its cell, everything else renders as before"
    why_human: "Visual quality needs a browser"
  - test: "Read docs/extensibility.md against crates/sqlx-admin-core/src/ext.rs for prose accuracy"
    expected: "Every documented helper, context method and rule exists as described"
    why_human: "Reading judgment; markdownlint only proves structure"
---

# Phase 7: Extensibility: custom views, dashboards and row actions Verification Report

**Phase Goal:** Extend the shipped extension API with the refinements the user decided: inline arm confirmation for danger row actions, a view toolkit with a template registry, dashboard widgets and accessible charts, a layered write API on ActionContext, bulk actions and custom field renderers - documented and parity-tested on both frameworks.
**Verified:** 2026-12-23T10:04:33Z
**Status:** human_needed
**Re-verification:** No - initial verification

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | A custom view handler can read the panel configuration and the schema graph | ✓ VERIFIED | `ViewContext::{config,graph}` accessors (`ext.rs:291,297`); the single construction site passes `config.clone()`/`graph.clone()` (`panel.rs:128-138`); test `ext_custom_view_renders_escaped_html` asserts both |
| 2 | Kit-built text is escaped exactly once and raw markup is explicit | ✓ VERIFIED | `Html::text` runs `askama::filters::escape(_, Html)`; `Html::raw` is the only trusted door (`ext/kit.rs:27-44`); kit escaping tests cover tags, quotes and ampersands |
| 3 | Sections compose in registration order into one page | ✓ VERIFIED | `Page::render` iterates insertion order (`ext/kit.rs:136-150`); test `sections_compose_in_registration_order` |
| 4 | A registered Askama template renders by name with the request context | ✓ VERIFIED | `TemplateEntry` factory closure + `RenderContext` snapshot (`ext/registry.rs:131-164`); `ViewContext::render_template` (`ext.rs:335`); registry test renders `Hello` with context values |
| 5 | An unknown template name is a typed error, never a panic | ✓ VERIFIED | `AdminError::Internal { message: "no template registered under ..." }` (`ext.rs:338-343`); registry test asserts the error variant |
| 6 | A panel with custom views but no tables still renders its sidebar | ✓ VERIFIED | `nav_is_empty = nav_items.is_empty()` (`panel.rs:127`); the dispatcher test asserts `/admin/views/toolkit` in the body with an empty graph |
| 7 | A danger row action arms on first activation and commits on the second | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | `armedAction` store + component `tap()` exist (`admin.js:87-118`); no JS test harness exercises the transition |
| 8 | At most one danger control is armed at a time across the page, the record Delete arm included | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | Single `current` id in the store; `recordActions` reads `isArmed("record-delete")` (`admin.js:128`); runtime invariant not tested |
| 9 | Escape, a click outside and focus loss all disarm | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | `@keydown.escape.window`, `@click.outside`, `@focusout` in `action.html` and `detail.html:30`; browser behavior untested |
| 10 | A neutral action never arms | ✓ VERIFIED | `arm = action.style() == ActionStyle::Danger` (`templates.rs:91`); wrapper emitted only under `{% if action.arm %}`; test `neutral_actions_render_without_arm_bindings` |
| 11 | Without JavaScript the action still submits or navigates | ✓ VERIFIED | The real `<form method="post">` (with `_csrf`) and the real `<a href>` remain the controls; the confirm handling is a JS enhancement (`data-confirm`), so a no-JS browser submits/navigates without it |
| 12 | The armed label swap is announced once through a live region | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | `arm()` sets the announcement once (`admin.js:72-80`); `role="status"` region bound with `x-text` (`layout.html:76`); no runtime/AT test |
| 13 | The live region is visually hidden while remaining exposed to assistive technology | ✓ VERIFIED | `.sr-only` utility (`admin.css:801`) applied to the polite `role="status"` span; AT exposure is covered by the human screen-reader item |
| 14 | A registered widget handler runs and its HTML appears on the dashboard | ✓ VERIFIED | Dispatcher test `dashboard_widgets_run_on_the_built_in_dashboard` (passes in the core suite) |
| 15 | Widgets render in registration order | ✓ VERIFIED | `dashboard_widgets_register_in_order` (config) and `dashboard_widgets_render_in_their_slot_in_registration_order` (templates) |
| 16 | Declarative counter widgets show a muted not-connected state without a pool | ✓ VERIFIED | `counter_body` validates graph then checks pool (`ext/widget.rs`); test `a_counter_without_a_pool_renders_the_muted_state` |
| 17 | Charts render inline SVG plus an accessible data table from the same data | ✓ VERIFIED | `ChartData::render` emits `svg role="img"` + `<title>` + `<details>` table from the same `points` (`ext/chart.rs:77-103`); six chart tests (shape counts, shared data, hostile label, zero-total donut, empty state) |
| 18 | The table index stays visible below the widget grid | ✓ VERIFIED | `dashboard.html` renders the grid (lines 12-31) before `<ul class="table-index">` (line 43); test `the_table_index_renders_below_the_widget_grid` |
| 19 | home_view still replaces the whole dashboard | ✓ VERIFIED | Gathering runs only after the `home_view` short-circuit (`panel.rs:227-235`); tests `the_home_view_replaces_the_dashboard`, `a_home_view_short_circuits_before_the_widgets` |
| 20 | ctx.write commits on Ok and rolls back on Err | ✓ VERIFIED | `write_in_transaction` commits/rolls back (`ext.rs:1379-1398`); DB test `write_commits_on_ok_and_rolls_back_on_err` passes |
| 21 | Every write helper rejects read-only mode, even from a GET action | ✓ VERIFIED | `authorize_write` checks read-only first (`ext.rs:725-737`); unit `read_only_wins_over_the_method_gate`; DB `a_get_action_cannot_write` asserts the 403 and unchanged row |
| 22 | Every state-changing helper is unreachable from a request the dispatcher did not admit as POST | ✓ VERIFIED | POST-only after read-only in every helper and free function; unit `write_refuses_a_get_action`; DB test asserts 405 on a writable panel |
| 23 | Typed create/update/delete write exactly one audit row in the same transaction | ✓ VERIFIED | Typed ops delegate to `query::write::{create,update,delete}_record` with `AuditContext`; DB test `typed_create_writes_one_attributed_audit_row` |
| 24 | The audit row's actor comes from the request, never from a handler argument | ✓ VERIFIED | `audit_in_transaction` receives `ctx.actor()` (request) (`ext.rs:699-723`); DB `audit_helper_writes_one_attributed_masked_row` asserts actor `ada` |
| 25 | A masked column cannot be written through the typed API | ✓ VERIFIED | `reject_masked_write` runs before the pool (`ext.rs:747-765`); unit + DB `masked_update_is_rejected` (403, stored value unchanged) |
| 26 | form_fields and parse_form round-trip the tri-state values | ✓ VERIFIED | `form_fields`/`record_fields`/`parse_form` (`ext.rs:794-825`); DB `form_round_trip` and unit `parse_form_reads_the_tri_state_values` |
| 27 | Selecting rows and pressing a bulk action submits every checked primary key with the CSRF token | ✓ VERIFIED | External `#bulk-form` with `_csrf` and `form="bulk-form"` checkboxes (`list.html:70-105`); DB-less panel test proves the handler sees both keys |
| 28 | The bulk route is POST-only; a GET answers 405 with Allow: POST | ✓ VERIFIED | `allowed_methods` returns POST for `BulkAction` (`route.rs:101`); tests `bulk_action_is_post_only`, `bulk_action_route_rejects_get_with_allow_post`; e2e case |
| 29 | An unknown bulk action is a 404 and an unknown table renders the not-found page | ✓ VERIFIED | Panel branch resolves table then action; tests `an_unregistered_bulk_action_is_404`, `a_bulk_action_on_an_unknown_table_renders_not_found` |
| 30 | Every submitted key is decoded and arity-checked before the handler runs | ✓ VERIFIED | Decode/dedupe/arity in the bulk branch before `registered.run`; tests `an_undecodable_bulk_key_is_a_typed_400`, `an_arity_mismatch_is_a_typed_400_naming_the_expected_count` |
| 31 | Read-only mode hides bulk actions and the dispatcher rejects them | ✓ VERIFIED | `visible_bulk_actions_for` + `bulk_action_is_rejected_in_read_only_mode`; config test `bulk_actions_register_per_table` |
| 32 | The handler receives all selected keys in submission order | ✓ VERIFIED | `bulk_action_runs_with_every_selected_key_in_submission_order`; dedupe test keeps the first position |
| 33 | A renderer registered for one table and column replaces only that cell's content | ✓ VERIFIED | `CellView::for_cell` overlays only a matching pair (`templates.rs:162-177`); tests `field_renderer_sets_the_cell_html_only_for_the_matching_column`, `field_renderer_renders_the_custom_html_in_one_column_only` |
| 34 | Every other cell keeps the default rendering | ✓ VERIFIED | `From<Cell>` stays the base path; `field_renderer_for_matches_only_the_registered_pair` |
| 35 | Renderer output is Html: escaped by construction unless the renderer opts into raw | ✓ VERIFIED | `FieldRenderer::run` returns `Html`; test `field_renderer_output_is_escaped_unless_raw` |
| 36 | A renderer never sees a masked value - masking runs first | ✓ VERIFIED | `mask_cells` before `for_cell` (`list.rs:105-111`) and before the detail lookup (`detail.rs:59,125`); test `field_renderer_never_sees_a_masked_value` |
| 37 | The detail page and the list page use the same renderer lookup | ✓ VERIFIED | Both call `config.field_renderer_for(table.id().name(), column.name())`; detail tests `field_renderer_builds_the_detail_html_from_the_masked_cell` and `field_renderer_leaves_unregistered_detail_fields_unrendered` |
| 38 | The docs describe the shipped extension API, not the pre-phase one | ✓ VERIFIED | `docs/extensibility.md` has toolkit/registry/widgets/row-action/write-API/bulk/renderer sections written against source (spot-checked: `WidgetContext::render_template` exists at `ext/widget.rs:156`); the old "no audit rows" paragraph is gone; `npm run lint` passes |
| 39 | The Axum demo exercises the kit, a dashboard widget, a write-helper action and a field renderer, and it compiles | ✓ VERIFIED | `main.rs` uses `Page::new`/`schema_table`/`Widget::counter`/`ctx.update`/`BulkAction::new`/`FieldRenderer::new`; `cargo build -p axum-saas-demo` succeeds |
| 40 | The shared e2e tables cover a registered custom view, the widget dashboard and the row-action/bulk routes without a database, and a field renderer with real rows, identically on Axum and Actix, with each case labeled by what it actually proves | ✓ VERIFIED | Cases in `e2e/src/lib.rs:145-170` with per-case comments; `cargo test -p sqlx-admin-e2e` (with DATABASE_URL) passes 2/2 in parity, axum and actix |
| 41 | The e2e oracle, both adapter panels and the DB-backed panels run the same extension config | ✓ VERIFIED | `extension_config()` used by `core_response`/`core_response_db` (`e2e/src/lib.rs:273,290`) and by the no-DB and DB-backed panels in all three test files |

**Score:** 37/41 truths verified (4 present, behavior-unverified)

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `crates/sqlx-admin-core/src/ext/kit.rs` | Html newtype, Page composer, design-system helpers | ✓ VERIFIED | `Html`, `BadgeTone`, `Page`, `card`, `badge`, `toolbar`, `schema_table` + tests |
| `crates/sqlx-admin-core/src/ext/registry.rs` | RenderContext and named template registry | ✓ VERIFIED | `RenderContext` (+ both `From` impls), `TemplateEntry` + tests |
| `crates/sqlx-admin-core/src/ext.rs` | Extended ViewContext (config, graph, page_html, section, render_template) | ✓ VERIFIED | All five present; re-exports `Html`, `RenderContext`, `TemplateEntry` |
| `crates/sqlx-admin-core/src/config.rs` | Template registration and first-match lookup | ✓ VERIFIED | `template`, `templates_value`, `template_named` (first wins, documented) |
| `crates/sqlx-admin-core/templates/action.html` | Arm-enabled markup for GET links and POST forms | ✓ VERIFIED | Wrapper + data attributes + all three disarm routes, danger branch only |
| `crates/sqlx-admin-core/assets/js/admin.js` | ArmedAction store/component; recordActions sources armed state from the store | ✓ VERIFIED | Store at line 66, component at 87, `recordActions` at 128/147/162 |
| `crates/sqlx-admin-core/templates/detail.html` | Record Delete arm wired to the shared store with outside-click and focus-loss cancel | ✓ VERIFIED | `@click.outside="cancel()"` and `@focusout="busy || cancel()"` on `.record-actions` |
| `crates/sqlx-admin-core/src/ui/templates.rs` | ActionView arm fields | ✓ VERIFIED | `id`, `armed_label`, `arm` fields + render tests |
| `crates/sqlx-admin-core/src/ext/widget.rs` | Widget registration, contexts, declarative widgets, output, slots, sizes | ✓ VERIFIED | All types and constructors present; graph-before-SQL counter body |
| `crates/sqlx-admin-core/src/ext/chart.rs` | ChartData and SVG bar/line/sparkline/donut with accessible table | ✓ VERIFIED | All kinds, guarded scales, shared data source + tests |
| `crates/sqlx-admin-core/templates/dashboard.html` | Top/main/side widget grid around the table index | ✓ VERIFIED | Grid at lines 12-31, table index at 43 |
| `crates/sqlx-admin-core/src/query/audit.rs` | Public transactional audit entry helper | ✓ VERIFIED | `record_audit_entry` at line 113 |
| `crates/sqlx-admin-core/tests/ext.rs` | DB-backed proof of commit/rollback, gates, audit attribution | ✓ VERIFIED | 526 lines, 7 tests, all pass with PostgreSQL |
| `crates/sqlx-admin-core/src/route.rs` | Route::BulkAction and the actions second-segment reservation | ✓ VERIFIED | Variant, parse arm before edit/delete, POST-only methods, module doc + tests |
| `crates/sqlx-admin-core/templates/list.html` | Selection column, bulk form, per-action buttons | ✓ VERIFIED | `#bulk-form`, `formaction`, `name="pk"`, select-all, count span |
| `crates/sqlx-admin-core/src/ext.rs` (FieldRenderer) | FieldRenderer registration type | ✓ VERIFIED | `FieldRenderer` at line 1282, handler behind `Handler<T>` |
| `crates/sqlx-admin-core/src/ui/templates.rs` (renderer) | CellView::for_cell and DetailField html field | ✓ VERIFIED | `for_cell` at 162; `DetailField::html` at 486 |
| `docs/extensibility.md` | The extension API reference for the phase | ✓ VERIFIED | 9 sections matching the shipped surface |
| `docs/frontend.md` | Widget grid and arm design record | ✓ VERIFIED | Arm states/tokens, grid mapping, selection/bulk bar, renderer slot |
| `examples/axum-saas-demo/src/main.rs` | Compile-checked usage of every new surface | ✓ VERIFIED | Kit, widget, typed write, bulk action, field renderer; builds |
| `crates/sqlx-admin-e2e/src/lib.rs` | One shared extension config for the oracle and both adapters | ✓ VERIFIED | `extension_config()` at line 79, used everywhere |

### Key Link Verification

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| `ext.rs` | `ext/kit.rs` | `ViewContext::page_html` takes `Html` | WIRED | `page_html(content: Html)` delegates to `self.page(&String::from(content))` |
| `panel.rs` | `ext.rs` | The single `ViewContext::new` construction site | WIRED | Only call site is `run_custom_view` (`panel.rs:128`) |
| `config.rs` | `ext/registry.rs` | `template_named` lookup | WIRED | `render_template` resolves through `config.template_named(name)` |
| `templates/action.html` | `assets/js/admin.js` | `x-data="armedAction"` + data attributes | WIRED | `data-action-id`, `data-armed-label`, `data-idle-label` consumed in `init()` |
| `ui/templates.rs` | `templates/action.html` | ActionView arm fields consumed by the partial | WIRED | `action.arm`, `action.id`, `action.armed_label` all rendered |
| `panel.rs` | `ext/widget.rs` | Dashboard branch gathers `WidgetOutput` before rendering | WIRED | `gather_dashboard_widgets` awaits `widget.run(...)` after the `home_view` check |
| `ext/widget.rs` | `ext/registry.rs` | `impl From<&WidgetContext> for RenderContext` | WIRED | `registry.rs:58-70` clones every field including the CSRF token |
| `templates/dashboard.html` | `ui/templates.rs` | Precomputed `WidgetView` fields | WIRED | `top_widgets`/`main_widgets`/`side_widgets` sections |
| `ext.rs` | `query/write.rs` | Typed operations delegate to `create_record`/`update_record`/`delete_record` | WIRED | `create`/`update`/`delete` at `ext.rs:747-790` |
| `ext.rs` | `query/audit.rs` | The audit helper writes in the caller's transaction | WIRED | `audit_in_transaction` → `record_audit_entry` |
| `panel.rs` | `ext.rs` | `ActionContext::new` passes the cloned schema graph | WIRED | `panel.rs:434-444` (last argument `graph.clone()`) |
| `route.rs` | `panel.rs` | The `Route::BulkAction` dispatch branch | WIRED | `panel.rs:447` |
| `templates/list.html` | `ext.rs` | Checkboxes carry the encoded key into the bulk form | WIRED | `name="pk" value="{{ key }}" form="bulk-form"` |
| `query/list.rs` | `ui/templates.rs` | `CellView::for_cell(...)` after masking | WIRED | mask at `list.rs:105`, cell mapping at 111 |
| `query/detail.rs` | `ui/templates.rs` | Detail renderer lookup after masking | WIRED | `detail_field` uses `field_renderer_for` on the masked cell |
| `tests/parity.rs` | `e2e/src/lib.rs` | Panel factory uses `extension_config()` | WIRED | Also axum.rs/actix.rs, no-DB and DB-backed |
| `examples/axum-saas-demo/src/main.rs` | `ext/kit.rs` | Insights view builds kit HTML | WIRED | `Page::new()...schema_table(ctx.graph(), "users")?` |

### Data-Flow Trace (Level 4)

| Artifact | Data Variable | Source | Produces Real Data | Status |
|----------|---------------|--------|--------------------|--------|
| Dashboard widgets | `Vec<WidgetOutput>` | `Widget::run` handlers; counters query PostgreSQL (`reltuples`/`count(*)`) via the graph-validated identifier | Yes | ✓ FLOWING |
| List cells | `CellView::html` | Decoded + masked `Cell` through the registered renderer | Yes | ✓ FLOWING |
| Detail fields | `DetailField::html` | Masked cell through `field_renderer_for` | Yes | ✓ FLOWING |
| Bulk dispatch | `keys: Vec<PrimaryKey>` | `pk` form pairs decoded by the `PrimaryKey` codec | Yes | ✓ FLOWING |
| Charts | `points` | Developer-supplied data; one vector drives SVG and table | Yes | ✓ FLOWING |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Core suite incl. DB-backed ext and arm/bulk/widget/registry render tests | `DATABASE_URL=... cargo test -p sqlx-admin-core --all-features` | 258 lib + 43 query + 7 ext + 7 introspection + 7 contract + 3 doctests, 0 failed | ✓ PASS |
| Dual-framework parity table | `DATABASE_URL=... cargo test -p sqlx-admin-e2e` | 2 + 2 + 2 passed (parity, axum, actix) | ✓ PASS |
| Full workspace | `DATABASE_URL=... cargo test --workspace --all-features` | All targets passed, 0 failed | ✓ PASS |
| Demo compiles | `cargo build -p axum-saas-demo` | `Finished dev profile` | ✓ PASS |
| Lint gates | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | No warnings | ✓ PASS |
| Formatting | `cargo fmt --all --check` | Clean | ✓ PASS |
| Docs/config/JS/CSS/HTML lint | `npm run lint` | markdownlint, stylelint, eslint, htmlhint all clean | ✓ PASS |
| JS arm runtime behavior | - | No JavaScript test harness exists (`package.json` has lint scripts only) | ? SKIP - routed to human verification |

### Probe Execution

No probes are declared or implied by this phase's plans or summaries (no `scripts/*/tests/probe-*.sh`, no PASS-marker probe contract) - not applicable.

### Requirements Coverage

| Requirement | Source Plan | Description | Status | Evidence |
|-------------|-------------|-------------|--------|----------|
| DATA-02 | 07-02, 07-04, 07-05, 07-07 | Bulk actions and custom row actions | ✓ SATISFIED | Arm UX markup + store, layered write API with DB-backed proofs, bulk route/dispatch/UI, e2e parity cases |
| EXT-02 | 07-01, 07-06, 07-07 | Plugin system and custom field renderers | ✓ SATISFIED | View toolkit + template registry, field renderers on list/detail after masking, documented and demoed |
| EXT-04 | 07-03, 07-07 | Dashboard widgets and charts | ✓ SATISFIED | Widget registry, declarative widgets, accessible SVG charts, grid around the table index, documented and demoed |

All three IDs are present in `.planning/REQUIREMENTS.md` (v2 list, promoted by this phase) and are claimed by at least one plan. Note: the REQUIREMENTS.md traceability table has no Phase 7 rows because the v2 IDs were never entered into it - informational only, the ROADMAP phase entry maps them.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| - | - | None - no TBD/FIXME/XXX markers in any phase-modified file; no stub returns in the new surfaces | - | - |

### Human Verification Required

#### 1. Armed danger row action and Delete

**Test:** Open a list page with a danger row action; click once, click again; then repeat pressing Escape, clicking outside and moving focus. Arm a row action, then try to arm the record Delete control. With a screen reader, arm and disarm.
**Expected:** The first click only arms (label swaps, armed pill, `aria-pressed` true, nothing submitted); the second commits exactly once with no second confirm dialog; each of the three routes disarms; only one danger control is ever armed; the armed message is announced once through the hidden live region.
**Why human:** It is an Alpine.js browser state machine; the workspace has no JS test harness, and screen-reader output needs a person.

#### 2. Widget grid responsiveness

**Test:** With widgets registered, resize the dashboard through 375/768/1024/1440 px in both themes.
**Expected:** Top row full width, main/side columns above 768 px, single column below; no overflow, contrast regressions or misplacement.
**Why human:** Responsive layout and visual quality need a browser.

#### 3. Bulk selection column and bulk bar

**Test:** Open a list page with a bulk action at the four breakpoints in both themes; check rows, use select-all (checked and indeterminate), inspect zero-selection disabled state; try touch targets on a coarse pointer.
**Expected:** Readable bar, working count, disabled buttons at zero selected, usable 44x44 targets.
**Why human:** Visual/interaction quality; no browser harness.

#### 4. Field-renderer slot

**Test:** Open a list and a detail page with a renderer registered; inspect renderer, default, NULL, link, JSON and masked cells at the four breakpoints in both themes.
**Expected:** Only the registered cell changes; every other state renders as before.
**Why human:** Visual quality needs a browser.

#### 5. Documentation accuracy sign-off

**Test:** Read `docs/extensibility.md` against `crates/sqlx-admin-core/src/ext.rs`.
**Expected:** Every helper, context method and rule documented exists as described.
**Why human:** Reading judgment; the lint only proves structure.

### Gaps Summary

No gaps. Every must-have artifact exists, is substantive, is wired, and carries real data; all 41 must-have truths are either verified by passing automated tests or (4 of them) present-and-wired with behavior that only a browser/screen reader can exercise. The full workspace test suite, e2e parity on both frameworks, the demo build, clippy, fmt and the docs/config linters all pass. The phase is complete pending the manual checks above.

---

_Verified: 2026-12-23T10:04:33Z_
_Verifier: the agent (gsd-verifier)_
