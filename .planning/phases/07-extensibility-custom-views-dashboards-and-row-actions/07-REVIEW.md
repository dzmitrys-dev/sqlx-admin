---
phase: 07-extensibility-custom-views-dashboards-and-row-actions
reviewed: 2026-12-23T09:54:24Z
depth: deep
files_reviewed: 31
files_reviewed_list:
  - README.md
  - crates/sqlx-admin-core/assets/css/admin.css
  - crates/sqlx-admin-core/assets/js/admin.js
  - crates/sqlx-admin-core/src/config.rs
  - crates/sqlx-admin-core/src/ext.rs
  - crates/sqlx-admin-core/src/ext/chart.rs
  - crates/sqlx-admin-core/src/ext/kit.rs
  - crates/sqlx-admin-core/src/ext/registry.rs
  - crates/sqlx-admin-core/src/ext/widget.rs
  - crates/sqlx-admin-core/src/panel.rs
  - crates/sqlx-admin-core/src/query/audit.rs
  - crates/sqlx-admin-core/src/query/detail.rs
  - crates/sqlx-admin-core/src/query/list.rs
  - crates/sqlx-admin-core/src/route.rs
  - crates/sqlx-admin-core/src/ui/templates.rs
  - crates/sqlx-admin-core/templates/action.html
  - crates/sqlx-admin-core/templates/dashboard.html
  - crates/sqlx-admin-core/templates/detail.html
  - crates/sqlx-admin-core/templates/layout.html
  - crates/sqlx-admin-core/templates/list.html
  - crates/sqlx-admin-core/tests/ext.rs
  - crates/sqlx-admin-e2e/src/lib.rs
  - crates/sqlx-admin-e2e/tests/actix.rs
  - crates/sqlx-admin-e2e/tests/axum.rs
  - crates/sqlx-admin-e2e/tests/parity.rs
  - docs/extensibility.md
  - docs/frontend.md
  - docs/interactions.md
  - docs/llms.txt
  - examples/axum-saas-demo/src/main.rs
  - llms.txt
findings:
  critical: 1
  warning: 5
  info: 6
  total: 12
  necessity: 2
status: issues_found
---

# Phase 07: Code Review Report

**Reviewed:** 2026-12-23T09:54:24Z
**Depth:** deep
**Files Reviewed:** 31
**Status:** issues_found

## Summary

Phase 07 adds the extension surface: custom views, the HTML kit, the template registry, dashboard widgets and SVG charts, bulk actions, the layered write API, field renderers and the two-tap arm for danger actions. The security-critical core holds up under adversarial reading: every new identifier that reaches SQL is graph-validated and quoted (`ext/widget.rs:353-381`, `query/audit.rs:81-98,190-207`), every new POST surface runs read-only then HMAC CSRF before touching the body (`panel.rs:406-513,724-739`), the masked-column rule is shared by the CRUD pages and the extension write helpers (`ext.rs:1341-1362`), and audit attribution/redaction never come from handler arguments (`query/audit.rs:113-154`). The workspace builds, `cargo test --workspace --all-features` (with PostgreSQL) is green, and clippy/fmt and the npm linters pass.

The defects found are in the presentation contract, not the data path. The most serious is an inline `confirm()` handler that puts HTML-escaped text into a JavaScript string: an apostrophe silently disables the confirmation on destructive bulk/row actions, and a confirm message that embeds data is a script-injection sink (verified in headless Chrome). Four further warnings are documented UI behavior that the implementation does not deliver (mobile dashboard grid, widget sizes, read-only action visibility, sidebar entries for custom views), plus an unreachable documented widget-template path. Two info findings are necessity findings (redundant clamps), the rest are minor consistency notes.

## Narrative Findings (AI reviewer)

### CR-01: Inline `confirm()` embeds HTML-escaped text in a JS string context

**File:** `crates/sqlx-admin-core/templates/action.html:5,10` and `crates/sqlx-admin-core/templates/list.html:76`
**Issue:** The confirmation message is interpolated into a JavaScript string literal inside an HTML attribute: `onsubmit="return confirm('{{ confirm }}')"` / `onclick="return confirm('{{ confirm }}')"`. Askama escapes for HTML (`askama-0.16.1/src/filters/escape.rs:132`: `'` => `&#39;`), and the HTML parser decodes character references in attribute values *before* the inline handler is compiled as JavaScript. Consequences, both verified in headless Chrome against a real DOM:
- `confirm('Don&#39;t delete')` compiles to a **NULL handler** (JS syntax error) - the confirmation is silently skipped and the destructive action runs immediately. This affects every bulk action (`BulkAction::confirm`, the new surface) and every non-armed row action with a `confirm` message; an apostrophe or a trailing backslash is enough.
- `confirm('&#39;); alert(1); //')` compiles to **executable JavaScript**. The API takes any `String` and the phase's own trust-boundary table (07-SECURITY.md:23) records that confirm messages "may embed data" - a handler like `.confirm(format!("Delete {}?", name))` with a request-derived name is a stored/reflected XSS in the admin panel. HTML escaping gives a false sense of safety here; the same class was already fixed for the arm label by moving it into `data-*` attributes (`admin.js:96-98`), but not for `confirm`.
**Fix:** Keep the message out of the JS literal. Render it as a data attribute and confirm from a handler, e.g.
```html
<form class="action-form" method="post" action="{{ action.url }}"
      data-confirm="{% if let Some(confirm) = action.confirm %}{{ confirm }}{% endif %}">
```
and in `admin.js` (delegated, so it still works without per-button Alpine):
```js
document.addEventListener("submit", (event) => {
  const message = event.target.dataset.confirm;
  if (message && !window.confirm(message)) event.preventDefault();
});
document.addEventListener("click", (event) => {
  const link = event.target.closest("a[data-confirm]");
  if (link && !window.confirm(link.dataset.confirm)) event.preventDefault();
});
```
The no-JS path then loses `confirm()` - already the accepted posture in AR-07-01 - while a JS-enabled browser gets a correct, injection-free confirmation.

### WR-01: Dashboard side widgets break the one-column mobile layout

**File:** `crates/sqlx-admin-core/assets/css/admin.css:495-501,555-559`
**Issue:** `.dashboard-widgets--main { grid-column: 1 }` and `.dashboard-widgets--side { grid-column: 2 }` are unconditional, while the `max-width: 768px` rule only rewrites `grid-template-columns` to one track. An explicit `grid-column: 2` creates an *implicit* second column. Measured in headless Chrome at a 768 px viewport with the shipped rules: computed columns `716.4px 35.6px`, the side section at x=732 with width 36 px - the side widget is squeezed into a sliver on the right instead of stacking full-width. `docs/frontend.md:133-134` and `docs/extensibility.md:218` claim "below 768 px the grid is one column".
**Fix:** Reset the placement in the media query:
```css
@media (max-width: 768px) {
  .dashboard-grid { grid-template-columns: minmax(0, 1fr); }
  .dashboard-widgets--main,
  .dashboard-widgets--side { grid-column: 1 / -1; }
}
```

### WR-02: `WidgetSize` renders a class that no CSS consumes

**File:** `crates/sqlx-admin-core/assets/css/admin.css:482-487,510-512` (API: `crates/sqlx-admin-core/src/ext/widget.rs:47-69`)
**Issue:** The widget card is a flex item of `.dashboard-widgets { display: flex; flex-direction: column }`, so the only size rule, `.widget--large { grid-column: 1 / -1 }`, is inert (`grid-column` does not apply to flex items). There are no rules at all for `.widget--small` or `.widget--medium`, and `align-items` defaults to stretch, so every widget is already full width. `WidgetSize::Small/Medium/Large` therefore render identical layouts, while `docs/frontend.md:131-133` and `docs/extensibility.md:216-217` document "Large spans its whole row" and "Small/Medium keep the slot's natural width". The class is tested (`templates.rs:997-1004`) but the behavior is not.
**Fix:** Either give the sizes effect, e.g. make `.dashboard-widgets` a grid (`display: grid; grid-template-columns: repeat(auto-fit, minmax(0, 1fr))`) so `grid-column` is meaningful and add `.widget--small { grid-column: span 1 }` / `.widget--medium { grid-column: span 2 }`, or drop `WidgetSize` from the public API and the docs. Do not keep three variants that render the same.

### WR-03: Read-only mode still renders POST row actions

**File:** `crates/sqlx-admin-core/src/ui/templates.rs:82` (with `crates/sqlx-admin-core/src/config.rs:239-245`)
**Issue:** `ActionView::for_row` iterates `config.row_actions_for(...)`, not `visible_row_actions_for(...)`, so `.post()` actions are rendered as CSRF forms in read-only mode on the detail page (`detail.html:60-62`) and, whenever the table also has a GET action, in the list's Actions column (`list.rs:123-127` gates only the column, not the buttons). The dispatcher then rejects every one of them with 403. `docs/extensibility.md:265` states the opposite: "Under read-only mode `POST` actions are hidden from the UI and rejected by the dispatcher". `visible_row_actions_for` exists precisely for this and is already used for `has_actions`.
**Fix:** `config.visible_row_actions_for(table.id().name())` in `ActionView::for_row` (no other change needed - the dispatcher already enforces the gate).

### WR-04: Sidebar hides custom views when the schema graph is empty

**File:** `crates/sqlx-admin-core/src/ui/templates.rs:458-459` (dashboard), also `:736-737` (audit) and `:838-839` (error page)
**Issue:** These pages compute `nav_is_empty: graph.is_empty()` while passing `nav_items(config, graph, ...)` that includes every registered custom view. `layout.html:39-41` renders the whole `<ul>` only in the `else` branch, so on a panel with custom views but no tables (no pool, or an empty schema - a case the phase's own tests exercise, `panel.rs:974-994`) the dashboard sidebar shows "No tables in the allowed schemas." and *none* of the views. `run_custom_view` already got this right (`panel.rs:123-127`, and 07-PATTERNS.md:238 records the pitfall), so the same page has two different sidebars depending on the route.
**Fix:** Compute the entries once and use them for both fields:
```rust
let nav_items = nav_items(config, graph, None, None);
let nav_is_empty = nav_items.is_empty();
```
Apply it to `dashboard_page`, `audit_page` and `error_page`.

### WR-05: Documented "widget renders a registered template" path is not reachable

**File:** `crates/sqlx-admin-core/src/ext/registry.rs:58-70,161` (with `crates/sqlx-admin-core/src/ext/widget.rs:89-148`)
**Issue:** `RenderContext::from(&WidgetContext)` exists and `docs/extensibility.md:220-223` concludes "`RenderContext::from` accepts it, so a widget can render a registered template too". It cannot: `TemplateEntry::run` is `pub(crate)` and `WidgetContext` has no `render_template` (only `ViewContext` does, `ext.rs:335-344`). The `From` impl is consumed only by a unit test (`widget.rs:485-498`) - there is no public call path from a widget to a registered template.
**Fix:** Add `WidgetContext::render_template(name)` mirroring `ViewContext::render_template` (lookup via `config.template_named`, build `RenderContext::from(self)`, wrap in the shell or return the raw rendered string), or remove the `From<&WidgetContext>` impl and the doc sentence.

### IN-01: Impossible-state guard - `max_value().max(0.0)` can never clamp

**File:**
`crates/sqlx-admin-core/src/ext/chart.rs:113-119`
**Category:** necessity
**Issue:** `max_value` folds with `f64::max` starting from `0.0_f64`. `f64::max(0.0, x)` is never negative (it returns `x` when `x >= 0`, `0.0` when `x < 0`, and the non-NaN operand for NaN), so the trailing `.max(0.0)` is unreachable - it can never change the value. `plot_height` already floors at zero itself (`chart.rs:234-239`).
**Fix:** Drop the trailing `.max(0.0)` (the fold already guarantees a non-negative scale).

### IN-02: Impossible-state guard - `count.max(0)` after the exact fallback

**File:** `crates/sqlx-admin-core/src/ext/widget.rs:382`
**Category:** necessity
**Issue:** Every path to that line already yields a non-negative value: the exact path is `count(*)` (>= 0), and the approximate path either has `count > 0` or falls into the exact fallback (`widget.rs:373-381`). The clamp can never change the number.
**Fix:** Remove `let count = count.max(0);` and format `count` directly (the fallback already handles the negative `reltuples` case).

### IN-03: Bulk action URL does not encode the action name

**File:** `crates/sqlx-admin-core/src/ui/templates.rs:121-126` (compare `crates/sqlx-admin-core/src/query/primary_key.rs:87-90`)
**Issue:** Row-action URLs go through `PrimaryKey::action_href`, which percent-encodes the action name as one path segment; the bulk URL is built with raw `format!`. A registered bulk action named `send mail` happens to work (the browser encodes the space), but one containing `?`, `#`, `&` or `%` produces a wrong or truncated request URL, while the same name is safe as a row action.
**Fix:** Percent-encode the segment, e.g. `percent_encoding::utf8_percent_encode(action.name(), PATH_SEGMENT)` (the same set as `primary_key.rs`), or reuse a shared segment-encoding helper.

### IN-04: Detail page edit/delete links bypass the primary-key codec

**File:** `crates/sqlx-admin-core/src/query/detail.rs:77-92`
**Issue:** `edit_href` and `delete_action` are built with `format!("{}/{}/{}/edit", ..., key.encode())`, while `PrimaryKey::href` exists as "the only place a detail URL is built" (`primary_key.rs:71-80`) and percent-encodes the segment for the URL layer. For a text primary key containing `/`, `?` or `#` the detail page itself is reachable (`href` encoded the key) but its Edit and Delete controls point at a different route (a key `a/b` yields `/users/a/b/edit`, which the grammar rejects as 404). Pre-existing code, surfaced while reviewing the changed file.
**Fix:** Build both with the codec, e.g. `format!("{}/edit", key.href(config.base_path_value(), table.id().name()))` and the same for delete.

### IN-05: Demo bulk action is not atomic

**File:** `examples/axum-saas-demo/src/main.rs` (the `BulkAction::new("users", "promote", ...)` handler)
**Issue:** The handler loops `for key in ctx.keys() { ctx.update(key, ...).await? }` - each `update` opens and commits its own transaction, so a failure on the third row leaves the first two committed while the handler returns an error. The same module teaches `ctx.write` for atomic work, so the example shows the weaker pattern for a multi-row mutation.
**Fix:** Run the loop inside one `ctx.write(|tx| ...)` transaction (or document in the demo comment that bulk handlers choose their own atomicity).

### IN-06: `aria-pressed` on a link is unsupported ARIA

**File:** `crates/sqlx-admin-core/templates/action.html:10`
**Issue:** For a danger `GET` action the arm sets `:aria-pressed` on an `<a>` (role `link`), where the attribute is not allowed (it belongs to `button`/toggle roles); validators flag it and assistive technology ignores it. The POST branch (`action.html:7`) applies it to a `<button>` and is correct.
**Fix:** For the link form, either give it `role="button"` while armed (with keyboard handling) or expose the armed state through the existing live region only, and drop `aria-pressed` from the anchor.

---

_Reviewed: 2026-12-23T09:54:24Z_
_Reviewer: the agent (gsd-code-reviewer)_
_Depth: deep_
