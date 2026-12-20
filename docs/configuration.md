---
title: Configuration
description: Builder options, table configuration and query parameters for sqlx-admin.
nav: configuration
---

# Configuration

Everything is configured on the `AdminPanel` builder at startup. The list below
is the v0.1 design from `SPEC.md`; the full builder surface is finalized with
the implementation.

## Builder options

| Method | Default | Purpose |
| --- | --- | --- |
| `.title(...)` | `sqlx-admin` | Product name shown in the sidebar and page titles. |
| `.include_tables([...])` | all tables in allowed schemas | Allow-list. When set, only these tables are exposed. |
| `.exclude_tables([...])` | `_sqlx_migrations`, internal audit tables | Deny-list, applied after the allow-list. |
| `.mask_columns([(table, column)])` | none | Render `********` and block edits for the listed columns. |
| `.read_only(true)` | `false` | Reject every mutation (`POST`, `PUT`, `PATCH`, `DELETE`) with `403 Forbidden` and hide create/edit/delete controls. |
| `.enable_audit_log(true)` | `true` with the `audit-log` feature | Record every mutation in `_admin_audit_logs` inside the same transaction. |
| `.table("name", TableConfig)` | per-table defaults | Per-table overrides such as searchable columns. |

Allowed schemas default to `["public"]`. Internal tables (`_sqlx_migrations`,
`_admin_audit_logs`) are hidden unless you explicitly include them.

## Table configuration

```rust
AdminPanel::builder(pool)
    .table("orders", TableConfig::new()
        .search_columns(["order_number", "customer_email"]))
    .build()
    .await?;
```

`search_columns` controls which text columns the search box (`?q=`) scans. When
unset, search covers the table's string columns.

## URL conventions

The panel listens under its mount prefix and uses these paths:

| Path | Purpose |
| --- | --- |
| `/` | Dashboard with schema navigation. |
| `/{table}` | List view with search, filters, sorting and pagination. |
| `/{table}/new` | Create form. |
| `/{table}/{pk}` | Detail/edit view. Composite keys are URL-encoded tuples. |
| `/api/fk-lookup/{table}` | JSON endpoint for foreign-key comboboxes. |
| `/audit-logs` | Audit trail viewer (when the feature is enabled). |
| `/schema/refresh` | Re-introspects the database and rebuilds the schema graph. |
| `/assets/{file}` | Embedded CSS, Alpine.js and icons. |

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
| `filter[column]` | Equality filter on an allowlisted column. |

Every value is parsed and validated: unknown tables, columns, operators or
directions are rejected rather than passed to the database.

## Mounting

The mount prefix is chosen by the embedding application (`/admin`,
`/internal/db`, ...). The panel renders a `<meta name="admin-base-path">` tag so
its Alpine.js helpers (foreign-key lookup, JSON validation, toasts) call the
right URLs.

## Demos

The workspace ships two examples with identical seeded SaaS tables
(`organizations`, `users`, `orders`):

```shell
docker compose up -d
cargo run --example axum-saas-demo
cargo run --example actix-saas-demo
```

Both serve the panel at <http://localhost:3000/admin>.
