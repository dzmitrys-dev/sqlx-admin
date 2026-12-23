---
title: Extensibility
description: Custom views, dashboards, widgets, bulk actions, field renderers and row actions with async closures.
nav: extensibility
---

# Extensibility

The panel is a library, not a fixed product: you can add your own pages,
replace the dashboard, attach actions to table rows, register dashboard
widgets, render custom cells and run bulk actions without forking it or
writing a trait impl. Every extension is an async closure registered on
`AdminConfig`.

```rust
use http::StatusCode;
use sqlx_admin::{
    AdminConfig, AdminError, AdminResponse,
    ext::{CustomView, RowAction},
};

let config = AdminConfig::new()
    .custom_view(CustomView::new("insights", "Insights", |ctx| async move {
        let Some(pool) = ctx.pool() else {
            return ctx.page("<p>No database connection.</p>");
        };
        let users: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
            .fetch_one(pool)
            .await?;
        ctx.page(&format!("<p>{users} users</p>"))
    }))
    .row_action(
        RowAction::new("users", "promote", "Promote", |ctx| async move {
            let Some(pool) = ctx.pool() else {
                return Err(AdminError::Internal {
                    message: "no database".to_owned(),
                });
            };
            let id: i64 = ctx.primary_key().parts()[0]
                .parse()
                .map_err(|_| AdminError::BadRequest {
                    message: "the id is not a number".to_owned(),
                })?;
            sqlx::query("UPDATE users SET feeling = 'happy' WHERE id = $1")
                .bind(id)
                .execute(pool)
                .await?;
            Ok(ctx.redirect_to_row())
        })
        .post()
        .confirm("Mark this user as happy?"),
    );
```

## Custom views

`CustomView::new(name, title, handler)` registers a page at
`{base_path}/views/{name}`. It is listed in the sidebar under the tables (with
its `title`) unless you call `.hide_from_nav()`.

The handler receives an owned `ViewContext`:

| Method | Returns |
| --- | --- |
| `ctx.request()` | The `AdminRequest` that reached the view. |
| `ctx.actor()` | The authenticated `AdminActor`, when the app provided one. |
| `ctx.pool()` | The `PgPool`, when the panel is connected. |
| `ctx.base_path()` | The mount prefix, for building links. |
| `ctx.csrf_token()` | The signed CSRF token of this request. |
| `ctx.title()` | The registered title. |
| `ctx.config()` | The `AdminConfig` at dispatch time. |
| `ctx.graph()` | A snapshot of the schema graph. |
| `ctx.page(html)` | The HTML wrapped in the standard admin shell. |
| `ctx.page_html(html)` | The same shell for a kit `Html` value. |
| `ctx.section(title, body)` | One titled section inside the shell. |
| `ctx.render_template(name)` | The registered template rendered inside the shell. |

`page()` is the common path: your content renders inside the same sidebar,
top bar and theme as every other page. It inserts the HTML as-is, so it is
your responsibility to escape anything that came from a user - the panel's
own templates escape automatically, but a custom view is plain Rust. The
toolkit below exists so you rarely build that string by hand.

Return any `AdminResponse` instead when you need full control (JSON, a bare
text body, a redirect): `Ok(AdminResponse::json(StatusCode::OK, value))`.

## The view toolkit

The kit builds HTML that is escaped by construction. `Html::text(value)` runs
every value through Askama's own HTML escaper (the one the panel's templates
use); `Html::raw(markup)` is the only, explicitly documented door for trusted
markup. No kit helper returns a bare `String`.

```rust
use sqlx_admin::ext::{
    CustomView, Html,
    kit::{BadgeTone, Page, badge, schema_table, toolbar},
};

.custom_view(CustomView::new("reports", "Reports", |ctx| async move {
    let table = schema_table(ctx.graph(), "users")?;
    let page = Page::new()
        .section("Schema", table)
        .section(
            "Status",
            toolbar(vec![
                badge("healthy", BadgeTone::Neutral),
                badge("2 warnings", BadgeTone::Danger),
                Html::text(" checked just now"),
            ]),
        )
        .render();
    ctx.page_html(page)
}))
```

- `card(title, body)` - one titled card.
- `badge(label, tone)` - a pill in the neutral or danger tone.
- `toolbar(items)` - a toolbar row around its items, in order.
- `schema_table(graph, table)` - one allowlisted relation as a table of
  columns, types and flags; an unknown table is a typed `NotFound`.
- `Page::new().section(title, body).push(fragment).render()` - the section
  composer, rendered in registration order; `push` adds a bare fragment
  between sections.

`ctx.page(html)` stays the raw escape hatch for arbitrary markup,
`ctx.page_html(html)` takes the typed value and `ctx.section(title, body)`
wraps one section in the shell.

## The template registry

When a view (or a widget) should render your own Askama template, register it
by name instead of pasting HTML:

```rust
use askama::Template;
use sqlx_admin::ext::{RenderContext, TemplateEntry};

#[derive(Template)]
#[template(source = "<p>Mounted at {{ base }}</p>", ext = "html")]
struct Where {
    base: String,
}

let config = AdminConfig::new().template(TemplateEntry::new(
    "where",
    |context: &RenderContext| Where {
        base: context.base_path().to_owned(),
    },
));
```

A `TemplateEntry` stores a factory, not a template instance: the factory runs
for every render with a `RenderContext` (`base_path`, `csrf_token`, `actor`,
`pool`, `graph`, `config` and `request`), so the template always sees current
values. `ctx.render_template("where")` renders it inside the admin shell; an
unknown name or an Askama error is a typed `AdminError::Internal`. Duplicate
names keep the first registration, the same rule as custom views and field
renderers.

## Custom dashboards

The home page (`/`) is a view like any other once you point it at one:

```rust
let config = AdminConfig::new()
    .custom_view(CustomView::new("home", "Overview", |ctx| async move {
        ctx.page("<h2>Welcome back</h2>")
    }))
    .home_view("home");
```

If the named view is not registered, the built-in table index renders - a
typo never breaks the panel. A view used as the dashboard can still be hidden
from the nav if you want it reachable only at `/`.

Widgets are the other path: they extend the default dashboard and keep the
table index, while a `home_view` replaces the page entirely (the widgets do
not run then).

## Dashboard widgets

Register widgets on the config, in the order they should render:

```rust
use sqlx_admin::ext::{
    ChartData, ChartKind, Widget, WidgetSize, WidgetSlot, kit::BadgeTone,
};

let config = AdminConfig::new()
    .dashboard_widget(Widget::counter("Users", "users"))
    .dashboard_widget(Widget::counter_exact("Orders", "orders").slot(WidgetSlot::Side))
    .dashboard_widget(Widget::link("Docs", "Extension guide", "/docs"))
    .dashboard_widget(
        Widget::badges("Health", vec![("database".to_owned(), BadgeTone::Neutral)])
            .size(WidgetSize::Large),
    )
    .dashboard_widget(Widget::new("Trend", |_ctx| async move {
        Ok(ChartData::new("Signups")
            .point("Jan", 12.0)
            .point("Feb", 18.0)
            .render(ChartKind::Bar))
    }));
```

Three registration shapes, all producing the same grid entry:

| Shape | Constructor | Notes |
| --- | --- | --- |
| Async closure | `Widget::new(title, handler)` | The handler receives a `WidgetContext` and returns `Result<Html, AdminError>`. |
| Declarative | `Widget::counter`, `counter_exact`, `link`, `badges` | Builds the same `Widget` as a closure; the grid cannot tell them apart. |
| Explicit grid | `.slot(WidgetSlot)` and `.size(WidgetSize)` | Placement and width, chainable on any shape. |

- Slots: `Top` is a full-width row above the columns, `Main` the wide column
  (the default) and `Side` the narrow one.
- Sizes: `Small` caps its card width, `Medium` (the default) fills one grid
  track, and `Large` spans its whole row.
- Below 768 px the grid is one column; the DOM order (`top`, `main`, `side`,
  then the table index) is the reading order.
- `WidgetContext` carries the same request-scoped data as a view (`config`,
  `graph`, `pool`, `request`, `csrf_token`, `actor`, `base_path`), and
  `RenderContext::from` accepts it, so a widget can render a registered
  template too: `ctx.render_template("name")` returns its `Html`.
- `Widget::counter` reads PostgreSQL's `reltuples` estimate (cheap on large
  tables); `counter_exact` runs `count(*)`. Without a pool, or for a table the
  graph does not own, the body is a muted state, never an error.
- Charts are plain `ChartData` rendered as `ChartKind::Bar`, `Line`,
  `Sparkline` or `Donut`: inline SVG plus a data table inside a `<details>`
  disclosure, both generated from the same points so they cannot disagree. A
  chart with no points renders the documented empty-state sentence.

## Row actions

`RowAction::new(table, name, label, handler)` attaches a button to every row of
`table`:

- The list page gets a trailing **Actions** column (only when the table has
  actions and a primary key).
- The record page shows the same buttons next to Edit and Delete.

By default an action is a `GET` link. Chain `.post()` for a mutation: the
button then renders as a real `<form method="post">` carrying the CSRF token,
so it works without JavaScript, and the dispatcher verifies the token and the
read-only mode before the handler runs. `.danger()` colors it as destructive,
`.confirm("...")` supplies the confirmation text, rendered as a
`data-confirm` attribute and asked by a delegated listener - never inline
JavaScript.

The handler receives an owned `ActionContext`:

| Method | Returns |
| --- | --- |
| `ctx.table()` | The `TableInfo` of the row. |
| `ctx.primary_key()` | The decoded `PrimaryKey`. |
| `ctx.pk_segment()` | The raw key segment from the URL. |
| `ctx.action()` | The registered action name. |
| `ctx.request()` | The `AdminRequest`. |
| `ctx.actor()` | The authenticated `AdminActor`. |
| `ctx.pool()` | The `PgPool`, when connected. |
| `ctx.config()` | The `AdminConfig`. |
| `ctx.graph()` | A snapshot of the schema graph. |
| `ctx.csrf_token()` | The signed CSRF token. |
| `ctx.redirect_to_row()` | A `303` back to the record page. |
| `ctx.redirect_to_list()` | A `303` back to the table. |
| `ctx.see_other(url)` | A `303` to any location. |

Under read-only mode `POST` actions are hidden from the UI and rejected by the
dispatcher; `GET` actions still run. An action registered as `POST` answers
`405` to a `GET` request, and an unknown action name is a `404` - the route
never guesses.

### The arm

A danger-styled action - `.danger()`, whether a `GET` link or a `POST` form -
arms on the first tap instead of running: the label swaps in place, the
button takes the armed pill and `aria-pressed` follows (buttons only; a link
relies on the live announcement). The second tap
commits. `Esc`, a click outside and focus loss cancel, and at most one danger
control is armed per page (the record Delete shares the same state). There is
no auto-timeout. The confirmation is a JavaScript enhancement: without
JavaScript the destructive control submits without a prompt (AR-07-01), and
the arm is unavailable too. Inline `onclick`/`onsubmit` handlers are never
emitted - the message stays a data attribute.

## Writing from an action

`ActionContext` exposes the same write layers the built-in pages use, from
lowest to highest:

| Layer | API | Audit |
| --- | --- | --- |
| Raw pool | `ctx.pool()` | None - you own the SQL and the transaction. |
| Managed transaction | `ctx.write(\|tx\| Box::pin(async move { ... }))` | Only through `ctx.audit(...)`. |
| Manual transaction | `ctx.write_owned(...)` | Only through `ctx.audit(...)`; commit is yours. |
| Typed operations | `ctx.create`, `ctx.update`, `ctx.delete` | Automatic: the audit row commits with the mutation. |
| Form API | `ctx.form_fields()`, `ctx.record_fields()`, `ctx.parse_form(&fields)` | - |

```rust
use sqlx_admin::{AdminError, form::FieldValue, query::write::WriteError};

.row_action(
    RowAction::new("users", "promote", "Promote", |ctx| async move {
        // The typed path: one transaction, RETURNING and the audit row.
        let fields = ctx.form_fields();
        let values = fields
            .iter()
            .map(|field| match field.name() {
                "feeling" => FieldValue::Value("happy".to_owned()),
                _ => FieldValue::Missing,
            })
            .collect::<Vec<_>>();
        match ctx.update(ctx.primary_key(), &fields, &values).await {
            Ok(()) => Ok(ctx.redirect_to_row()),
            Err(WriteError::Admin(error)) => Err(error),
            Err(WriteError::Constraint(messages)) => Err(AdminError::BadRequest {
                message: messages
                    .iter()
                    .map(|message| format!("{}: {}", message.column, message.message))
                    .collect::<Vec<_>>()
                    .join("; "),
            }),
        }
    })
    .post()
    .danger()
    .confirm("Mark this user as happy?"),
)
```

- `ctx.write` opens one transaction, commits when the closure returns `Ok`
  and rolls back on `Err`; the closure must box its future
  (`Box::pin(async move { ... })`) because it borrows the transaction.
- `ctx.audit(tx, action, before, after)` writes one audit row inside the
  caller's transaction. The actor always comes from the request (never a
  handler argument) and masked columns are redacted from the stored JSON, so
  a handler can forge neither.
- `ctx.create(fields, values)` returns the new `PrimaryKey`;
  `ctx.update(key, fields, values)` and `ctx.delete(key)` act on one record.
  They run the same gates and the same masked-column rule as the CRUD pages,
  then delegate to the audited write path.
- `ctx.form_fields()` is the create form of the table, `ctx.record_fields()`
  the prefilled edit form of the acted-on record, and `ctx.parse_form(&fields)`
  turns the submitted body into one tri-state value per field.
- Every helper gates in order: read-only first (`AdminError::ReadOnly`), then
  `POST` only (`AdminError::MethodNotAllowed`), then the pool
  (`AdminError::Internal` when the panel has no database). A `GET` action can
  therefore never mutate through these helpers - the raw `pool()` remains the
  documented escape hatch for a developer who owns the SQL.

## Bulk actions

`BulkAction::new(table, name, label, handler)` adds a multi-row action to the
list page of `table`:

```rust
use sqlx_admin::ext::BulkAction;

let config = AdminConfig::new().bulk_action(
    BulkAction::new("orders", "delete", "Delete", |ctx| async move {
        for key in ctx.keys() {
            ctx.delete(key).await?;
        }
        Ok(ctx.redirect_to_list())
    })
    .danger()
    .confirm("Delete the selected orders?"),
);
```

- **Route:** `POST {base_path}/{table}/actions/{name}`. A `GET` answers `405`
  with `Allow: POST`; the route is POST-only, so the check runs before the
  table is resolved.
- **Reservation:** `actions` is reserved as the second path segment, so
  `/{table}/actions/{name}` is always a bulk action - while `/{table}/actions`
  stays the row whose primary key is literally `actions`.
- **Registration:** `AdminConfig::bulk_action` keeps registration order;
  `bulk_actions_for(table)` returns one table's actions and
  `visible_bulk_actions_for` hides every one of them in read-only mode (a bulk
  action is always a mutation).
- **Dispatch:** the dispatcher resolves the table through the graph, finds the
  registered action, runs the read-only and CSRF gates, then parses the body.
  Every `pk` pair is decoded, duplicates collapse into their first position
  and every key is arity-checked against the table before the handler sees it;
  an empty selection is a typed `400`.
- **Context:** `BulkActionContext` exposes `ctx.table()`, `ctx.keys()` (the
  decoded keys in submission order), `ctx.action()`, the request accessors
  (`actor`, `request`, `csrf_token`, `base_path`), `redirect_to_list`,
  `see_other` and the full write surface above - `write`, `write_owned`,
  `audit` per key, `create`, `update`, `delete`, `form_fields` and
  `parse_form`.
- **List page:** when the table has bulk actions, the list gains a leading
  selection column (a select-all checkbox and one checkbox per keyed row) and
  a toolbar form carrying the CSRF input with one submit button per action.
  The checkboxes join that external form with `form=`, so the selection
  submits the same pairs without JavaScript; the buttons are disabled while
  nothing is selected (with JavaScript) and the native `confirm()` asks before
  a configured action runs.

## Field renderers

`FieldRenderer::new(table, column, handler)` changes how one column of one
table renders on the list and detail pages, without forking the templates:

```rust
use sqlx_admin::ext::{FieldRenderer, Html};

let config = AdminConfig::new().field_renderer(FieldRenderer::new(
    "users",
    "feeling",
    |cell, _table| Html::raw(format!(r#"<span class="badge">{}</span>"#, Html::text(cell))),
));
```

- The lookup is an exact `(table, column)` match; a duplicate registration
  keeps the first one, the same rule as custom views and templates.
- The handler receives the decoded `Cell` and the owning `TableInfo`, and
  returns `Html` - text is escaped by the kit unless it explicitly opts into
  raw markup.
- Masking runs first: on both pages the renderer sees the masked text
  (`********`), never a masked column's real value.
- Only the registered cell changes: the `td` keeps its title and NULL class,
  the default text/link rendering stays for every other column, and on the
  detail page NULL display, foreign-key links and the JSON block keep
  precedence over the renderer.
