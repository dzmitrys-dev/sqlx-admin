# Phase 7: Extensibility: custom views, dashboards and row actions - Research

**Researched:** 2026-12-23
**Domain:** Rust extension API design on SQLx/Askama/Alpine (server-rendered admin panel)
**Confidence:** HIGH for the stack and the existing integration points; MEDIUM for the new toolkit/widget/write-helper API shapes (they are design decisions with no single authoritative answer).

## User Constraints

> Copied verbatim from `07-CONTEXT.md` (Decisions, Discretion, Deferred Ideas).

### Locked Decisions

#### Extension API shape (already implemented)
- **D-01:** Registration is builder + async closures (`CustomView::new(name, title, handler)`, `RowAction::new(table, name, label, handler)`), never a user-implemented trait. Handlers receive owned contexts, so `async move` works without lifetime parameters. — **Reversibility:** costly — it is the public API of the extension surface.
- **D-02:** Row actions render in the trailing `Actions` column of the list page and beside the record actions on the detail page; the actions column is sticky on narrow screens. — **Reversibility:** costly — templates, view models and docs depend on it.
- **D-03:** An action is a `GET` link by default; `.post()` makes it a CSRF-checked form post that works without JavaScript. Read-only mode hides `POST` actions and the dispatcher rejects them. A `POST` action answers `405` to `GET`; an unknown action is a `404`.
- **D-04:** Registrations live on `AdminConfig`; routes are `/views/{name}` (with `views` reserved) and `/{table}/{pk}/actions/{name}` (with `actions` reserved as the third segment). `home_view(name)` points `/` at a registered view and falls back to the table index when the name is unknown.

#### Action UX
- **D-05:** Dangerous actions confirm with the same inline arm used by Delete (open-ui Snippets 022), not a browser `confirm()`: the first tap arms the button, the second confirms, `Esc` cancels. Without JavaScript the form falls back to submitting directly (native `confirm()` may stay as the no-JS path).
- **D-06:** Arm applies only to danger-styled actions; at most one button is armed at a time; the armed state resets on `Esc`, a click outside, and focus loss.

#### View toolkit
- **D-07:** Custom views get all three options, deliberately: (a) design-system helpers for common pieces (table by schema, badges, toolbar, cards), (b) raw HTML through `ctx.page(html)`, and (c) the user's own template - the user renders their Askama template and passes the HTML in.
- **D-08:** The template hook also offers a template registry (register by name, panel renders with a context) and a section composer (`ctx.section(title, html)` and friends); the three approaches compose rather than exclude each other.

#### Dashboard composition
- **D-09:** Both dashboard paths stay: `home_view` replaces the home page, and widgets can be added to the default dashboard (EXT-04). No path removes the table index from the sidebar.
- **D-10:** Widget registration supports all three shapes: builder + async closure (`AdminConfig::dashboard_widget(Widget::new("Metrics", handler))` in registration order), declarative widgets (table counter, link card, badge list), and an explicit grid with placement (`main` / `side` / `top`, size).

#### Action semantics
- **D-11:** `ActionContext` exposes every level of write support: the raw `PgPool`, a transaction/audit helper, the typed `create` / `update` / `delete` operations with `RETURNING` and audit in one transaction, the low-level `FormField` / `FieldValue` + `parse_form()` API, and a transaction closure (`ctx.write(|tx| async { ... })`) for arbitrary SQL.
- **D-12:** Custom actions own their transaction when they use the closure path; the typed operations write the audit row themselves, exactly like the built-in mutations.

#### Flexibility preference
- **D-13:** When a trade-off is "one way vs every way", the user consistently chooses to expose all variants for flexibility (six of six such questions). Downstream agents should prefer composable APIs that keep each option available, with the simple path as the default.

### the agent's Discretion
- Exact helper names and signatures for the view toolkit, widget placement types and write-API wrappers.
- How the arm state is shared between multiple action buttons (one Alpine store vs per-button state).
- Test organization for the new extension paths.

### Deferred Ideas (OUT OF SCOPE)
None - discussion stayed within phase scope. EXT-01 (authorizer/RBAC hook) and EXT-03 (i18n) remain separate v2 requirements.

## Summary

The extension surface already ships: `CustomView`, `RowAction`, `ViewContext`, `ActionContext`, the `/views/{name}` and `/{table}/{pk}/actions/{name}` routes, the `action.html` partial and `docs/extensibility.md` [VERIFIED: crates/sqlx-admin-core/src/ext.rs:101-572]. This phase is a set of refinements decided in CONTEXT: inline arm confirmation for danger actions, a three-way view toolkit (design-system helpers, raw HTML, own template) plus a template registry and section composer, dashboard widgets with three registration shapes and a placement grid, and a layered write API on `ActionContext`.

The central technical finding is about the write API: on this toolchain (rustc 1.98, MSRV 1.94) an `AsyncFnOnce(&mut Transaction<'static, Postgres>)` bound does **not** compile - the closure is "not general enough" over the transaction lifetime - while the SeaORM-style boxed HRTB signature (`F: for<'c> FnOnce(&'c mut Transaction<'static, Postgres>) -> BoxFuture<'c, ...>`) and an owned-transaction variant both compile [VERIFIED: /tmp/opencode/tx-probe]. `Pool::begin()` returns `Transaction<'static, Postgres>` in sqlx 0.9.1, which is what makes both variants possible [VERIFIED: docs.rs/sqlx/0.9.1/sqlx/struct.Pool.html].

The second finding is that the extension contexts are missing data the new toolkit needs: `ViewContext` has no `AdminConfig` and no `SchemaGraph`, and `ActionContext` has no `SchemaGraph` - yet the decided features ("table by schema" helper, typed `create`/`update`/`delete`, `edit_form` for prefilled form fields) all require them. Both contexts must be extended in `panel.rs` at their single construction sites [VERIFIED: crates/sqlx-admin-core/src/panel.rs:115-133, 369-407].

**Primary recommendation:** implement the refinements as new modules under `ext/` that reuse the existing `Handler<T>` identity wrapper and owned-DTO conventions, keep all HTML escaping funneled through one `Html` newtype backed by Askama's own escaper, render charts as inline SVG plus an accessible data table (no new dependency), and use the boxed-HRTB transaction helper as the only closure form for `ctx.write(...)`.

## Project Constraints (from AGENTS.md)

Actionable directives from `./AGENTS.md` that this phase must respect:

- **Zero-panic library code:** no `.unwrap()` / `.expect()` outside tests and examples; errors go through `AdminError` (`thiserror`).
- **Framework separation:** `sqlx-admin-core` must never depend on `axum` or `actix-web`; adapters stay thin.
- **SQL injection prevention:** every HTTP-derived table/column/sort/filter identifier is validated against `SchemaGraph`, quoted as an identifier, and every value is bound with `QueryBuilder::push_bind()`; never interpolate user input into SQL.
- **Templates and assets in core:** Askama templates, CSS, Alpine.js and icons embedded with `rust-embed`; no Node.js build step for the product.
- **Toolchain:** Rust 1.94+ (workspace MSRV), edition 2024; `cargo fmt`, `cargo clippy -D warnings` and `cargo test` must pass before a change is done.
- **Dual-framework verification:** run the identical end-to-end HTTP suite against both Axum and Actix-web test servers.
- **Workspace lints:** every crate keeps `[lints] workspace = true`; `unwrap_used`, `expect_used`, `panic`, `indexing_slicing`, `arithmetic_side_effects` etc. are denied even in tests [VERIFIED: Cargo.toml:73-102].
- **Documentation contract:** README, both `llms.txt` files and `docs/` update in the same PR as the change; `docs/extensibility.md` is the page for this phase.
- **UI work** goes through the ui-ux-pro-max skill and is recorded in `docs/frontend.md`; interaction rules live in `docs/interactions.md`.
- **Commits:** Conventional Commits, atomic, docs with the code they describe.

<phase_requirements>
## Phase Requirements

| ID | Description (REQUIREMENTS.md) | Research Support |
|----|-------------------------------|------------------|
| DATA-02 | Bulk actions and custom row actions. | Row actions already ship [VERIFIED: ext.rs, docs/extensibility.md]. Bulk actions were not decided in CONTEXT and have no UI/route design yet - see Open Question 1. Arm UX (D-05/D-06) and the write API (D-11) apply to both. |
| EXT-02 | Plugin system and custom field renderers. | Template registry + section composer research (D-08) covers the "plugin" half; custom field renderers were not decided in CONTEXT - see Open Question 2. |
| EXT-04 | Dashboard widgets and charts. | Widget registration shapes, placement grid, SVG chart + accessible data-table research below. |

</phase_requirements>

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| View/widget/template rendering | Frontend Server (SSR) - core Askama + rust-embed | Browser (Alpine) | The product is server-rendered; JS only enhances. |
| Arm confirmation | Browser / Client - Alpine store + per-button component | Frontend Server (markup/data attributes) | Armed state is ephemeral client state; the server renders the button, labels and no-JS fallback. |
| Row action dispatch | API / Backend - `AdminPanel::dispatch` | - | Method check, CSRF/read-only gate and PK decode live in core [VERIFIED: panel.rs:369-408]. |
| Typed writes, audit | API / Backend - `query::write` + `query::audit` | Database / Storage | One transaction per operation; audit row commits with the mutation. |
| Arbitrary-SQL action closure | API / Backend - `ActionContext::write` | Database / Storage | The helper owns begin/commit/rollback; the handler owns the SQL inside. |
| Dashboard widget data | API / Backend - async widget handlers | Database / Storage | Handlers run before the template renders; declarative counters query the pool. |
| Static assets | CDN / Static - rust-embed | - | CSS/JS/icons compiled into the binary. |

## Summary of current state and gaps

What exists and is reusable (all verified in-repo this session):

| Asset | Where | Reuse for |
|-------|-------|-----------|
| `Handler<T>` (Arc pointer identity, `Debug` `<handler>`, `PartialEq`) | `ext.rs:60-99` | Every new registration type (template registry, widgets) so `AdminConfig` keeps `PartialEq/Eq` [VERIFIED: ext.rs:79-91]. |
| `ActionView` / `RowView` / `CustomPage` view models | `ui/templates.rs:52-91, 154-196` | New action surfaces: extend `ActionView` with arm fields instead of new markup [VERIFIED: templates.rs:52-83]. |
| `PrimaryKey::href` / `action_href` | `query` | All row/action URLs; never format row URLs by hand. |
| `authorize_mutation` (read-only then CSRF) | `panel.rs:619-634` | Every mutating extension path; typed write helpers should re-check read-only. |
| `reject_masked` | `panel.rs:636-659` | Typed action writes must apply the same rule or CRUD-08 is bypassable. |
| `error_page` | `ui/templates.rs` | Typed errors as styled pages. |
| `nav_items` | `ui/templates.rs:104-138` | The single sidebar builder; custom views already plug in. |
| `form::parse_form`, `form::create_form`, `form::edit_form` | `form.rs:223, 275, 327` | Low-level form API on `ActionContext`. |
| `write::create_record/update_record/delete_record` | `query/write.rs:123, 207, 286` | The typed action operations (wrap, do not reimplement). |
| `audit::AuditContext` + `record_audit` | `query/audit.rs:47-98` | The audit helper for the closure path. |

Gaps the planner must close:

1. `ViewContext` carries no `AdminConfig` and no `SchemaGraph`; `ActionContext` carries no `SchemaGraph` [VERIFIED: ext.rs:183-198, 441-458]. The kit's schema table helper, the template registry lookup and the typed write ops all need them, so both contexts gain fields at their single construction sites (panel.rs).
2. `audit::record_audit` is `pub(crate)` [VERIFIED: query/audit.rs:77] - the closure-path audit helper needs a public wrapper.
3. `ActionView` has no arm/danger-id data [VERIFIED: templates.rs:52-63]; `action.html` has only inline `confirm()` [VERIFIED: templates/action.html:1-8].
4. The default dashboard template has no widget grid [VERIFIED: templates/dashboard.html:1-29].
5. There is no HTML-building type with escaping discipline; all current HTML comes from Askama templates.

## Standard Stack

### Core (already in the workspace - no new dependency)

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| askama | 0.16.1 | Compile-time templates, the escaping model | The project's whole UI; `Template` trait and `filters::escape` are the toolkit's foundation [VERIFIED: Cargo.lock; docs.rs/askama/0.16.1]. |
| sqlx | 0.9.1 | Pool, transactions, query building | `Pool::begin()` → `Transaction<'static, Postgres>` makes the closure helpers expressible [VERIFIED: Cargo.lock; docs.rs/sqlx/0.9.1]. |
| http | 1 | `Method`, `StatusCode`, `HeaderMap` | Existing request/response types. |
| rust-embed | 8 | Embedded CSS/JS/icons | Any new CSS/JS for the arm lives here; no build step. |
| thiserror | 2 | `AdminError` | Existing error type; new helpers return it. |
| Alpine.js | 3 (vendored `alpine.min.js`) | Arm interaction, store | Already the interactivity layer [VERIFIED: docs/frontend.md:24-36]. |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| (none new) | - | - | The phase needs no new crate. |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Hand-rolled SVG chart helpers | `plotters` 0.3.7 (`svg_backend` feature) | plotters is mature and legitimate (312M downloads, MIT, github.com/plotters-rs/plotters) [VERIFIED: crates.io API] but its default feature set pulls image/ttf/font deps; a monochrome admin chart (bar/line/sparkline/donut) is small. Keep it out of core; users can render it in a closure widget via raw HTML. |
| Hand-rolled SVG chart helpers | `charts-rs` 2.8.0 | Apache-2.0, 156K downloads, repo github.com/vicanso/charts-rs, MSRV 1.92 [VERIFIED: crates.io API]; large crate (140K LOC) for the same reason. Optional for users, not core. |
| Template factory closures | `askama::DynTemplate` | `Template` is not dyn-compatible; Askama offers `DynTemplate` for object-safe use [VERIFIED: docs.rs/askama/0.16.1/askama/trait.Template.html]. A factory closure is more flexible (per-request context) - see Code Examples. |

**Installation:** none - `Cargo.toml` is unchanged by this phase.

## Package Legitimacy Audit

This phase proposes **no new package** in any workspace crate, so no install is gated:

| Package | Registry | Age | Downloads | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| (none proposed) | - | - | - | - | - | - |
| plotters | crates.io | since 2019-04-24 | 312,412,039 all-time | github.com/plotters-rs/plotters | OK (evaluated only) | Not adopted - optional for users |
| charts-rs | crates.io | since 2023-07-09 | 156,413 all-time | github.com/vicanso/charts-rs | OK (evaluated only) | Not adopted - optional for users |

**Packages removed due to SLOP verdict:** none.
**Packages flagged as suspicious [SUS]:** none.

Both chart crates were confirmed on the correct ecosystem registry with a source repository and a long publication history [VERIFIED: crates.io API]. They are alternatives a user may bring in their own handler; the panel does not depend on them.

## Architecture Patterns

### System Architecture Diagram

```
Browser (HTML forms, Alpine arm store)
  │  GET /views/{name} · GET|POST /{table}/{pk}/actions/{name} · GET /
  ▼
Adapter (axum | actix-web)            strips mount base path, builds AdminRequest
  ▼
AdminPanel::dispatch (sqlx-admin-core)
  ├─ Route::CustomView ──────────────► ViewContext { config, graph, pool, request, csrf, nav, title }
  │                                      ├─ kit helpers (escaped Html)
  │                                      ├─ raw HTML  ctx.page(&str)
  │                                      ├─ template registry  ctx.render_template("name")?
  │                                      └─ section composer  ctx.page_html(Page::new()...)
  │                                            └─► custom.html inside the admin shell
  ├─ Route::RowAction ──(POST)───────► authorize_mutation (read-only → CSRF)
  │                                      └─► ActionContext { config, graph, pool, table, key, request, csrf }
  │                                            ├─ pool()                      raw
  │                                            ├─ begin()                     manual transaction
  │                                            ├─ write(|tx| ...)             helper commits on Ok, rolls back on Err
  │                                            │     └─ audit(tx, ...)         audit row in the same tx
  │                                            ├─ create/update/delete(...)    typed ops: RETURNING + audit in one tx
  │                                            └─ form_fields()/parse_form()   low-level form API
  └─ Route::Dashboard ───────────────► home_view? ──► CustomView (as above)
                                         else gather widgets (async handlers + declarative)
                                              └─► dashboard.html grid (top | main | side) + table index
  ▼
PostgreSQL ── all identifiers from SchemaGraph, all values via QueryBuilder::push_bind
```

The invariant to preserve: extension handlers never see a framework type, and every SQL path either goes through `SchemaGraph`-validated identifiers + binds or is explicitly the developer's own SQL inside the closure path (documented as such).

### Recommended Project Structure

```
crates/sqlx-admin-core/src/
├── ext.rs                  # facade: registration types + contexts (existing, extended)
├── ext/
│   ├── kit.rs              # Html newtype, Page/section composer, table/badge/toolbar/card helpers
│   ├── chart.rs            # ChartData + SVG bar/line/sparkline/donut + accessible data table
│   ├── widget.rs           # Widget, WidgetContext, declarative widgets, Placement/Size
│   └── registry.rs         # template registry entries (name -> Handler<TemplateFn>)
├── config.rs               # + template()/widget() registrations and _value() accessors
├── panel.rs                # + widget gathering, extended contexts, write helpers wiring
└── ui/templates.rs         # + WidgetView grid models, arm fields on ActionView
crates/sqlx-admin-core/templates/
├── dashboard.html          # + widget grid around the table index
└── action.html             # + arm data attributes and the shared live region
```

`ext.rs` can stay a file and own an `ext/` directory for submodules (Rust 2018+ module layout), so `use sqlx_admin_core::ext::{...}` stays one import path.

### Pattern 1: Registration type = builder + `Handler<T>` + owned context

**What:** every extension point is a struct with a `new(...)` taking an async closure, chainable `#[must_use]` options, a `pub(crate) run(ctx)` method, and stored in a `Vec` on `AdminConfig` with a `_value()` accessor.
**When to use:** every new registration in this phase (widgets, template registry entries, bulk actions if confirmed).
**Why:** it is the shipped convention (D-01) and keeps `AdminConfig: PartialEq + Eq` without comparing closures.

```rust
// Source: crates/sqlx-admin-core/src/ext.rs (existing convention) [VERIFIED: ext.rs:124-177]
pub struct CustomView { name: String, title: String, in_nav: bool, handler: Handler<ViewFn> }

impl CustomView {
    pub fn new<F, Fut>(name: impl Into<String>, title: impl Into<String>, handler: F) -> Self
    where
        F: Fn(ViewContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<AdminResponse, AdminError>> + Send + 'static,
    { /* ... */ }
}
```

### Pattern 2: Escaping-safe HTML (`Html` newtype)

**What:** the kit returns a `Html` value, not `String`. Text constructors escape; only `Html::raw` marks trusted markup. The final `ctx.page_html(html)` inserts once.
**When to use:** all design-system helpers, section composer titles, badge labels, widget bodies built in Rust.
**Why:** `ctx.page(content)` inserts raw HTML today and the docs already warn that escaping is the handler's responsibility [VERIFIED: docs/extensibility.md:72-75]. A helper library that returns raw strings multiplies that risk.

```rust
pub struct Html(String);

impl Html {
    pub fn text(value: impl fmt::Display) -> Self { /* askama escaper */ }
    pub fn raw(value: impl Into<String>) -> Self { Self(value.into()) }
}
impl fmt::Display for Html { /* writes the inner string */ }
```

Askama's own escaper is public and is the one the panel's templates use: `askama::filters::escape(text, askama::filters::Html)` returns a `Display` value; for `<script>alert(1)</script>` it renders `&#60;script&#62;alert(1)&#60;/script&#62;` [VERIFIED: /tmp/opencode/tx-probe; docs.rs/askama/0.16.1/askama/filters/index.html]. Do not hand-write an escape table.

### Pattern 3: Template registry as factory closures

**What:** store `(name, Handler<TemplateFn>)` where `TemplateFn = dyn Fn(&RenderContext) -> Result<String, AdminError> + Send + Sync`. The user registers any Askama template with a generic method; rendering maps `askama::Error` to `AdminError::Internal`.
**When to use:** D-08's "register by name, panel renders with a context".
**Why:** `askama::Template` is not dyn-compatible [VERIFIED: docs.rs/askama/0.16.1/askama/trait.Template.html], so the registry cannot store `Box<dyn Template>`; a factory returning `impl Template` erases to a render closure.

```rust
// Source: verified compiling pattern in /tmp/opencode/tx-probe (askama 0.16.1)
pub fn register<T, F>(&mut self, name: impl Into<String>, factory: F)
where
    T: askama::Template + 'static,
    F: Fn() -> T + Send + Sync + 'static,
{
    self.entries.push((name.into(), Box::new(move || factory().render())));
}
```

A DB-backed template factory should take the render context (`Fn(&RenderContext) -> T`) so the user's template can read `base_path`, `csrf_token`, `pool`, `graph`, `actor` and `request`; the exact context type is discretion (Open Question 4).

### Pattern 4: Arm confirmation - one Alpine store + per-button component

**What:** `Alpine.store("armedAction", { current, arm(id), cancel(), isArmed(id) })` owns "at most one armed"; each danger button is a small `x-data` component that asks the store. A single polite live region (`role="status"`) in the layout announces the armed label.
**When to use:** every danger-styled `RowAction` (GET link or POST form).
**Why:** D-06 requires one button armed at a time; per-button `armed` booleans cannot see each other. Alpine stores are global reactive state accessible via `$store` [CITED: alpinejs.dev/globals/alpine-store].

```html
<!-- shape only; exact markup is the planner's -->
<div x-data="armedAction('orders-refund-42')" @focusout="cancel()" @click.outside="cancel()">
  <form method="post" action="/admin/orders/42/actions/refund"
        onsubmit="return confirm('Refund this order?')">
    <input type="hidden" name="_csrf" value="{{ csrf_token }}">
    <button type="submit" class="button button--small button--danger"
            :class="armed && 'button--danger-armed'"
            :aria-pressed="armed ? 'true' : 'false'"
            x-text="armed ? 'Confirm refund?' : 'Refund'">Refund</button>
  </form>
</div>
<span role="status" class="sr-only" x-text="$store.armedAction.announcement"></span>
```

The existing Delete interaction is the reference implementation: a hidden form, an armed button, `@keydown.escape`, `blurStyle`, `busy`, and a `role="status"` hint [VERIFIED: templates/detail.html:29-64; assets/js/admin.js:63-107].

### Pattern 5: Widget assembly before template render

**What:** in the `Route::Dashboard` branch, collect `WidgetOutput { title, slot, size, html }` in registration order (awaiting async handlers), then hand the vector to `dashboard_page`. Declarative widgets produce the same `WidgetOutput`.
**When to use:** EXT-04.
**Why:** `dashboard_page` is a synchronous template render [VERIFIED: ui/templates.rs:310-343]; widget handlers are async and must complete first. Keeping one output type means the grid template does not care how a widget was built.

```rust
pub struct WidgetOutput {
    pub title: String,
    pub slot: WidgetSlot,   // Top | Main | Side
    pub size: WidgetSize,   // Small | Medium | Large (or span: u8)
    pub html: Html,
}
```

### Anti-Patterns to Avoid

- **Concatenating user data into HTML with `format!`:** the kit must escape by default and make raw explicit; a helper that returns raw `String` for everything silently reintroduces XSS.
- **Per-button armed booleans:** violates D-06 ("at most one armed").
- **`async |tx|` closures for the transaction helper:** does not compile with a borrowed transaction [VERIFIED: /tmp/opencode/tx-probe]; use the boxed HRTB form.
- **Holding the schema `RwLockReadGuard` across `.await`:** `schema_read` explicitly forbids it [VERIFIED: panel.rs:73-80]; widget/action contexts must carry a cloned `SchemaGraph` (`SchemaGraph: Clone` [VERIFIED: introspect/schema_graph.rs:332-336]).
- **New public Askama view structs:** existing ones are `pub(crate)` with precomputed values; templates own all markup [VERIFIED: ui/templates.rs:154-170]. Extension output enters only through `custom.html`'s `{{ content|safe }}` [VERIFIED: templates/custom.html:7-9].
- **Storing closures directly in `AdminConfig`:** breaks `PartialEq/Eq`; always wrap in `Handler<T>`.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| HTML escaping | A replacement table | `askama::filters::escape(text, askama::filters::Html)` behind `Html::text` | Same escaper as the panel's templates; already correct for attributes and text [VERIFIED: /tmp/opencode/tx-probe]. |
| Form body parsing | A urlencoded parser | `form::parse_form(fields, body)` [VERIFIED: form.rs:327-354] | Tri-state `FieldValue`, empty-control normalization, typed `AdminError`. |
| Primary key handling | String splitting | `PrimaryKey::decode/encode/href/action_href` | Composite-key codec is property-tested (CRUD-06). |
| Audit rows | `INSERT INTO _admin_audit_logs` in the handler | The public audit helper wrapping `record_audit` [VERIFIED: query/audit.rs:77-98] | Masking, actor attribution and JSON shape stay identical to built-in mutations. |
| CSRF | A second token scheme | `authorize_mutation` for POST actions [VERIFIED: panel.rs:619-634] | HMAC-signed token, cookie + header/form pair (SEC-01). |
| Table/column allowlisting | Manual `if` on names | `SchemaGraph`/`TableInfo` lookups + `quote_ident` [VERIFIED: introspect/schema_graph.rs:12-28] | The only path from HTTP names to SQL. |
| Full charting engine | Axes, tick algorithms, layout, legends | A small SVG kit for bar/line/sparkline/donut; users bring plotters/charts-rs in a closure widget if they need more | Chart engines are large (plotters 12K LOC, charts-rs 140K LOC) [VERIFIED: crates.io API]; the admin need is small and monochrome. |
| Row/action URLs | `format!("{}/{}/{}", base, table, pk)` | `PrimaryKey::href` / `action_href` | One place builds row URLs (existing convention). |

**Key insight:** in this codebase the "hard" parts are escaping, identifier allowlisting, tri-state form parsing and audit atomicity - all already solved in core. The extension API's job is to *expose* those solutions, not to re-derive them.

## Common Pitfalls

### Pitfall 1: Double confirmation (arm + inline `confirm()`)
**What goes wrong:** the button arms, the second press submits, and the inline `onsubmit="return confirm(...)"` fires as well - two dialogs for one action.
**Why it happens:** the current `action.html` puts `confirm()` on the form/link [VERIFIED: templates/action.html:1-8]; adding an arm handler on top leaves both active.
**How to avoid:** on the confirming press, bypass the inline handler (`form.submit()` / `window.location.assign(href)` after `preventDefault`), or move `confirm()` into a `<noscript>` fallback. Prefer the hidden real form + visible armed button, as Delete already does [VERIFIED: templates/detail.html:36-57].
**Warning signs:** a browser dialog appears after the armed confirm; tests with JS enabled see two interactions.

### Pitfall 2: Armed state leaks
**What goes wrong:** a button stays armed after focus moves, another button is pressed, or the user navigates.
**Why it happens:** local component state is destroyed only on re-render; per-button booleans cannot see each other.
**How to avoid:** the store owns one `current`; `@focusout`, `@click.outside` and `@keydown.escape.window` call `cancel()`; arming a second button overwrites the first. D-06 deliberately chose reset-on-leave over a timeout - do not add an auto-timeout.
**Warning signs:** two buttons visually armed; an armed button after a click elsewhere.

### Pitfall 3: XSS through the view toolkit
**What goes wrong:** a helper interpolates a table cell, badge label, filter value or section title into HTML unescaped.
**Why it happens:** `ctx.page(&str)` is raw by design [VERIFIED: docs/extensibility.md:72-75]; helpers that just `format!` inherit that.
**How to avoid:** helpers take `impl Into<Html>` with `&str` escaping by default; raw only via `Html::raw`. Escape attribute values too (`title="..."`, `href="..."`). Treat `Template` output as trusted (the user's Askama escapes its own interpolations) but never concatenate request data around it.
**Warning signs:** any `format!` in kit code containing a request-derived value; a helper returning `String`.

### Pitfall 4: `nav_is_empty` hides custom views when there are no tables
**What goes wrong:** a panel with custom views but an empty schema renders "No tables in the allowed schemas" and no nav list, so the view links disappear.
**Why it happens:** `run_custom_view` passes `graph.is_empty()` while `nav_items` includes custom views [VERIFIED: panel.rs:123-131; ui/templates.rs:104-138; templates/layout.html:38-60].
**How to avoid:** for any nav work in this phase, compute emptiness from the nav entries (`nav_items.is_empty()`), not the graph; fix the existing call sites while touching them.
**Warning signs:** a test with an empty `SchemaGraph` + one `CustomView` asserting the view link is missing.

### Pitfall 5: Holding the schema lock across an await
**What goes wrong:** a widget or action holds `RwLockReadGuard` while awaiting the database, which can deadlock or poison under refresh.
**Why it happens:** `schema_snapshot()` exists precisely because the guard is not async-safe [VERIFIED: panel.rs:73-87].
**How to avoid:** clone the `SchemaGraph` into the context once in dispatch; handlers only see the owned clone.
**Warning signs:** `!Send` future errors for a handler future.

### Pitfall 6: `AsyncFnOnce` over a borrowed transaction
**What goes wrong:** `F: AsyncFnOnce(&mut Transaction<'static, Postgres>)` rejects ordinary `async |tx|` closures with "implementation of `AsyncFnOnce` is not general enough ... for any two lifetimes".
**Why it happens:** the argument type contains a lifetime, and the async closure's return type is an opaque type whose lifetime is not higher-ranked; rustc cannot express the HKT relationship [CITED: smallcultfollowing.com/babysteps/blog/2023/03/29/thoughts-on-async-closures].
**How to avoid:** the boxed HRTB signature, or an owned-transaction variant; both were compile-verified on rustc 1.98 with sqlx 0.9.1 [VERIFIED: /tmp/opencode/tx-probe]. Document the `Box::pin` requirement in the doctest.
**Warning signs:** the compiler asks for `F: 'static` inside a wrapper, or talks about "general enough".

### Pitfall 7: Assuming a database pool exists
**What goes wrong:** a widget or view handler unwraps `ctx.pool()`; the panel is constructible without a pool and many tests do so [VERIFIED: ext.rs test `a_view_handler_runs_with_its_context` asserts `ctx.pool().is_none()`].
**Why it happens:** `pool` is `Option<PgPool>` everywhere [VERIFIED: ext.rs:187-190, 445].
**How to avoid:** declarative counter widgets render a muted "not connected" state; the write helpers return a typed `AdminError::Internal` (existing message convention) when no pool is present. No `.unwrap()`.

### Pitfall 8: Read-only bypass through typed writes
**What goes wrong:** a `GET` action (still allowed under read-only, D-03) calls `ctx.create(...)` and mutates data.
**Why it happens:** the dispatcher gates only `POST` actions [VERIFIED: panel.rs:384-395]; the write helpers have no gate.
**How to avoid:** every write helper checks `config.read_only_value()` first and returns `AdminError::ReadOnly`; the closure path's `write()` does the same before `begin()`. Document that raw `pool()` remains an escape hatch by design (SEC-02 covers panel mutations, not arbitrary developer SQL).
**Warning signs:** a test where a GET action mutates under `read_only(true)`.

### Pitfall 9: Masked-column write bypass
**What goes wrong:** an action writes a masked column through the typed API.
**Why it happens:** `write::update_record` does not check masking; the panel does it with `reject_masked` [VERIFIED: panel.rs:636-659].
**How to avoid:** the typed helpers run the same check (config `masked_columns_value()` × table/field) before calling `write::*`; return `AdminError::MaskedColumn` (CRUD-08).
**Warning signs:** a masked column changed by an action.

### Pitfall 10: Audit omission or wrong attribution
**What goes wrong:** a custom action mutates data with no audit row, or with a forged/null actor.
**Why it happens:** the docs state custom actions do not get audit rows automatically [VERIFIED: docs/extensibility.md:133-135]; the closure path is arbitrary SQL.
**How to avoid:** typed ops always audit; `write()` exposes an `audit(tx, ...)` helper that takes the actor from the request (not a user argument) and applies masked redaction. Documentation must state that raw SQL inside `write()` is only audited if the handler calls the helper (D-12).
**Warning signs:** an audit viewer with no entry after a demo action; an actor field set from a form value.

### Pitfall 11: Template registry lifetime/error mistakes
**What goes wrong:** the registry stores a template *instance* (stale data), or an `askama::Error` escapes as a panic, or names collide silently.
**Why it happens:** `Template` is not dyn-compatible; `render()` returns `askama::Result<String>`.
**How to avoid:** store factories, map errors to `AdminError::Internal { message }`, decide and document collision policy (last registration wins, matching `custom_view_named`'s first-match? - recommend first-match + a debug assertion or documented last-wins; pick one and test it).
**Warning signs:** a registry entry rendered twice shows the same data; a panic path from askama.

### Pitfall 12: Expensive declarative counters
**What goes wrong:** `Widget::counter("Users", "users")` runs `count(*)` on a huge table on every dashboard load.
**Why it happens:** exact counts are expensive; the list engine already learned this (QUERY-06 approximate counts).
**How to avoid:** offer exact and approximate variants (or an approximate default with an exact opt-in), using `pg_class.reltuples` the way the list engine does; document the trade-off. Keep each widget one short query and never run widgets sequentially if they can be joined/`try_join`ed (handlers are independent).

### Pitfall 13: Widget ordering instability
**What goes wrong:** widgets jump between requests.
**Why it happens:** `HashMap` iteration or sorting by title.
**How to avoid:** `Vec` in registration order, like custom views [VERIFIED: config.rs:379-403 test `custom_views_register_in_order`]; placement only assigns grid areas.

### Pitfall 14: Method mismatch and confirm-on-GET
**What goes wrong:** a `POST` action is rendered as a link, or a `GET` danger action is armed with a confirm that never submits.
**Why it happens:** the arm code must branch on `ActionView.method`.
**How to avoid:** reuse `ActionView`'s `method`/`danger`/`confirm` fields [VERIFIED: templates.rs:52-63]; arm both shapes but submit a form for `post` and navigate for `get`; never render a `POST` action as a bare link (D-03).

### Pitfall 15: Open redirect through `see_other`
**What goes wrong:** a handler passes a request parameter to `ctx.see_other(location)` and redirects off-site.
**Why it happens:** `see_other` accepts arbitrary locations by design [VERIFIED: ext.rs:565-571].
**How to avoid:** document that `location` is developer input; helpers that build panel-relative URLs should prefix `base_path`. Do not add validation that would break the documented "absolute location" capability without a decision.

## Code Examples

### Transaction helper (compile-verified)

```rust
// Source: /tmp/opencode/tx-probe, rustc 1.98.0, sqlx 0.9.1
pub type BoxFuture<'a, T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + Send + 'a>>;

impl ActionContext {
    /// Runs `f` in one transaction; commits on `Ok`, rolls back on `Err`.
    pub async fn write<T, F>(&self, f: F) -> Result<T, AdminError>
    where
        F: for<'c> FnOnce(&'c mut sqlx::Transaction<'static, sqlx::Postgres>)
                -> BoxFuture<'c, Result<T, AdminError>>
            + Send,
        T: Send,
    {
        let pool = self.pool().ok_or_else(|| AdminError::Internal {
            message: "the panel is not connected to a database".to_owned(),
        })?;
        if self.config().read_only_value() {
            return Err(AdminError::ReadOnly);
        }
        let mut tx = pool.begin().await?;
        match f(&mut tx).await {
            Ok(value) => { tx.commit().await?; Ok(value) },
            Err(error) => { tx.rollback().await?; Err(error) },
        }
    }
}

// caller
ctx.write(|tx| Box::pin(async move {
    sqlx::query("UPDATE users SET feeling = 'happy' WHERE id = $1")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(())
})).await?;
```

`Pool::begin()` returns `Transaction<'static, DB>` [VERIFIED: docs.rs/sqlx/0.9.1/sqlx/struct.Pool.html]; `commit(self)` / `rollback(self)` consume it, and dropping without either rolls back [VERIFIED: docs.rs/sqlx/0.9.1/sqlx/struct.Transaction.html].

The owned variant also compiles and is the escape hatch when a handler must commit manually:

```rust
pub async fn write_owned<T, F, Fut>(&self, f: F) -> Result<T, AdminError>
where
    F: FnOnce(sqlx::Transaction<'static, sqlx::Postgres>) -> Fut + Send,
    Fut: std::future::Future<Output = Result<T, AdminError>> + Send,
    T: Send,
{ /* pool.begin(); f(tx).await */ }
```

### Template registry (compile-verified)

```rust
// Source: /tmp/opencode/tx-probe with askama 0.16.1
#[derive(askama::Template)]
#[template(source = "<p>{{ name }}</p><ul>{% for row in rows %}<li>{{ row }}</li>{% endfor %}</ul>", ext = "html")]
struct Hello { name: String, rows: Vec<String> }

// registered factory renders to "<p>Ada</p><ul><li>one</li></ul>"
```

### Escaping helper (compile-verified)

```rust
// Source: /tmp/opencode/tx-probe with askama 0.16.1
pub fn escape(value: &str) -> String {
    match askama::filters::escape(value, askama::filters::Html) {
        Ok(safe) => safe.to_string(),
        Err(never) => match never {},           // the error type is Infallible
    }
}
// escape("<script>alert(1)</script>") == "&#60;script&#62;alert(1)&#60;/script&#62;"
```

### Arm store (Alpine)

```js
// Source: assets/js/admin.js, following the existing Alpine.data components [VERIFIED: admin.js:63-107]
Alpine.store("armedAction", {
  current: null,
  announcement: "",
  arm(id, label) {
    this.current = id;
    this.announcement = `${label}. Press again to confirm, Escape to cancel.`;
  },
  cancel() { this.current = null; this.announcement = ""; },
  isArmed(id) { return this.current === id; },
});

Alpine.data("armedAction", (id) => ({
  get armed() { return this.$store.armedAction.isArmed(id); },
  tap() {
    if (this.armed) { /* commit: form.submit() or location.assign(href) */ }
    else { this.$store.armedAction.arm(id, this.$el.dataset.confirmLabel); }
  },
  cancel() { this.$store.armedAction.cancel(); },
}));
```

### Accessible chart output

```html
<!-- Source: W3C WAI + Chrome accessibility guidance [CITED: w3.org/WAI/tutorials/images/complex; developer.chrome.com accessibility guide] -->
<figure class="chart">
  <svg role="img" aria-labelledby="chart-1-title chart-1-desc" viewBox="0 0 320 160">
    <title id="chart-1-title">Users per month</title>
    <desc id="chart-1-desc">Rising from 12 in January to 47 in June.</desc>
    <!-- bars generated from ChartData -->
  </svg>
  <figcaption>
    <details>
      <summary>Show data table</summary>
      <table>
        <caption>Users per month</caption>
        <thead><tr><th scope="col">Month</th><th scope="col">Users</th></tr></thead>
        <tbody><tr><th scope="row">January</th><td>12</td></tr></tbody>
      </table>
    </details>
  </figcaption>
</figure>
```

The chart and the table must be generated from the same `ChartData` so they cannot disagree [CITED: accessibility.build/guides/accessible-charts].

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| `confirm()` for destructive row actions | Inline two-step arm (arm → confirm), announced via live region | open-ui Snippets 022; already adopted for Delete [VERIFIED: docs/interactions.md:98-108] | Row actions must match Delete's language (D-05); native `confirm()` only as the no-JS fallback. |
| Per-widget bespoke rendering | One `WidgetOutput` (title, slot, size, Html) for closure and declarative widgets | This phase's design | The dashboard template stays one grid; widgets are data, not markup branches. |
| `char`-tables for HTML escaping | Askama's escaper behind an `Html` newtype | n/a | One escaping model for templates and Rust-built fragments. |
| `AsyncFnOnce` for transaction closures | Boxed HRTB future (SeaORM's shape) | Async closures stabilized in Rust 1.85, but the HRTB case still fails on rustc 1.98 [VERIFIED: /tmp/opencode/tx-probe; CITED: seaorm docs] | The API must require `Box::pin`; document it in the doctest. |
| JS charting libraries | Server-rendered inline SVG + accessible data table | Zero-build constraint unchanged [CITED: docs/frontend.md:9-22] | No new dependency; charts are static but accessible and printable. |

**Deprecated/outdated:**
- `Window.confirm` as the primary confirm path for danger actions - still allowed as the no-JS path (D-05).
- Hand-built HTML strings without an escaping type - the phase retires this for kit output.

## Assumptions Log

> Claims tagged `[ASSUMED]` - the planner and discuss-phase should confirm these before locking decisions.

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Widget handler output is `Html` content (not an `AdminResponse`); declarative widgets produce the same `WidgetOutput`. | Architecture Patterns | If handlers must return full responses, the assembly type changes; low risk. |
| A2 | `ctx.write(...)` takes the boxed HRTB closure; `write_owned(...)` is offered as the manual-commit second variant. | Code Examples, Open Questions | D-11 says `ctx.write(|tx| async { ... })`; the async form cannot compile, so the documented example must show `Box::pin`. Users may prefer the owned variant as the primary; a user-visible ergonomics choice. |
| A3 | Bulk actions are in scope: the user confirmed DATA-02's bulk half for this phase (07-05 plans route, context, dispatch and selection UI). | Open Questions | Resolved in planning; no remaining risk beyond the 07-05 design. |
| A4 | Custom field renderers are in scope: the user confirmed EXT-02's renderer half (07-06 plans the registration, lookup and both render paths). | Open Questions | Resolved in planning; masking order is the guarded risk. |
| A5 | Built-in charts are bar, line, sparkline and donut rendered as SVG with a data table. | Standard Stack, Code Examples | A different set is easy to add; the SVG+table principle stays. |
| A6 | Template registry factories receive a render context shared by views and widgets. | Architecture Patterns | If only views need templates, the context can be `&ViewContext` and the registry simpler. |
| A7 | `Widget::counter` defaults to the approximate `reltuples` estimate and `Widget::counter_exact` is the explicit opt-in. | Common Pitfalls | Dashboards stay fast by default; exact counts are a deliberate choice per widget. |
| A8 | Grid mapping is `top` = full width row, `main` = wide column, `side` = narrow column; size is a column span. | Architecture Patterns | Exact CSS is discretion; the mapping just needs to be documented in `docs/frontend.md`. |
| A9 | Arm applies to both GET-danger links and POST-danger forms (D-05/D-06 say "danger-styled actions", not just forms). | Common Pitfalls | If arm is POST-only, GET danger links keep `confirm()`; smaller change. |
| A10 | A plugin system (EXT-02) can be satisfied by the template/widget registries without a separate trait. | Open Questions | If a `Plugin` bundling type is required, add a registration-group struct. |

## Open Questions (RESOLVED)

1. **Bulk actions (DATA-02) in scope?**
   - **Resolved:** yes - the user confirmed bulk actions belong in this phase (07-05 plans `Route::BulkAction`, `BulkActionContext`, the selection UI and the `/{table}/actions/{name}` reservation).
   - What we know: DATA-02 names "bulk actions and custom row actions"; only row actions were decided in CONTEXT. The list page has no selection checkboxes today (UI-03 mentions selection in Alpine state, but the template renders no selection column) [VERIFIED: templates/list.html:70-104].
   - What's unclear: whether this phase must ship checkboxes, a bulk bar, and a handler receiving `Vec<PrimaryKey>`.
   - Recommendation: confirm with the user before planning. If yes, the natural route is `POST /{table}/actions/{name}` - note this collides with a row whose PK is the literal `actions` (the existing parser reserves `actions` as the third segment [VERIFIED: route.rs:1-10, 227]); document the reservation. The handler context can reuse `ActionContext` with a `keys: Vec<PrimaryKey>` field, CSRF/read-only via the existing gate, and per-row failure reporting.

2. **Custom field renderers (EXT-02) in scope?**
   - **Resolved:** yes - 07-06 plans `FieldRenderer`, the config lookup and `CellView::for_cell` applied after masking.
   - What we know: EXT-02 names "plugin system and custom field renderers"; CONTEXT decided only view/widget/template extension.
   - What's unclear: whether a `field_renderer(table, column, fn(&Cell, &TableInfo) -> Html)` registration should change list/detail cell rendering this phase.
   - Recommendation: confirm. If yes, the integration point is `CellView` construction in `ui/templates.rs` [VERIFIED: templates.rs:93-102] plus a config lookup; keep the default rendering untouched and renderer output escaped unless it returns `Html`.

3. **Plugin system shape (EXT-02).**
   - **Resolved:** the registries are the plugin substrate this phase (07-01 template registry, 07-03 widget registry); no bundling trait ships, and `docs/extensibility.md` records that decision in 07-07.
   - What we know: the template registry + widget registry already give named extension points.
   - What's unclear: whether "plugin" means a trait/struct that bundles registrations (`Plugin::apply(config) -> config`) or just the registries.
   - Recommendation: treat the registries as the plugin substrate this phase; add a bundling type only if a user asks. Record the decision in `docs/extensibility.md`.

4. **Template registry context type.**
   - **Resolved:** one `RenderContext` (07-01) with `From<&ViewContext>` and `From<&WidgetContext>` (07-03); the factory bound is `Fn(&RenderContext) -> T`.
   - What we know: `ViewContext` currently lacks `config` and `graph`; widgets need similar data.
   - What's unclear: a shared `RenderContext` vs `&ViewContext` + `&WidgetContext` overloads.
   - Recommendation: one small `RenderContext` (base_path, csrf_token, actor, pool, graph, config, request) with `From<&ViewContext>` / `From<&WidgetContext>` conversions; factory bound `Fn(&RenderContext) -> T`.

5. **Charts: built-in SVG kit vs adopting a crate.**
   - **Resolved:** ship the small SVG kit + accessible data table (07-03, `ext/chart.rs`); no chart crate is adopted.
   - What we know: plotters and charts-rs are legitimate but large [VERIFIED: crates.io API]; the design system is monochrome [CITED: docs/frontend.md:93-124].
   - What's unclear: how much chart surface v0.2 needs.
   - Recommendation: ship the small SVG kit + accessible table; users who need more return raw HTML from a closure widget with their own crate. Revisit if demand grows.

6. **Widget placement relative to the table index on the default dashboard.**
   - **Resolved:** the recommended layout - top widgets as a full-width row, main/side as a two-column grid, the table index as its own full-width card below (07-03; recorded in `docs/frontend.md` by 07-07).
   - What we know: D-09 keeps the table index reachable; widgets are "sections on the standard dashboard".
   - What's unclear: whether the index stays in `main` and widgets go around it, or widgets are a separate area above/below.
   - Recommendation: `top` widgets above the header stats, `main`/`side` as a two-column grid containing widgets, table index as its own full-width card below - simple, deterministic, and the index remains visible. Document in `docs/frontend.md`.

7. **Armed-state timeout.**
   - **Resolved:** no timeout - 07-02 resets only on Escape, outside click, focus loss or another arm (announced through one live region).
   - What we know: D-06 lists Esc, click outside, focus loss; the discussion explicitly rejected the auto-timeout option.
   - Recommendation: no timeout. Announce and reset as D-06 says. Do not "improve" this in implementation.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust toolchain | All work | ✓ | rustc 1.98.0 / cargo 1.98.0 (workspace MSRV is 1.94) | - |
| PostgreSQL | DB-backed integration tests, widget counters, write API | ✓ | PostgreSQL 17 (docker container `sqlx-admin-postgres-1`, localhost:5433) | Skip DB tests when `DATABASE_URL` is unset (existing TestDb behavior) |
| Docker | Running the test database | ✓ | daemon reachable (`docker ps` works) | An external `DATABASE_URL` |
| Node.js / npm | Only the repo's doc/config linters | ✗ not required by this phase | - | Product build never needs it [VERIFIED: docs/frontend.md:9-22] |
| Browser / WebSearch | UI pattern references | ✓ (session tools) | - | docs/interactions.md and docs/frontend.md are the local references |

**Missing dependencies with no fallback:** none.
**Missing dependencies with fallback:** Node-based linters (markdownlint, stylelint...) are optional locally; CI is authoritative.

## Validation Architecture

> `workflow.nyquist_validation` is not set to false in the project config (no override found), so this section is included.

### Test Framework

| Property | Value |
|----------|-------|
| Framework | Rust built-in test harness + `#[tokio::test]` (tokio 1) |
| Config file | none - Cargo manifests only |
| Quick run command | `cargo test -p sqlx-admin-core ext` (and `cargo test -p sqlx-admin-core --lib templates`) |
| Full suite command | `DATABASE_URL=postgres://postgres:postgres@localhost:5433/postgres cargo test --workspace --all-features` |

Existing test locations [VERIFIED: workspace layout]: unit tests beside modules (`#[cfg(test)] mod tests` in `ext.rs`, `panel.rs`, `templates.rs`...), DB-backed integration tests in `crates/sqlx-admin-core/tests/{contract,introspection,query}.rs` with `tests/support`, and the shared dual-framework suite in `crates/sqlx-admin-e2e/tests/{axum,actix,parity}.rs`.

### Phase Requirements → Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| D-05/D-06 | Danger action renders arm attributes; non-danger does not; one live region | unit (template render) | `cargo test -p sqlx-admin-core --lib templates` | ❌ Wave 0 - extend `templates.rs` tests |
| D-05 | POST action answers 405 to GET, 404 unknown, CSRF rejects without token | integration (panel) | `cargo test -p sqlx-admin-core --lib panel` | ✅ existing tests `a_post_row_action_needs_the_post_method`, `a_post_row_action_requires_csrf` [VERIFIED: panel.rs:970-1008] |
| D-07 | Kit helpers escape text; `Html::raw` passes through; section composer composes | unit | `cargo test -p sqlx-admin-core kit` | ❌ Wave 0 - new `ext/kit.rs` tests |
| D-08 | Template registry renders a registered Askama template; unknown name is a typed error; collision policy | unit | `cargo test -p sqlx-admin-core registry` | ❌ Wave 0 |
| D-10 | Widget registration order, placement, declarative output, no-pool state | unit + DB-backed | `cargo test -p sqlx-admin-core widget` | ❌ Wave 0 - unit in `widget.rs`, DB in `tests/query.rs` or a new `tests/ext.rs` |
| D-11 | `write()` commits on Ok / rolls back on Err; read-only rejects; audit row appears with actor | DB-backed integration | `DATABASE_URL=... cargo test -p sqlx-admin-core --test ext` | ❌ Wave 0 - new `tests/ext.rs` using the TestDb harness |
| D-11 | Typed create/update/delete writes audit in one transaction; masked write rejected | DB-backed integration | same | ❌ Wave 0 |
| D-11 | `parse_form` + `form_fields` round-trip | unit | `cargo test -p sqlx-admin-core form` | ✅ `form.rs` tests exist; add action-context wrapper cases |
| D-02/D-04 | Custom view and row action work identically on Axum and Actix | e2e parity | `cargo test -p sqlx-admin-e2e` | ✅ shared `Case` table; add cases for a view and a POST action [VERIFIED: e2e/tests/parity.rs:1-45] |
| Security | Custom view HTML is inserted raw by design; kit escapes; masked values never in output | unit + integration | `cargo test -p sqlx-admin-core` | Partially - add XSS-shaped assertions |

### Sampling Rate

- **Per task commit:** `cargo test -p sqlx-admin-core ext` and `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- **Per wave merge:** `DATABASE_URL=postgres://postgres:postgres@localhost:5433/postgres cargo test --workspace --all-features`
- **Phase gate:** full suite green + `cargo fmt --all --check` before `/gsd-verify-work`

### Wave 0 Gaps

- [ ] `crates/sqlx-admin-core/tests/ext.rs` - DB-backed write-API tests (TestDb harness from `tests/support`) covering commit/rollback, read-only, masked columns, audit attribution.
- [ ] `ext/kit.rs` unit tests - escaping matrix (`& < > " '`), raw opt-in, composition.
- [ ] `ext/widget.rs` unit tests - ordering, placement, declarative rendering, no-pool state.
- [ ] `ext/registry.rs` tests - register/render/unknown/collision.
- [ ] `templates.rs` tests - `ActionView` arm fields and the dashboard grid view models.
- [ ] `sqlx-admin-e2e` case entries - custom view GET, danger POST action with CSRF (both adapters).
- [ ] No framework install needed (`tokio` is already a dev-dependency [VERIFIED: crates/sqlx-admin-core/Cargo.toml:47-48]).

*(If `workflow.nyquist_validation` turns out to be `false` in the active scope's config, this section is droppable - verify with `gsd_run query init.phase-op 7` before planning.)*

## Security Domain

> `security_enforcement` is absent in config, which means enabled.

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | The embedding app owns auth; the panel receives `AdminActor` [VERIFIED: PROJECT.md:41-42]. |
| V3 Session Management | no | No panel sessions; CSRF cookie only. |
| V4 Access Control | yes | Read-only gate (`authorize_mutation`), action method gate, per-table/column allowlists, masked-column rejection. |
| V5 Input Validation | yes | `parse_form`, `SchemaGraph` identifier allowlist, `QueryBuilder::push_bind`, HTML escaping by default in the kit. |
| V6 Cryptography | yes (existing) | CSRF HMAC via `csrf` module - never hand-roll; new code only calls `verify`. |

### Known Threat Patterns for Rust + Askama + SQLx + Alpine

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Stored XSS via custom view/widget/template HTML | Tampering / Elevation | `Html` newtype escapes by default; raw only explicit; document `page()` as trusted-developer HTML. |
| SQL injection in custom action SQL | Tampering | `SchemaGraph`-validated identifiers + `push_bind`; the closure path is arbitrary developer SQL and must be documented as such; never accept identifiers from request data without a graph lookup. |
| CSRF on row actions | Spoofing | `authorize_mutation` before every POST action [VERIFIED: panel.rs:393-395]; forms carry the token. |
| Read-only bypass via GET action writes | Elevation | Write helpers re-check `read_only_value()`; tests prove it. |
| Masked column disclosure/write | Information disclosure | Detail/list masking (SEC-04) plus masked rejection in typed action writes. |
| Audit forgery / omission | Repudiation | Audit helper takes the actor from the request; typed ops always audit; raw SQL path documented. |
| Open redirect via `see_other` | Tampering | Developer-provided location; document; prefer `redirect_to_row/list` helpers. |
| Unescaped attribute injection (badge title, href) | Tampering | Escape attribute values through the same `Html` escaper; no `format!` into attributes. |
| Unbounded widget queries (DoS) | Denial of service | One short query per widget, approximate counts available, no unbounded scans by default. |

## Sources

### Primary (HIGH confidence)
- docs.rs/askama/0.16.1 - `Template` trait (`render`, `SIZE_HINT`, dyn incompatibility, `DynTemplate`), `filters` module (`escape`, `safe`, `Html` escaper).
- docs.rs/sqlx/0.9.1 - `Pool::begin() -> Transaction<'static, DB>`; `Transaction` (`commit`, `rollback`, drop-rollback, Deref to connection).
- crates.io API - plotters 0.3.7 (MIT, 312M downloads, plotters-rs/plotters) and charts-rs 2.8.0 (Apache-2.0, 156K downloads, vicanso/charts-rs, MSRV 1.92).
- Local compile probes in `/tmp/opencode/tx-probe` (rustc 1.98.0, sqlx 0.9.1, askama 0.16.1): boxed-HRTB transaction helper compiles; owned-transaction helper compiles; `AsyncFnOnce` variants fail; template registry compiles and renders; `askama::filters::escape` output verified.
- Repository sources read this session: `ext.rs`, `config.rs`, `panel.rs`, `route.rs`, `ui/templates.rs`, `form.rs`, `query/write.rs`, `query/audit.rs`, `introspect/schema_graph.rs`, `request.rs`, `response.rs`, templates, `assets/js/admin.js`, `docs/extensibility.md`, `docs/frontend.md`, `docs/interactions.md`, `Cargo.toml`, `Cargo.lock`, `AGENTS.md`, `.planning/*`.

### Secondary (MEDIUM confidence)
- docs.rs/sea-orm `TransactionTrait::transaction` - the boxed HRTB precedent (`for<'c> FnOnce(&'c Self::Transaction) -> Pin<Box<dyn Future<...> + Send + 'c>>`).
- smallcultfollowing.com "Thoughts on async closures" - the HKT limitation behind Pitfall 6.
- users.rust-lang.org / StackOverflow threads on HRTB async closures - "not general enough" workarounds.
- W3C WAI Complex Images, Chrome accessibility guidance, USWDS data visualization, accessibility.build - chart accessibility (`role="img"`, title/desc + `aria-labelledby`, figure/figcaption, data table).
- alpinejs.dev/globals/alpine-store - store API and `$store`.
- WAI-ARIA APG Button pattern; SableUI/Krizaka/Bollard/SureUI confirm-button docs - arm UX practices (label change, live region, Esc/blur disarm, double-click guard, reduced motion).
- 21ar/open-ui Snippets 022 - via docs/interactions.md (the raw DESIGN.md fetch failed; the local page carries the distilled rules).

### Tertiary (LOW confidence)
- None.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - no new dependencies; versions verified in `Cargo.lock` and docs.rs.
- Architecture: MEDIUM - the integration points are verified in-repo, but the toolkit/widget/write-API shapes are discretion decisions validated by compile probes, not by an external standard.
- Pitfalls: HIGH for the compile-verified and in-repo ones; MEDIUM for the UX ones (arm store behavior is a recommended pattern, not a spec).

**Research date:** 2026-12-23
**Valid until:** 2027-01-22 (30 days) for the stack; the arm/Alpine UX guidance is fast-moving - re-check within 7 days if it becomes contested.

