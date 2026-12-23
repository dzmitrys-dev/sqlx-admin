# Phase 7: Extensibility: custom views, dashboards and row actions - Pattern Map

**Mapped:** 2026-12-23
**Files analyzed:** 17 (4 new modules, 1 new test file, 12 modified files)
**Analogs found:** 17 / 17 (2 partial - the SVG chart body and the HTML-escaping newtype have no in-repo analog)

All analog paths below are git-tracked source (verified with `git ls-files`).

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `crates/sqlx-admin-core/src/ext/kit.rs` (new) | utility (HTML builder) | transform | `crates/sqlx-admin-core/src/ui/templates.rs` + `src/form.rs` | role-match |
| `crates/sqlx-admin-core/src/ext/chart.rs` (new) | utility (renderer) | transform | `crates/sqlx-admin-core/src/ui/templates.rs` (`DashboardPage`) | partial |
| `crates/sqlx-admin-core/src/ext/widget.rs` (new) | service (registration + async handler) | request-response / batch | `crates/sqlx-admin-core/src/ext.rs` (`CustomView`) | exact |
| `crates/sqlx-admin-core/src/ext/registry.rs` (new) | store / registry | transform | `crates/sqlx-admin-core/src/ext.rs` (`Handler<T>`) + `src/config.rs` (`custom_view_named`) | exact |
| `crates/sqlx-admin-core/src/ext.rs` (modify) | facade + model (contexts) | request-response | itself | exact |
| `crates/sqlx-admin-core/src/config.rs` (modify) | config | CRUD over registration `Vec`s | itself | exact |
| `crates/sqlx-admin-core/src/panel.rs` (modify) | controller / dispatcher | request-response | itself | exact |
| `crates/sqlx-admin-core/src/ui/templates.rs` (modify) | view model | transform | itself | exact |
| `crates/sqlx-admin-core/templates/action.html` (modify) | template | transform | itself + `templates/detail.html` | exact |
| `crates/sqlx-admin-core/templates/dashboard.html` (modify) | template | transform | itself + `templates/list.html` | role-match |
| `crates/sqlx-admin-core/assets/js/admin.js` (modify) | client component | event-driven | itself (`recordActions`) | exact |
| `crates/sqlx-admin-core/src/query/audit.rs` (modify) | service | CRUD (audit insert) | itself | exact |
| `crates/sqlx-admin-core/tests/ext.rs` (new) | test | CRUD (DB-backed) | `crates/sqlx-admin-core/tests/query.rs` + `tests/support/mod.rs` | exact |
| `crates/sqlx-admin-e2e/src/lib.rs` (modify) | test fixture | request-response | itself | exact |
| `crates/sqlx-admin-e2e/tests/parity.rs` (modify) | test | request-response | itself | exact |
| `docs/extensibility.md` (modify) | docs | - | itself | exact |
| `examples/axum-saas-demo/src/main.rs` (modify) | example | request-response | itself | exact |

## Pattern Assignments

### `crates/sqlx-admin-core/src/ext/kit.rs` (utility, transform)

**Analog:** `crates/sqlx-admin-core/src/ui/templates.rs` (the escaping/render bridge) and `crates/sqlx-admin-core/src/form.rs` (pure helper module with unit tests beside it).

**Module-doc convention** (`ui/templates.rs:1-5`) - state the escaping contract at the top, since that is this module's whole job:
```rust
//! Askama view models and the render-to-response bridge.
//!
//! Templates own all markup; the structs here only hand them precomputed,
//! already-escaped-by-Askama values. No database value is ever marked as
//! trusted HTML.
```

**Escaping boundary** - the existing render bridge is where failures become typed errors (`ui/templates.rs:618-629`); the kit must mirror this and never return a bare `String`:
```rust
pub(crate) fn render(template: impl Template) -> Result<AdminResponse, AdminError> {
    let html = template.render().map_err(|error| AdminError::Internal {
        message: format!("template rendering failed: {error}"),
    })?;
    Ok(AdminResponse::html(StatusCode::OK, html))
}
```

**Test convention to copy** (`form.rs:356-471`): `#[cfg(test)] mod tests` in the same file, table-driven cases (see `the_widget_matrix_covers_the_v01_types`, `form.rs:440-460`). The kit's escaping matrix (`& < > " '`), raw opt-in and composition tests follow this shape.

**Core pattern:** `Html` newtype per RESEARCH Pattern 2 - `Html::text` delegates to `askama::filters::escape(value, askama::filters::Html)` (the same escaper the panel templates use), `Html::raw` is the only trusted-markup door, `impl fmt::Display`. Section composer (`ctx.section(title, html)` and friends) accumulates `Html` values.

---

### `crates/sqlx-admin-core/src/ext/chart.rs` (utility, transform)

**Analog:** `crates/sqlx-admin-core/src/ui/templates.rs` `DashboardPage` (precomputed view model that a template renders, `ui/templates.rs:283-343`).

**Structure pattern** (`ui/templates.rs:283-303`): the data is a plain struct with owned fields and doc comments on every field; rendering is a separate step:
```rust
/// The dashboard: schema summary and table index.
#[derive(Template)]
#[template(path = "dashboard.html")]
pub(crate) struct DashboardPage {
    /// The mount prefix every URL is built from.
    pub(crate) base_path: String,
    ...
}
```

**Markup convention** (`templates/dashboard.html:16-27`): semantic sections with `class="card"`, `<h2>`, badges and muted text - the chart figure/figcaption/table should read like the same design system.

**Partial match:** there is no SVG-generating code in the repo. Use RESEARCH "Accessible chart output" (same `ChartData` drives SVG and the data table) for the SVG body; copy the view-model shape and tests from `templates.rs`.

---

### `crates/sqlx-admin-core/src/ext/widget.rs` (service, request-response/batch)

**Analog:** `crates/sqlx-admin-core/src/ext.rs` `CustomView` - the exact registration convention (builder + `Handler<T>` + owned context + `#[must_use]`).

**Registration type** (`ext.rs:106-177`):
```rust
#[derive(Clone, PartialEq, Eq)]
pub struct CustomView {
    name: String,
    title: String,
    in_nav: bool,
    handler: Handler<ViewFn>,
}

impl CustomView {
    #[must_use]
    pub fn new<F, Fut>(name: impl Into<String>, title: impl Into<String>, handler: F) -> Self
    where
        F: Fn(ViewContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<AdminResponse, AdminError>> + Send + 'static,
    {
        Self {
            name: name.into(),
            title: title.into(),
            in_nav: true,
            handler: Handler::new(Arc::new(move |ctx| Box::pin(handler(ctx)))),
        }
    }

    /// Runs the handler.
    pub(crate) async fn run(&self, ctx: ViewContext) -> Result<AdminResponse, AdminError> {
        (self.handler)(ctx).await
    }
}
```

**Manual `Debug` because the handler is not `Debug`** (`ext.rs:114-122`) - every new registration type needs the same:
```rust
impl fmt::Debug for CustomView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CustomView")
            .field("name", &self.name)
            ...
            .finish_non_exhaustive()
    }
}
```

**Async handler type alias** (`ext.rs:54-58`):
```rust
pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;
type ViewFn = dyn Fn(ViewContext) -> BoxFuture<Result<AdminResponse, AdminError>> + Send + Sync;
```

**Widget assembly output** - one `WidgetOutput { title, slot, size, html }` per widget (RESEARCH Pattern 5), gathered in registration order before the synchronous dashboard render (`ui/templates.rs:310-343`). Declarative widgets (counter/link card/badge list) produce the same type; no-pool state is a muted body, never an unwrap (RESEARCH Pitfall 7).

---

### `crates/sqlx-admin-core/src/ext/registry.rs` (store, transform)

**Analog:** `crates/sqlx-admin-core/src/ext.rs` `Handler<T>` + `crates/sqlx-admin-core/src/config.rs` named lookup.

**Identity wrapper to reuse verbatim** (`ext.rs:60-99`):
```rust
pub(crate) struct Handler<T: ?Sized>(Arc<T>);

impl<T: ?Sized> PartialEq for Handler<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl<T: ?Sized> Deref for Handler<T> {
    type Target = T;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
```

**Lookup convention** (`config.rs:185-189`) - first match wins today; the registry must pick a collision policy and test it (RESEARCH Pitfall 11):
```rust
/// Finds a registered custom view by its URL segment.
#[must_use]
pub fn custom_view_named(&self, name: &str) -> Option<&CustomView> {
    self.custom_views.iter().find(|view| view.name() == name)
}
```

**Render-failure mapping:** same `AdminError::Internal { message }` shape as `ui/templates.rs:624-629`.

---

### `crates/sqlx-admin-core/src/ext.rs` (facade + model, modify)

**Analog:** itself.

**Context construction sites to extend** (the only ones; RESEARCH "Gaps" item 1):
- `ViewContext::new` at `ext.rs:203-221`, called from `panel.rs:123-131`. Needs `config: AdminConfig` and `graph: SchemaGraph` (cloned - `SchemaGraph: Clone`; never hold the read guard across an await, `panel.rs:73-81`).
- `ActionContext::new` at `ext.rs:463-483`, called from `panel.rs:397-406`. Needs `graph: SchemaGraph`.

**Accessor convention** (`ext.rs:223-257`, `485-543`): one `#[must_use]` getter per field, `_value()` naming only on `AdminConfig` fields.

**Write-helper home:** the layered API (D-11) extends `ActionContext` in this file - `write()` (boxed HRTB, RESEARCH Code Examples), `write_owned()`, `audit()`, typed `create`/`update`/`delete`, `form_fields()`/`parse_form()`. The raw escape hatch stays `pool()` (`ext.rs:491-495`).

**Existing redirect helpers to reuse, never re-format row URLs** (`ext.rs:545-571`):
```rust
pub fn redirect_to_row(&self) -> AdminResponse {
    self.see_other(&self.key.href(self.config.base_path_value(), self.table.id().name()))
}
```

**Test convention** (`ext.rs:574-669`): a `request(path)` helper, `AdminConfig::default().base_path("/admin")`, and assertions inside the handler closure (`a_view_handler_runs_with_its_context`, `ext.rs:633-654`). New compute tests (kit, widgets, registry) go in their modules; context/write tests go here or in `tests/ext.rs`.

---

### `crates/sqlx-admin-core/src/config.rs` (config, modify)

**Analog:** itself.

**Field + builder + accessor triple** (`config.rs:13-25`, `171-245`): private `Vec<...>` field, `#[must_use]` builder that pushes, `_value()` accessor, plus a `named` lookup. Copy exactly for `templates: Vec<TemplateEntry>` and `widgets: Vec<Widget>`:
```rust
#[must_use]
pub fn custom_view(mut self, view: CustomView) -> Self {
    self.custom_views.push(view);
    self
}

#[must_use]
pub fn custom_views_value(&self) -> &[CustomView] {
    &self.custom_views
}
```

**Read-only filtering** (`config.rs:229-237`) - the visibility rule any new action surface must respect:
```rust
pub fn visible_row_actions_for<'a>(&'a self, table: &'a str) -> impl Iterator<Item = &'a RowAction> + 'a {
    self.row_actions_for(table)
        .filter(|action| !self.read_only || action.method() == crate::ext::ActionMethod::Get)
}
```

**Order test to mirror** (`config.rs:378-406`, `custom_views_register_in_order`) - widgets must register in order too (RESEARCH Pitfall 13):
```rust
let names: Vec<&str> = config.custom_views_value().iter().map(CustomView::name).collect();
assert_eq!(names, ["reports", "settings"]);
```

---

### `crates/sqlx-admin-core/src/panel.rs` (controller, modify)

**Analog:** itself.

**Custom-view runner - the construction site to extend and its `nav_is_empty` bug** (`panel.rs:115-133`; RESEARCH Pitfall 4 - compute emptiness from `nav_items.is_empty()`, not `graph.is_empty()`):
```rust
let context = crate::ext::ViewContext::new(
    request,
    self.pool.clone(),
    self.config.base_path_value().to_owned(),
    csrf.token().to_owned(),
    crate::ui::templates::nav_items(&self.config, graph, None, Some(view.name())),
    graph.is_empty(),
    view.title().to_owned(),
);
view.run(context).await
```

**Row-action dispatch - method gate, CSRF gate, context build** (`panel.rs:369-408`):
```rust
let required = match registered.method() {
    crate::ext::ActionMethod::Get => Method::GET,
    crate::ext::ActionMethod::Post => Method::POST,
};
if effective != required {
    return Err(AdminError::MethodNotAllowed { allowed: vec![required] });
}
if required == Method::POST {
    self.authorize_mutation(&request)?;
}
let key = crate::query::PrimaryKey::decode(pk)?;
let context = crate::ext::ActionContext::new(/* config, pool, info.clone(), key, pk, action, csrf, request */);
return registered.run(context).await;
```

**Mutation gate - read-only first, then CSRF** (`panel.rs:615-634`): any write helper must call the same `read_only_value()` check (RESEARCH Pitfall 8).

**Masked-column gate** (`panel.rs:636-659`): typed action writes must apply the same `(table, column)` check and return `AdminError::MaskedColumn` (RESEARCH Pitfall 9).

**Dashboard branch** (`panel.rs:194-207`): `home_view` short-circuit before the default dashboard; widget gathering goes between `schema_snapshot()` and `dashboard_page(...)`.

**Test convention** (`panel.rs:708-1167`): `panel_with_table_config(config)` helper, full dispatch through `handle(request(...))`, and the existing action tests to extend (`a_post_row_action_needs_the_post_method`, `panel.rs:969-989`; `a_post_row_action_requires_csrf`, `991-1008`).

---

### `crates/sqlx-admin-core/src/ui/templates.rs` (view model, modify)

**Analog:** itself.

**`ActionView` - extend with arm fields, do not add markup elsewhere** (`templates.rs:51-83`):
```rust
pub(crate) struct ActionView {
    pub(crate) label: String,
    /// `get` renders a link, `post` a CSRF-checked form.
    pub(crate) method: &'static str,
    pub(crate) url: String,
    pub(crate) confirm: Option<String>,
    pub(crate) danger: bool,
}

impl ActionView {
    pub(crate) fn for_row(config: &AdminConfig, table: &TableInfo, key: &crate::query::PrimaryKey) -> Vec<Self> {
        config.row_actions_for(table.id().name())
            .map(|action| Self {
                method: action.method().as_lower(),
                url: key.action_href(config.base_path_value(), table.id().name(), action.name()),
                ...
            })
            .collect()
    }
}
```

**`DashboardPage` - add the widget grid fields here** (`templates.rs:283-303`) and render them in `dashboard_page` (`310-343`). Keep the struct `pub(crate)` with precomputed values (RESEARCH anti-pattern: no new public Askama view structs).

**Naming hazard:** this file already imports `crate::form::Widget` (`templates.rs:13`). A new `ext::widget::Widget` must be imported qualified or renamed - do not shadow the form control enum.

**Render tests to extend** (`templates.rs:870-907` `list_actions_render_as_links_and_csrf_forms`, `1092-1105` `hostile_values_are_escaped`): assert arm attributes appear only for danger actions and that hostile labels stay escaped.

---

### `crates/sqlx-admin-core/templates/action.html` (template, modify)

**Analog:** itself + the Delete arm in `templates/detail.html`.

**Current markup (the inline `confirm()` that must become the no-JS path)** (`action.html:1-8`):
```html
{% if action.method == "post" %}
<form class="action-form" method="post" action="{{ action.url }}"{% if let Some(confirm) = action.confirm %} onsubmit="return confirm('{{ confirm }}')"{% endif %}>
  <input type="hidden" name="_csrf" value="{{ csrf_token }}">
  <button type="submit" class="button button--small{% if action.danger %} button--danger{% endif %}">{{ action.label }}</button>
</form>
{% else %}
<a class="button button--small{% if action.danger %} button--danger{% endif %}" href="{{ action.url }}"{% if let Some(confirm) = action.confirm %} onclick="return confirm('{{ confirm }}')"{% endif %}>{{ action.label }}</a>
{% endif %}
```

**Reference implementation of the arm** (`detail.html:29-64`): hidden real form + visible armed button + `role="status"` hint + `<noscript>` fallback:
```html
<div class="record-actions" x-data="recordActions" @keydown.escape.window="cancel()">
  <form x-ref="deleteForm" method="post" action="{{ action }}" hidden>
    <input type="hidden" name="_csrf" value="{{ csrf_token }}">
  </form>
  <button type="button" class="button button--danger delete-confirm"
          :class="armed ? 'delete-confirm--armed' : ''"
          :style="blurStyle" @click="deleteTap()" @keydown.escape.prevent="cancel()"
          :disabled="busy" :aria-label="armed ? 'Confirm deletion' : 'Delete record'"
          :aria-pressed="armed ? 'true' : 'false'">
    <span x-text="armed ? 'Confirm' : 'Delete'"></span>
  </button>
  <span class="delete-confirm-hint" role="status" x-cloak x-show="armed" x-transition.opacity>Press again to confirm. Esc to cancel.</span>
  <noscript>
    <form method="post" action="{{ action }}">
      <input type="hidden" name="_csrf" value="{{ csrf_token }}">
      <button type="submit" class="button button--danger">Delete</button>
    </form>
  </noscript>
</div>
```

Parity is enforced by a shared include: `action.html` is included by both `list.html:94-96` and `detail.html:60-62`, so one edit covers both pages.

---

### `crates/sqlx-admin-core/templates/dashboard.html` (template, modify)

**Analog:** itself + `templates/list.html` (section/grid markup conventions).

**Current structure to wrap** (`dashboard.html:1-29`): header stats, refresh banner, empty state, then one `<section class="card">` table index. The widget grid (`top` full width, `main` wide, `side` narrow) goes around this; the table index stays a full-width card below (RESEARCH Open Question 6).

**Markup conventions to copy** (`dashboard.html:16-27`): semantic `<section class="card">` + `<h2>` + `<ul>`/badges/`class="muted"`. No inline styles; classes come from the design system (`list.html:70-104` shows the table-wrap/table/badge vocabulary).

---

### `crates/sqlx-admin-core/assets/js/admin.js` (client component, modify)

**Analog:** itself - `recordActions` (`admin.js:63-107`) is the arm's reference behavior:
```js
Alpine.data("recordActions", () => ({
  armed: false,
  busy: false,
  blur: 0,
  _token: 0,
  reduceMotion: window.matchMedia("(prefers-reduced-motion: reduce)").matches,
  async deleteTap() {
    if (this.busy) { return; }
    if (!this.armed) {
      this.busy = true;
      const token = ++this._token;
      if (!this.reduceMotion) { this.blur = 4; }
      await this.wait(this.reduceMotion ? 0 : 80);
      if (token !== this._token) { return; }
      this.armed = true;
      ...
```
New code follows the same shape: `Alpine.store("armedAction", {...})` for the single-armed invariant plus a per-button `Alpine.data("armedAction", (id) => ...)` (RESEARCH "Arm store"). Keep the double-tap guard (`busy`/`_token`), reduced-motion check, and no auto-timeout (D-06, RESEARCH Open Question 7).

---

### `crates/sqlx-admin-core/src/query/audit.rs` (service, modify)

**Analog:** itself.

**The `pub(crate)` function the closure-path helper must expose publicly** (`audit.rs:71-98`; RESEARCH "Gaps" item 2):
```rust
pub(crate) async fn record_audit(
    transaction: &mut Transaction<'_, Postgres>,
    record: AuditRecord<'_>,
) -> Result<(), sqlx::Error> {
    let mut builder = QueryBuilder::<Postgres>::new("INSERT INTO ");
    builder.push(AUDIT_TABLE);
    ...
    builder.push_bind(record.actor.map(|actor| actor.id().to_owned()));
```

**The actor/masking input type to reuse** (`audit.rs:47-53`):
```rust
pub struct AuditContext<'a> {
    pub actor: Option<&'a AdminActor>,
    pub masked: &'a [(String, String)],
}
```

**Policy:** the public wrapper takes the actor from the request (`ActionContext::actor()`), never from a handler argument, and applies the same masked redaction (`row_json`, `audit.rs:168-184`). Typed ops call `write::create_record/update_record/delete_record` (which already audit, `write.rs:184-196, 264-276, 307-319`) instead of inserting their own row.

---

### `crates/sqlx-admin-core/tests/ext.rs` (new, DB-backed test)

**Analog:** `crates/sqlx-admin-core/tests/query.rs` + `tests/support/mod.rs`.

**Harness entry** (`tests/support/mod.rs:35-123`): `TestDb::setup()` returns `Option<Self>` (skip when `DATABASE_URL` is unset), `db.pool()`, `db.apply(sql)`, `db.teardown().await`.

**Standard test prologue to copy** (`tests/query.rs:14-57`):
```rust
mod support;

use sqlx::PgPool;
use sqlx_admin_core::{AdminConfig, AdminPanel, AdminRequest, ...};
use support::TestDb;

async fn connected_panel(db: &TestDb) -> Result<AdminPanel, Box<dyn std::error::Error>> {
    let config = AdminConfig::default().allowed_schemas(vec![db.schema().to_owned()]);
    Ok(AdminPanel::connect(config, db.pool().clone()).await?)
}

let Some(db) = TestDb::setup().await else { return Ok(()) };
// ... fixture DDL via db.apply(...)
db.teardown().await;
```

**CSRF + POST helper to reuse** (`tests/query.rs:59-101`): `csrf_pair(&panel)` reads the cookie and the `<meta name="csrf-token">` value; `post_form(path, cookie, pairs)` builds the urlencoded body with the `sqlx_admin_csrf` cookie. Required for the `ctx.write` commit/rollback and audit-attribution tests.

**Cases to cover** (RESEARCH Phase Requirements → Test Map): `write()` commits on `Ok` / rolls back on `Err`; read-only rejects; typed create/update/delete writes the audit row with the request actor; masked column rejected; `parse_form`/`form_fields` round-trip.

---

### `crates/sqlx-admin-e2e/src/lib.rs` (test fixture, modify)

**Analog:** itself.

**Case table** (`e2e/src/lib.rs:22-31`, `90-122`): extension routes are already listed with nothing registered -
```rust
// The extension routes parse in core even with nothing registered.
get("/views/reports"),
get("/users/42/actions/inspect"),
```
New cases for a registered custom view GET and a danger POST action with CSRF need a panel that has the registrations; `core_response` stays the oracle (no hardcoded expectations).

**Helpers** (`e2e/src/lib.rs:34-67`): `get`, `post`, `head`, `options` build a `Case`; add no per-adapter filtering.

---

### `crates/sqlx-admin-e2e/tests/parity.rs` (test, modify)

**Analog:** itself.

**Panel factory the cases run against** (`parity.rs:46-49`):
```rust
fn panel() -> AdminPanel {
    AdminPanel::new(AdminConfig::default())
}
```
If the new cases need registered views/actions, register them here (and in `tests/axum.rs` / `tests/actix.rs` if those tables change) so Axum, Actix and core all see the same config. Equality assertion loop to keep unchanged (`parity.rs:138-166`).

---

### `docs/extensibility.md` (docs, modify)

**Analog:** itself.

**Sections to extend in place** (`docs/extensibility.md:54-135`): custom views table (`60-78`), custom dashboards (`80-94`), row actions table (`96-135`). The last paragraph is the one this phase changes (`133-135`):
> Custom actions do their own database work. The panel does not write audit rows for them: if the action mutates data, it owns its transaction and any audit trail it wants to keep.

Update it to describe the layered write API (typed ops audit; the closure path audits only via the helper; raw `pool()` is the escape hatch) and the arm UX. Per the docs contract (AGENTS.md), also check `README.md` and both `llms.txt` files for feature lists.

---

### `examples/axum-saas-demo/src/main.rs` (example, modify)

**Analog:** itself.

**Registration demo to extend** (`examples/axum-saas-demo/src/main.rs:76-123`): the `Insights` view uses `ctx.pool()` with a no-pool fallback and `ctx.page(&body)`; the `Promote` action is a `.post().confirm(...)` mutation. Show the new surfaces here (kit helpers in the view, a dashboard widget, a write-helper action) so the doctest-style example stays compile-checked.

## Shared Patterns

### HTML escaping
**Source:** `crates/sqlx-admin-core/src/ui/templates.rs` (the Askama escaping model) + RESEARCH Pattern 2.
**Apply to:** `ext/kit.rs`, `ext/chart.rs`, `ext/widget.rs`, `ext/registry.rs`, `templates/action.html`, `templates/dashboard.html`.
**Rule:** every Rust-built fragment goes through `Html::text` (backed by `askama::filters::escape(_, askama::filters::Html)`); only `Html::raw` marks trusted markup; attribute values are escaped with the same function. Never `format!` a request-derived value into HTML. `ctx.page(&str)` stays raw by design (`ext.rs:259-276`, `docs/extensibility.md:72-75`).

### Typed errors, zero panics
**Source:** `crates/sqlx-admin-core/src/error.rs` (`AdminError` variants: `CsrfInvalid`, `ReadOnly`, `MaskedColumn`, `Forbidden`, `BadRequest { message }`, `NotFound { path }`, `MethodNotAllowed { allowed }`, `NotImplemented { route }`, `Internal { message }`).
**Apply to:** every new helper and handler path.
**Rule:** no `.unwrap()`/`.expect()` outside tests/examples; template failures become `AdminError::Internal { message }` (`ui/templates.rs:624-629`); missing pool is `AdminError::Internal { message: "the panel is not connected to a database" }` (`panel.rs:95-97`).

### Registration identity
**Source:** `crates/sqlx-admin-core/src/ext.rs:60-99` (`Handler<T>`).
**Apply to:** `Widget`, template-registry entries, any new registration type.
**Rule:** closures always live behind `Handler<T>` so `AdminConfig` keeps `PartialEq + Eq`; registrations are `Vec`s in registration order (never `HashMap`).

### Mutation gates (order matters)
**Source:** `crates/sqlx-admin-core/src/panel.rs:615-659`.
**Apply to:** `ActionContext::write`, `write_owned`, typed `create`/`update`/`delete`.
**Rule:** check `read_only_value()` first (`AdminError::ReadOnly`), then masked `(table, column)` pairs (`AdminError::MaskedColumn`); CSRF stays at the dispatcher for POST actions. A GET action can still call a write helper, so the helper itself must gate.

### View models stay `pub(crate)`
**Source:** `crates/sqlx-admin-core/src/ui/templates.rs` (structs with precomputed values; templates own markup).
**Apply to:** widget grid models, `ActionView` arm fields.
**Rule:** extension output enters the page only through `custom.html`'s `{{ content|safe }}` (`templates/custom.html:7-9`) or through fields the template escapes normally.

### Tests beside the module + DB-backed suite
**Source:** `ext.rs:574-669`, `form.rs:356-471`, `templates.rs:724-1106`, `tests/query.rs` + `tests/support/mod.rs`.
**Rule:** pure logic (kit escaping, widget ordering, registry lookup) gets `#[cfg(test)] mod tests` in the module; anything needing PostgreSQL goes to `tests/ext.rs` with `TestDb` and skips cleanly without `DATABASE_URL`.

### Docs with the code
**Source:** AGENTS.md documentation contract; `docs/extensibility.md` is the page for this phase; UI decisions go to `docs/frontend.md`, interaction rules to `docs/interactions.md`.

## No Analog Found

Files or parts of files with no close match in the codebase (planner should use RESEARCH.md patterns instead):

| File / part | Role | Data Flow | Reason |
|-------------|------|-----------|--------|
| `ext/kit.rs` - `Html` newtype itself | utility | transform | No Rust-side HTML builder exists; all HTML comes from Askama templates today. Use RESEARCH Pattern 2 + `askama::filters::escape`. |
| `ext/chart.rs` - SVG chart geometry | utility | transform | No SVG or chart code in the repo. Use RESEARCH "Accessible chart output" and keep the data table generated from the same `ChartData`. |
| `ext/widget.rs` - `WidgetOutput` grid placement | service | batch | No dashboard widget concept exists; `dashboard.html` is a single card. Use RESEARCH Pattern 5 and Open Question 6's placement mapping. |
| `assets/js/admin.js` - shared arm store | client component | event-driven | `recordActions` (`admin.js:63-107`) is per-record local state; D-06's "at most one armed" needs a shared store. Use RESEARCH "Arm store". |

## Metadata

**Analog search scope:** `crates/sqlx-admin-core/src` (`ext.rs`, `config.rs`, `panel.rs`, `route.rs`, `form.rs`, `error.rs`, `lib.rs`, `ui/templates.rs`, `query/write.rs`, `query/audit.rs`), `crates/sqlx-admin-core/templates`, `crates/sqlx-admin-core/assets/js`, `crates/sqlx-admin-core/tests`, `crates/sqlx-admin-e2e`, `examples/axum-saas-demo`, `docs`.
**Files scanned:** 22
**Pattern extraction date:** 2026-12-23
