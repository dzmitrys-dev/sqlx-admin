---
title: Extensibility
description: Custom views, dashboards and row actions with async closures.
nav: extensibility
---

# Extensibility

The panel is a library, not a fixed product: you can add your own pages,
replace the dashboard and attach actions to table rows without forking it or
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
| `ctx.page(html)` | The HTML wrapped in the standard admin shell. |

`page()` is the common path: your content renders inside the same sidebar,
top bar and theme as every other page. It inserts the HTML as-is, so it is
your responsibility to escape anything that came from a user - the panel's
own templates escape automatically, but a custom view is plain Rust.

Return any `AdminResponse` instead when you need full control (JSON, a bare
text body, a redirect): `Ok(AdminResponse::json(StatusCode::OK, value))`.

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
`.confirm("...")` asks the browser to confirm first.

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
| `ctx.csrf_token()` | The signed CSRF token. |
| `ctx.redirect_to_row()` | A `303` back to the record page. |
| `ctx.redirect_to_list()` | A `303` back to the table. |
| `ctx.see_other(url)` | A `303` to any location. |

Under read-only mode `POST` actions are hidden from the UI and rejected by the
dispatcher; `GET` actions still run. An action registered as `POST` answers
`405` to a `GET` request, and an unknown action name is a `404` - the route
never guesses.

Custom actions do their own database work. The panel does not write audit rows
for them: if the action mutates data, it owns its transaction and any audit
trail it wants to keep.
