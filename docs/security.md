---
title: Security
description: SQL injection prevention, CSRF, read-only mode, masking and audit logging in sqlx-admin.
nav: security
---

# Security

An admin panel is a high-value target: it can read and write every exposed
table. This page describes the guardrails in the v0.1 design and the limits you
must cover yourself.

## What sqlx-admin protects

### SQL injection

Table and column names cannot be bound as SQL parameters, so they are handled
with a strict allowlist:

1. Every table, column, sort field and filter operator from an HTTP request is
   validated against the in-memory `SchemaGraph` built from the PostgreSQL
   catalog.
2. Only after validation are identifiers quoted as SQL identifiers
   (`"table_name"`, `"column_name"`).
3. All values are bound through `sqlx::QueryBuilder::push_bind()` - never
   interpolated into the SQL string.

Unknown identifiers are rejected with a client error, not passed through.

The read-only browser (Phase 3) applies the same rule end to end:

- **Graph-first resolution.** A table name from HTTP is only ever a key into
  the `SchemaGraph`; a miss is a `404` before any SQL is built. Graph-owned
  names are quoted by `quote_ident`, which wraps the value in double quotes and
  doubles every internal quote - a name such as `a"; DROP TABLE users; --`
  stays one inert identifier.
- **Typed binds.** Every predicate value (search, filters, keyset cursors,
  `LIMIT`/`OFFSET`) goes through `QueryBuilder::push_bind`, typed per
  `udt_name` (integers, floats, `numeric`, `uuid`, dates, JSON, text). No
  submitted value ever appears in the SQL text.
- **LIKE wildcards.** Search and `contains` filters compare through `ILIKE` on
  the `::text` form of the column, escape `%`, `_` and the backslash in the
  bound pattern and add an explicit `ESCAPE '\'` clause, so `?q=100%` matches a
  literal percent instead of every row.
- **Decoding.** Enum, array, range and unknown columns are selected as
  `"col"::text`, so a value never decodes as the wrong Rust type.
- **Assets.** `/assets/{path}` is an exact lookup in the embedded map - the URL
  is never a filesystem path - with a `mime_guess` content type and
  `X-Content-Type-Options: nosniff`.
- **XSS.** Askama auto-escapes every dynamic value; the panel templates never
  apply `|safe` to a database value.
- **Denial of service.** `per_page` is capped at 100, a count above the
  planner-estimate threshold renders as approximate, and deep pages switch to
  keyset navigation, which never runs an exact `COUNT(*)`.

### CSRF

The CSRF guard is implemented in core:

- Every HTML page carries `<meta name="csrf-token">` whose value is an
  HMAC-SHA256 signature of a per-browser value.
- The value lives in an `HttpOnly; SameSite=Strict` cookie (`sqlx_admin_csrf`),
  so a cross-site document can neither read nor send it.
- Mutations verify the token from the `X-CSRF-Token` header (fetch callers) or
  the `_csrf` form field (plain form posts); a missing or mismatched token is
  `403 Forbidden` before any SQL.
- The signing secret comes from `AdminConfig::csrf_secret` (random per process
  by default).

### Read-only mode

`read_only(true)` rejects all mutations with `403 Forbidden` in core and hides
every create/edit/delete control in the UI. Use it for public sandboxes and for
the first deployment of an internal panel.

### Column masking

`mask_columns([("users", "password_hash")])` rejects writes to the listed
columns with `403 Forbidden` in the current workspace; rendering the value
masked is the next security phase.

### Audit logging

With the `audit-log` feature, every mutation writes a row to
`_admin_audit_logs` **inside the same transaction as the change**:

| Column | Contents |
| --- | --- |
| `actor_id` | From the injected `AdminActor`. |
| `table_name` | Affected table. |
| `record_pk` | Primary key of the affected record. |
| `action` | `create`, `update` or `delete`. |
| `before_json` | Row state before the change. |
| `after_json` | Row state after the change. |
| `created_at` | Timestamp. |

A failed mutation rolls back both the data change and its audit entry. The
engine creates `_admin_audit_logs` on connect and keeps it out of the schema
graph; `/audit-logs` lists the newest entries (filterable by table, actor and
action) and opens each entry's before/after JSON in a drawer as inert text.

## What you must provide

- **Authentication.** `sqlx-admin` does not include a login system. Gate the
  admin routes with your own middleware (`axum-login`, `tower-sessions`,
  `actix-identity`, `actix-session`, an SSO proxy, ...).
- **Authorization.** Decide who may reach the panel at all; inject an
  `AdminActor` so actions are attributable.
- **Transport security.** Serve the panel over HTTPS in production.
- **Network placement.** Prefer an internal network or VPN over the public
  internet; `read_only(true)` if it must be public.
- **Database least privilege.** Point the panel at a role that only sees the
  tables and operations it needs.

## Threat model notes

- Table and column names in URLs are hostile input until allowlisted.
- Values rendered into HTML are escaped by Askama's auto-escaping.
- JSON diffs in the audit viewer are data, not code - keep them escaped and
  render them read-only.
- Do not point the panel at a database that contains secrets you are not
  prepared to expose to whoever can reach the panel.

## Reporting a vulnerability

Please do not open a public issue for a security problem. Contact the
maintainer privately - see the repository profile at
<https://github.com/dzmitrys-dev> for the current contact channel - and include
a reproduction, affected version and impact. You will get an acknowledgement
as soon as possible.

## Security-related development rules

Changes touching query building, CSRF, masking or audit logging require extra
care: add regression tests, run both framework adapters, and update this page
in the same pull request.
