---
title: Architecture
description: Crate boundaries, request flow, schema introspection and dynamic query building.
nav: architecture
---

# Architecture

`sqlx-admin` is a Cargo workspace with one framework-agnostic engine and two
thin HTTP adapters. The same `AdminPanel` powers both frameworks; no template,
SQL builder or asset is duplicated.

## Crates

| Crate | Depends on | Responsibility |
| --- | --- | --- |
| `sqlx-admin-core` | SQLx, Askama, rust-embed, serde, ... (never Axum or Actix-web) | `AdminPanel`, `SchemaGraph`, query builders, HTML rendering, assets, CSRF, audit logging, `AdminError`. |
| `sqlx-admin-axum` | `axum` 0.8, `tower` 0.5 (tests), core | Translate `axum::extract::Request` to `AdminRequest`, `AdminResponse` back to `axum::response::Response`; mount through `AdminPanelAxumExt::into_axum_router(base_path)`. |
| `sqlx-admin-actix` | `actix-web` 4, `http` 1.x, core | Translate `HttpRequest` + `web::Bytes` to `AdminRequest`, `AdminResponse` to `HttpResponse`; mount through `AdminPanelActixExt::into_actix_scope(base_path)`. |
| `sqlx-admin-e2e` | both adapters + core (dev-dependencies) | Unpublished shared parity suite: one request table runs unchanged against both adapters and must equal `AdminPanel::handle`. |
| `sqlx-admin-macros` | proc-macro only | Optional `#[derive(AdminResource)]` ergonomics. |
| `sqlx-admin` | core + feature-gated adapters | The umbrella facade users depend on. |

Adapters target fewer than 500 lines each. If logic is needed in both, it
belongs in core.

The adapter boundary is one extension trait per framework:
`AdminPanelAxumExt::into_axum_router(base_path)` and
`AdminPanelActixExt::into_actix_scope(base_path)` consume the panel, normalize
the base path through `AdminConfig` and return the framework object already
mounted at that prefix. `AdminConfig::strip_mount` is the single source of
truth for the mount prefix: both adapters strip it from the full request path
before dispatch, so the path reaching `AdminPanel::handle` is always relative
to the mount. The Axum adapter mounts with `Router::nest_service` and reads
`OriginalUri` - a documented deviation from the literal `nest` wording,
because `nest` does not match the trailing-slash URL `/admin/` while Actix's
`web::scope` does.

## Request flow

```text
Axum request ──> sqlx-admin-axum ──┐
                                   ├──> AdminRequest ──> AdminPanel::handle()
Actix request ─> sqlx-admin-actix ──┘                          |
                                                              v
                              +------------------------------------------------+
                              | route: /, /{table}, /{table}/new, /{table}/{pk}, |
                              | /api/fk-lookup/{table}, /audit-logs, ...          |
                              | CSRF check -> schema allowlist -> query builder  |
                              | -> Askama HTML or JSON                           |
                              +------------------------+-----------------------+
                                                       |
                                                       v
                                          AdminResponse { status, headers,
                                                          cookies, body }
```

`AdminRequest` carries the method, path, query string, headers, cookies, body
bytes and an optional `AdminActor`. `AdminResponse` is the framework-neutral
reply that each adapter converts into its native type.

The dispatcher is async: `AdminPanel::handle` awaits database I/O, and every
adapter awaits it.

## Core module map (Phase 3)

| Module | Role |
| --- | --- |
| `introspect/` | `SchemaGraph` + `quote_ident` (`schema_graph.rs`), the `pg_catalog` queries (`catalog.rs`), atomic refresh (`refresh.rs`). |
| `query/` | Bounded list parameters (`params.rs`), the `SelectQuery` SQL builder (`builder.rs`), typed binds (`bind.rs`), row decoding (`decode.rs`), list/detail orchestration (`list.rs`, `detail.rs`), keyset pagination (`keyset.rs`), the primary-key URL codec (`primary_key.rs`). |
| `ui/` | Askama view models (`templates.rs`) and the embedded asset map (`assets.rs`). |

The read path is `request -> SchemaGraph -> QueryBuilder -> PgRow -> Askama -> AdminResponse`:
no stage re-parses a request string as SQL or HTML.

Write paths follow the same gate: a form post is parsed against graph-owned
fields, checked for read-only mode and CSRF, then executed as one transaction
(`INSERT`/`UPDATE`/`DELETE ... RETURNING`) and answered with a `303` redirect.
Constraint failures come back as the same form with field-level messages.

## Schema introspection

At startup (and on `/schema/refresh`) the engine queries `pg_catalog` only -
the information schema cannot see enum variants or partition flags - and
stores an immutable `SchemaGraph` behind `Arc<RwLock<SchemaGraph>>`:

- base tables and views in allowed schemas (`public` by default),
- columns with type, nullability, default, primary-key flag and max length,
- foreign keys from `pg_constraint` (`contype = 'f'`), including a
  human-readable display column on the parent table (`name`, `title`, `email`,
  `slug`, falling back to the primary key),
- PostgreSQL enums from `pg_type` + `pg_enum`.

The graph is the allowlist for every identifier that arrives over HTTP.

## Dynamic query engine

Queries use `sqlx::QueryBuilder<'_, Postgres>` and manual `PgRow` extraction,
because table shapes are only known at runtime:

- **List:** validated sort, text search and filters + `LIMIT`/`OFFSET`
  pagination. Large tables use `pg_class.reltuples` for an approximate count;
  pages deeper than 10 000 rows switch to keyset navigation with a NULL-safe
  predicate (`sort ASC NULLS LAST, pk ASC`) and skip the exact `COUNT(*)`.
- **Read:** one row by primary key (composite keys supported).
- **Create / update / delete:** validated column set, bound values, a
  transaction, constraint-error mapping (unique, foreign-key, not-null) into
  user-friendly form errors, and an audit entry in the same transaction.

## Error model

`sqlx-admin-core` exposes one `AdminError` enum (`thiserror`) that owns the HTTP
mapping: `status_code()` and `into_response()` render the status, headers and
body in core, so both frameworks receive an identical `AdminResponse`. Adapters
only convert that `AdminResponse` into their native type. Library code never
panics on request data.

## Assets and templates

Askama templates and `rust-embed` assets live in core. The adapters serve the
same `/assets/{file}` route, so the panel looks identical in both frameworks.

## Non-goals

- Building a full-stack web framework.
- Requiring an ORM (SeaORM, Diesel) or a JavaScript toolchain.
- Duplicating business logic across adapters.

See `AGENTS.md` for the workspace layout and the crate boundaries.
