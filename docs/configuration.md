---
title: Configuration
description: Builder options, table configuration and query parameters for sqlx-admin.
nav: configuration
---

# Configuration

Everything is configured with `AdminConfig` at startup. The table below lists
the options the workspace ships today.

## Builder options

| Method | Default | Purpose |
| --- | --- | --- |
| `.base_path("/admin")` | `""` (root) | Mount prefix, normalized and rendered into every link. |
| `.allowed_schemas([...])` | `["public"]` | PostgreSQL schemas introspection reads. |
| `.search_columns([...])` | empty = every string column | Columns the `?q=` search scans. |
| `.csrf_secret(bytes)` | random per process | CSRF signing secret; a stable value keeps tokens valid across restarts. |
| `.read_only(true)` | `false` | Reject every mutation with `403 Forbidden` and hide create/edit/delete controls. |
| `.mask_columns([(table, column)])` | none | Reject writes to the listed columns with `403 Forbidden`. |

Allowed schemas default to `["public"]`. Internal tables (`_sqlx_migrations`,
`_admin_audit_logs`) are always hidden. Further options (table allow/deny
lists, titles, per-table configuration) arrive with later phases.

```rust
use sqlx_admin_core::{AdminConfig, AdminPanel};

let panel = AdminPanel::connect(
    AdminConfig::new()
        .base_path("/admin")
        .allowed_schemas(vec!["public".to_owned()])
        .search_columns(vec!["email".to_owned(), "name".to_owned()])
        .read_only(false),
    pool,
)
.await?;
```

## URL conventions

The panel listens under its mount prefix and uses these paths:

| Path | Purpose |
| --- | --- |
| `/` | Dashboard with schema navigation. |
| `/{table}` | List view with search, filters, sorting and pagination. |
| `/{table}/new` | Create form (`GET`) and create action (`POST`). |
| `/{table}/{pk}` | Detail view (`GET`) and update action (`POST`). Composite keys are `~`-joined with in-band escaping. |
| `/{table}/{pk}/edit` | Edit form. |
| `/{table}/{pk}/delete` | Delete action (`POST` only). |
| `/api/fk-lookup/{table}` | JSON endpoint for foreign-key comboboxes. |
| `/audit-logs` | Audit trail viewer (Phase 5). |
| `/schema/refresh` | Re-introspects the database and rebuilds the schema graph (`GET` and `POST`). |
| `/assets/{file}` | Embedded CSS, fonts, icons and Alpine.js. |

## Query parameters

List views accept:

```text
?page=1&per_page=25&sort=created_at&dir=desc&q=search_term&filter[status]=active
```

| Parameter | Meaning |
| --- | --- |
| `page` | 1-based page number. |
| `per_page` | Rows per page (bounded server-side). |
| `sort` | Column to sort by; must exist in the schema graph. |
| `dir` | `asc` or `desc`. |
| `q` | Free-text search across the configured search columns. |
| `filter[column]` | Equality filter on an allowlisted column; `filter[column][op]` with op one of `contains`, `gt`, `lt`, `isnull` selects another operator. |
| `after` | Opaque keyset cursor placed by the deep-page navigation links. |

Every value is parsed and validated: unknown tables, columns, operators or
directions are rejected rather than passed to the database. `per_page` is
capped at 100, and pages deeper than 10 000 rows switch to keyset navigation.

## Mounting

The mount prefix is chosen by the embedding application (`/admin`,
`/internal/db`, ...). The panel renders a `<meta name="admin-base-path">` tag so
its Alpine.js helpers (foreign-key lookup, JSON validation, toasts) call the
right URLs.

## Demos

The two demo applications (`examples/axum-saas-demo`,
`examples/actix-saas-demo`) belong to the release phase and are not in the
workspace yet.
