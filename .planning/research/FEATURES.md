# Feature Research

**Domain:** Drop-in admin UI / database admin panel for Rust web applications (SQLx + PostgreSQL, Axum & Actix-web adapters)
**Researched:** 2026-12-20
**Confidence:** HIGH for the established product references (Django Admin, ActiveAdmin, Directus, Adminer, pgAdmin, Forest Admin); MEDIUM for Rust-specific competitors, which were assessed from crates.io metadata and `adminx`'s rustdoc rather than full product docs; Hasura console details are from general knowledge because the console docs URL was unavailable.

## Feature Landscape

The category splits into two families that must not be confused:

1. **Application admin panels** (Django Admin, ActiveAdmin, Forest Admin, Directus Studio, Hasura Console, `adminx`): operate on an app's data model, are mounted into an app, and assume the app has business meaning. They focus on CRUD, relations, permissions, and workflow.
2. **Database consoles** (Adminer, pgAdmin, phpMyAdmin): operate on the raw database. They focus on DDL, arbitrary SQL, indexes, roles, backup/restore, and server operations.

`sqlx-admin` is family 1 with family-2-grade schema awareness. That distinction drives the anti-features list: everything that turns the panel into a database console is deliberately out of scope.

### Table Stakes (Users Expect These)

Features users assume exist. Missing these = product feels incomplete.

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| Schema discovery + table browser | The "zero-config" promise: mount it and every table appears without model/resource declarations. Also the source of all allowlists. | HIGH | `pg_catalog` / `information_schema` queries for tables, views, columns, nullability, defaults, PKs, FKs, enums. Cache as `Arc<RwLock<SchemaGraph>>`. Views without a PK must be browse-only. |
| Record list view | The default screen of every admin product; users triage data here. | MEDIUM | Askama table, column headers from the schema, row links to detail, truncation of long text/JSON. |
| Server-side pagination | Any real table has more rows than fit on one page. | MEDIUM | `LIMIT`/`OFFSET` first; hard cap on `per_page`; total count; page controls. Must never fetch unbounded. |
| Sortable columns | Basic triage: newest orders, biggest amount, alphabetical users. | LOW | Sort field allowlisted against `SchemaGraph`, identifier quoted, direction restricted to `ASC`/`DESC`. |
| Search across string columns | Users rarely know a primary key; they know a name or email. | LOW–MEDIUM | `ILIKE` with bound parameters over string-ish columns (or per-table configured columns); debounced input. |
| Column filters | Daily admin work is "show me pending orders", not "show me all orders". | MEDIUM | `filter[column]=value`; v0.1 operators: `eq`, `contains`, `gt`/`lt` for numbers and dates, `is null`; every column and operator allowlisted. |
| Record detail page | Read one row fully without entering an edit form. | LOW | All columns rendered, FK values linked to the parent record, masked columns still masked. |
| Create / edit / delete forms | The core job of an admin panel; browsing alone is a demo. | HIGH | One dynamic form renderer driven by column metadata; null handling (empty ≠ empty string); defaults and identity/serial columns read-only; generated columns never editable; delete confirmation modal. |
| Type-aware form widgets | A wrong widget makes a table unusable (e.g. timestamps as text, enums as free text). | HIGH | v0.1: `uuid`, `int2/int4/int8`, `float4/float8/numeric`, `bool`, `text/varchar/citext`, `date/timestamp/timestamptz`, `json/jsonb`, Postgres enums (`$1::"enum_type"` cast), nullable variants. |
| Foreign-key picker | FK ids are meaningless; users must pick by a human label. | MEDIUM | `GET /api/fk-lookup/{table}?q=` returning id + label; Alpine combobox with keyboard nav; parent display column chosen heuristically (`name`, `title`, `email`, `slug`, else PK). |
| Composite primary keys | Common in join tables and multi-tenant schemas; a tool that breaks on them feels fake. | MEDIUM | URL-safe tuple encoding, deterministic PK column ordering, all PK parts in `WHERE`, used by detail/edit/delete/FK lookup. |
| Friendly constraint errors | Raw SQLSTATE output in a form loses the user's input and trust. | MEDIUM | Map `23505` unique, `23503` FK, `23502` not-null, `23514` check to field-level messages; re-render the form with submitted values. |
| CSRF protection on every mutation | Browsers auto-send cookies; an admin panel is a high-value target. | MEDIUM | HMAC-signed token in `<meta>` + `HttpOnly; SameSite=Strict` cookie, `X-CSRF-Token` header from the Alpine fetch helper, verified in core before dispatch. |
| Read-only mode | Needed for production first-contact, demos, and least-privilege deployments. | LOW | `read_only(true)` rejects mutations with `403`, hides create/edit/delete controls. Should be the documented production default. |
| Table allow/deny lists | Not every table belongs in the panel (`_sqlx_migrations`, auth secrets, audit table). | LOW | Builder config (`include_tables`, `exclude_tables`); deny wins over allow; applied at introspection time, not just in the UI. |
| Column masking | `password_hash`, `ssn`, tokens must never render or be editable. | MEDIUM | Masked values replaced before template context (never merely hidden in HTML), writes to masked columns rejected. |
| Actor injection (`AdminActor`) | Admin actions need attribution while the embedding app owns authentication. | LOW | `Option<AdminActor>` carried on `AdminRequest`; Axum/Actix extensions in adapters; displayed in the audit log. |
| Audit trail + viewer | "Who changed this row?" is a basic expectation (Django has `LogEntry`), and compliance teams ask on day one. | MEDIUM–HIGH | `_admin_audit_logs` written inside the mutation transaction (`actor_id`, `table_name`, `record_pk`, `action`, `before_json`, `after_json`, `created_at`); list/filter view plus Alpine diff drawer. |
| Safe dynamic SQL by construction | Invisible when done right, catastrophic when wrong; admins have maximal data access. | HIGH | Every identifier from HTTP validated against `SchemaGraph`, quoted with `"`, every value via `QueryBuilder::push_bind`. No string interpolation anywhere. |
| Usable UI: dark mode, responsive layout, accessible basics | Daily-use internal tools are judged on this within a minute. | LOW–MEDIUM | CSS variables + `prefers-color-scheme` with a toggle; 375/768/1024/1440 layouts; visible focus, 4.5:1 contrast, keyboard-operable combobox and modals. |
| Arbitrary mount base path | Apps mount at `/admin`, `/internal/db`, `/backoffice`; the panel must not assume root. | LOW–MEDIUM | Base-path stripping in both adapters; `<meta name="admin-base-path">`; every link/fetch built from it. |
| Embedded static assets | The product promise is one binary and no Node/CDN dependency. | LOW | `rust-embed` for CSS, vendored `alpine.min.js`, icons; `mime_guess` + cache headers. |
| Dual-framework parity (Axum 0.8 / Actix-web 4) | The core promise: identical behavior whichever framework the app uses. | HIGH | One core dispatcher, two <500 LOC adapters, one shared HTTP E2E suite run against both test servers. |
| Delete confirmation | Destructive action needs a speed bump. | LOW | Alpine modal, CSRF-protected request, FK-violation error surfaced after attempts. |
| Pagination performance on large tables | An admin panel pointed at a production DB must not time out. | MEDIUM | Use `pg_class.reltuples` approximate counts above a threshold; keyset pagination fallback for deep pages; always cap page size. |

### Differentiators (Competitive Advantage)

Features that set the product apart. Not required, but valuable.

| Feature | Value Proposition | Complexity | Notes |
|---------|-------------------|------------|-------|
| Zero-config via live catalog introspection | No model or resource declarations: mount and browse. `adminx` (the closest Rust peer) requires a `Resource` definition per table; Django requires model registration; Directus wants collections configured. | HIGH | `SchemaGraph` is the single source of truth for UI, forms, and allowlists. Builder config is only for overrides. |
| Raw SQLx, no ORM lock-in | Works in the app the user already has. Rust admin peers are mostly ORM- or framework-coupled (`adminx` → SeaORM/Mongo, `reinhardt-admin` → Reinhardt, `rango-admin` → Rango). | HIGH | `PgPool` + `QueryBuilder` + `PgRow`; no entity types required. |
| Framework-neutral core with dual adapters | Most Rust admin crates target one framework (`actix-crud-admin`, `actix-web-admin`) or one ORM. | HIGH | `AdminRequest`/`AdminResponse` seam; adapters translate only. |
| Single binary, zero Node.js build | Directus/Hasura/Forest Admin ship SPAs and Node services; `adminx` defaults its UI to a Tailwind CDN. Askama + vendored Alpine + `rust-embed` keeps deployment to one artifact. | MEDIUM | Compile-time templates; no npm, no CDN at runtime. |
| Transactional audit with before/after diff | Django's `LogEntry` is written outside the model save; many tools log after the fact. Same-transaction audit cannot drift from the data. | MEDIUM | Rollback discards both the mutation and the audit row. JSON diff drawer makes it readable. |
| Masking enforced at render and write layers | Most tools only hide fields in the UI; a crafted request still leaks or overwrites. | MEDIUM | Masked value never enters the template context; update rejects masked columns. |
| FK display-column auto-detection | Picking a UUID from a list is painful; a good label heuristic removes per-table configuration. | LOW–MEDIUM | Prefer `name`, `title`, `email`, `slug`, then PK. Overridable per table. |
| Postgres enum introspection → native selects | Prevents free-text enum errors and invalid casts. | LOW–MEDIUM | `pg_enum` variants; bind with explicit cast. |
| Composite PK support | Rare among lightweight Rust admin tools but common in real schemas. | MEDIUM | Tuple encoding shared by routes and query builder. |
| Framework-native actor injection | Slots into existing auth middleware (`axum-login`, `tower-sessions`, `actix-identity`) instead of competing with it. | LOW | Extensions-based, optional, zero auth code in the panel. |
| Secure-by-default guardrail bundle | Read-only switch, allowlists, masking, CSRF, audit in one builder. Trust is the adoption blocker for pointing a tool at production. | MEDIUM | `AdminConfig` defaults plus docs; security tests assert masked values never appear in HTML. |
| Alpine-powered reactive UI with URL state | Fast filtering/sorting/FK search without a JS framework or build step. | MEDIUM | `history.replaceState` keeps views shareable; progressive enhancement where possible. |
| Schema refresh | Long-running apps run migrations; the panel should see new tables without a restart. | LOW–MEDIUM | `RwLock<SchemaGraph>` + refresh button/endpoint; must invalidate cached table config safely. |
| Optional `#[derive(AdminResource)]` | Compile-time customization for teams that want typed overrides without giving up discovery. | MEDIUM | Proc macro crate, feature-gated; never required for basic use. |
| Dual-framework E2E suite + runnable doctests | Credibility: "works on both" is demonstrated, not claimed. | MEDIUM | Shared HTTP suite against Axum and Actix test servers on ephemeral Postgres. |

### Anti-Features (Commonly Requested, Often Problematic)

Features that seem good but create problems.

| Feature | Why Requested | Why Problematic | Alternative |
|---------|---------------|-----------------|-------------|
| Built-in login / user management / password reset | "A complete admin needs a login screen." | Duplicates the embedding app's auth, conflicts with its sessions, adds a security liability the panel can't own well. | `AdminActor` injection + integration guides for `axum-login`/`tower-sessions` and `actix-identity`/`actix-session`; the app's middleware guards the mount. |
| Arbitrary SQL console | Power users want a query box. | Bypasses allowlists, masking, pagination and audit; turns every admin into a superuser; output rendering is an XSS/exfiltration surface. | Keep the panel schema-driven; point users to pgAdmin/psql for ad-hoc SQL. |
| DDL / schema editor (create/alter/drop tables, indexes) | Database-console parity (Adminer, pgAdmin, Directus schema editor). | Schema belongs to migrations; a UI that mutates it can silently break the app; enormous scope (dialogs for every object type). | `sqlx` migrations own the schema; pgAdmin for exploration. |
| Backup / restore / server / role management | pgAdmin does it. | Different product category, heavy and dangerous; credentials and processes are outside the app's admin domain. | Use pgAdmin or managed-database tooling. |
| GraphQL/REST API generation | Hasura and Directus do it. | A completely different product; the embedding app already has an API. | UI-only admin over the existing `PgPool`. |
| Real-time / websocket live updates | Feels modern. | High complexity for little admin value; multi-user conflict handling is a hard problem. | Explicit refresh, debounced search, optimistic list updates. |
| Dashboards, charts, analytics | Forest Admin and Directus have widgets. | Scope creep before product-market fit; needs aggregation semantics and a chart library. | Simple row counts in the sidebar; defer analytics. |
| Workflow / approval engine | Forest Admin's regulated-operations features. | Requires RBAC, state machines, notifications, and a policy model the panel doesn't own. | App-specific custom actions (v0.2) or the app's own workflow outside the panel. |
| File uploads / media library in v0.1 | Directus has assets; `adminx` has attachments. | Needs storage backends, size limits, content-type validation, malware scanning, serving routes. | Text/JSON fields in v0.1; a pluggable storage trait in v0.2. |
| Full RBAC / permissions matrix in v0.1 | Enterprise teams ask for per-role per-table access. | The app owns identity and authorization; a parallel permission model would drift and create a false sense of safety. | Coarse allowlists/masking now; the app's middleware + `AdminActor` for policy; revisit a read-only `Authorizer` hook later. |
| Inline related-record editing (Django inlines) | Convenient nested forms. | Nested transactions, formsets and validation explode the form engine; easy to corrupt related data. | FK links and the parent's own CRUD pages first; revisit after v0.1. |
| Bulk actions / CSV/JSON export in v0.1 | Everyone asks right after CRUD works. | Extra query surface and streaming/encoding work; SPEC already defers them. | v0.2 as planned (export first, then custom row actions). |
| Saved views / bookmarks / presets | Power users want reusable filters. | Needs a persistence decision (DB table? cookie? user model) that conflicts with "no auth model". | Shareable URL query strings already cover most of it. |
| i18n / multi-language UI | Global audience. | Template churn and translation maintenance before the English product is validated. | English-only v0.1; Askama templates keep strings centralized for later extraction. |
| Full theming system / plugin API | Extensibility ask. | Premature public API surface; every hook becomes a compatibility burden. | Dark mode + builder config; design extension points after real user requests. |
| MySQL/SQLite support in v0.1 | Broader audience. | Catalog queries and type mapping are database-specific; supporting all three from day one triples the test matrix. | PostgreSQL v0.1, feature-flagged databases in v0.2 (already in SPEC). |
| A React/Vue SPA frontend | Richer interactive UX. | Violates the zero-build value proposition and doubles the asset pipeline. | Askama + Alpine.js with targeted interactivity. |

## Feature Dependencies

```
[SchemaGraph introspection]
    ├──requires──> [PostgreSQL catalog access]
    ├──enables──> [Table browser]
    ├──enables──> [Identifier allowlisting]
    ├──enables──> [Type-aware forms]
    ├──enables──> [FK picker metadata]
    └──enables──> [Composite PK routing]

[Identifier allowlisting + push_bind]
    ├──requires──> [SchemaGraph introspection]
    ├──enables──> [List / search / sort / filter]
    └──enables──> [CRUD queries]

[Type-aware forms]
    ├──requires──> [SchemaGraph column metadata]
    └──enables──> [CRUD create/edit]

[CRUD mutations]
    ├──requires──> [Type-aware forms]
    ├──requires──> [CSRF protection]
    ├──requires──> [Constraint error mapping]
    ├──enables──> [Audit log]
    ├──enables──> [Read-only mode]        (read-only disables these routes)
    └──enables──> [Masking write-block]

[FK picker]
    ├──requires──> [FK metadata]
    ├──requires──> [FK lookup endpoint]
    └──requires──> [Alpine combobox]

[Audit viewer]
    ├──requires──> [Audit log]
    └──enhances──> [Audit log]             (diff drawer makes entries usable)

[Column masking]
    ├──requires──> [Column metadata]
    ├──requires──> [Template-context discipline]
    └──conflicts──> [Editing masked columns]  (resolved by rejecting writes)

[CSRF protection]
    ├──requires──> [Form rendering]
    └──requires──> [Alpine fetch helper]

[Composite PK support]
    ├──requires──> [SchemaGraph primary-key metadata]
    ├──requires──> [URL tuple encoding]
    └──requires──> [Query builder WHERE on all PK parts]

[Large-table pagination]
    ├──requires──> [Query builder]
    └──enhances──> [Record list view]

[Dual-framework parity]
    ├──requires──> [Core dispatcher]
    └──requires──> [Shared E2E suite]

[Schema refresh]
    ├──requires──> [SchemaGraph in Arc<RwLock>]
    └──enhances──> [All schema-driven features]
```

### Dependency Notes

- **Every schema-driven feature requires introspection:** list columns, forms, FK pickers and allowlists all read the same `SchemaGraph`. Introspection is therefore the first buildable slice; a bug there poisons everything downstream.
- **Identifier allowlisting requires introspection:** security is not a separate layer bolted on later; it is the same lookup that drives the UI. This makes "introspection first" also "security first".
- **CRUD requires forms, CSRF and error mapping together:** shipping mutations without any one of them creates either a security hole or an unusable form. They belong in one phase.
- **Audit log requires CRUD, and the audit viewer requires the log:** the viewer is cheap once entries exist, but the diff drawer needs stable `before_json`/`after_json` shapes.
- **Read-only mode and CRUD share routes:** read-only is a policy gate in front of the same handlers, not a separate router. It must be tested as a rejection (`403`), not just hidden buttons.
- **Masking conflicts with editing masked columns:** the resolution is to render the mask and reject writes to those columns; do not try to build a "write-only" field in v0.1.
- **FK picker requires both metadata and a lookup endpoint:** the combobox is useless without a label heuristic, and the heuristic needs the parent table's columns.
- **Composite PK support must land with routing, not after:** adding it later changes URL shapes, query builders, edit/delete and FK lookup. It is cheaper in Phase 2 than in a patch release.
- **Dual-framework parity requires the core dispatcher first:** adapters cannot be written against routes that don't exist; the E2E suite is the definition of done for each phase.

## MVP Definition

### Launch With (v1)

Minimum viable product — what's needed to validate the concept (v0.1.0, per `SPEC.md`).

- [ ] **Schema introspection + table sidebar** — without it there is no zero-config product.
- [ ] **Record list: pagination, sort, search, basic filters** — the first screen must be useful on real data.
- [ ] **Record detail view** — read-only inspection is half of admin work.
- [ ] **CRUD forms with full v0.1 type coverage** — create/edit/delete is what separates an admin from a viewer.
- [ ] **FK combobox** — relational schemas are the norm; raw FK ids make the tool look broken.
- [ ] **Composite PK support** — real PostgreSQL schemas use them; retrofitting is expensive.
- [ ] **Friendly constraint errors** — the difference between "admin panel" and "database error screen".
- [ ] **CSRF, read-only mode, allow/deny lists, masking, `AdminActor`** — the security floor for pointing this at a production database.
- [ ] **Transactional audit log + audit viewer with diff drawer** — the compliance/trust feature and a visible differentiator.
- [ ] **Dark mode, responsive layout, accessible basics** — the UI is the product.
- [ ] **Arbitrary base path + embedded assets** — required for real mounting and single-binary deployment.
- [ ] **Both Axum and Actix adapters with one shared E2E suite** — the core promise; one framework alone invalidates the positioning.

### Add After Validation (v1.x)

Features to add once core is working.

- [ ] **Schema refresh endpoint/button** — trigger: apps running migrations while the admin stays up.
- [ ] **Richer filter operators and per-table search configuration** — trigger: users hit `ILIKE`-only limits.
- [ ] **CSV/JSON export** — trigger: first operators asking to move data out (already planned for v0.2).
- [ ] **Bulk actions / custom row actions** — trigger: repetitive per-row operations in design-partner feedback.
- [ ] **File upload fields via a pluggable storage trait** — trigger: SaaS demos need avatars/logos.
- [ ] **Inline related-record lists on the detail page** (read-only first) — trigger: FK navigation isn't enough.
- [ ] **Saved views via URL presets** — trigger: repeated filter combinations.
- [ ] **MySQL/SQLite feature flags** — trigger: post-0.1 demand (SPEC v0.2).

### Future Consideration (v2+)

Features to defer until product-market fit is established.

- [ ] **Authorizer/RBAC hook** — why defer: the app owns authz; only add when integrators ask for a read-only policy seam.
- [ ] **Workflow/approval engine** — why defer: a separate product surface requiring identity, notifications and state machines.
- [ ] **Dashboard widgets and charts** — why defer: not core to CRUD and expensive to do well.
- [ ] **Plugin system / custom field renderers** — why defer: premature API surface before real extension requests.
- [ ] **i18n** — why defer: translation maintenance before the English product is validated.
- [ ] **Data import** — why defer: validation/transaction complexity; export comes first.

## Feature Prioritization Matrix

| Feature | User Value | Implementation Cost | Priority |
|---------|------------|---------------------|----------|
| Schema introspection + table browser | HIGH | HIGH | P1 |
| List view: pagination / sort / search / filters | HIGH | MEDIUM | P1 |
| Detail view | HIGH | LOW | P1 |
| CRUD forms + type-aware widgets | HIGH | HIGH | P1 |
| FK picker / lookup endpoint | HIGH | MEDIUM | P1 |
| Composite PK support | HIGH | MEDIUM | P1 |
| Constraint error surfacing | HIGH | MEDIUM | P1 |
| CSRF protection | HIGH | MEDIUM | P1 |
| Read-only mode | HIGH | LOW | P1 |
| Table allow/deny lists | HIGH | LOW | P1 |
| Column masking | HIGH | MEDIUM | P1 |
| `AdminActor` injection | MEDIUM | LOW | P1 |
| Transactional audit log + viewer | HIGH | MEDIUM–HIGH | P1 |
| Safe dynamic SQL (allowlist + bind) | HIGH | HIGH | P1 |
| Dark mode / responsive / accessible UI | MEDIUM | LOW–MEDIUM | P1 |
| Base-path mounting + embedded assets | HIGH | LOW–MEDIUM | P1 |
| Dual-framework adapters + shared E2E | HIGH | HIGH | P1 |
| Large-table pagination (approx counts, keyset) | MEDIUM | MEDIUM | P2 |
| Delete confirmation | MEDIUM | LOW | P2 |
| Schema refresh | MEDIUM | LOW–MEDIUM | P2 |
| FK display-column override | MEDIUM | LOW | P2 |
| Per-table config (search/display columns) | MEDIUM | LOW | P2 |
| URL state sync for table controls | MEDIUM | LOW | P2 |
| CSV/JSON export | MEDIUM | MEDIUM | P3 (v0.2) |
| Bulk actions / custom row actions | MEDIUM | MEDIUM | P3 (v0.2) |
| File uploads | MEDIUM | HIGH | P3 (v0.2) |
| MySQL/SQLite support | MEDIUM | HIGH | P3 (v0.2) |
| Saved views | LOW–MEDIUM | LOW | P3 |
| RBAC / authorizer hook | MEDIUM | MEDIUM | P3 |
| Dashboard widgets | LOW | MEDIUM | P3 |

**Priority key:**
- P1: Must have for launch
- P2: Should have, add when possible
- P3: Nice to have, future consideration

## Competitor Feature Analysis

| Feature | Django Admin | Directus / Hasura Console | Adminer / pgAdmin | Rust peers (`adminx`, `reinhardt-admin`, `actix-crud-admin`) | Our Approach |
|---------|--------------|---------------------------|-------------------|-------------------------------------------------------------|--------------|
| Schema discovery | Model registration required | DB connected, but collections/metadata configured; Hasura tracks tables in metadata | Full raw catalog browsing | Resource/model definitions required (`adminx` `Resource` trait) | Automatic PostgreSQL catalog introspection, zero declarations |
| CRUD UI | Yes, model forms | Yes, item editor | Yes, raw row editor | Yes, auto CRUD from resources | Yes, schema-driven dynamic forms |
| FK handling | `autocomplete_fields`, `raw_id_fields`, `filter_horizontal` | Relational interfaces / relationship tracking | Select from parent table | Related-field modules | Searchable Alpine combobox + auto display column |
| Filtering / search | `list_filter`, `search_fields`, `date_hierarchy` | Query builder, saved presets | Full SQL-like ordering/search | Filter field definitions | Allowlisted `filter[col]`, search, sort |
| Pagination | Yes (100/page default) | Yes | Yes | Yes | Yes, with large-table approximate counts |
| Authentication | Built-in (staff user) | Built-in roles/permissions | DB credentials | `adminx`: JWT auth, RBAC, MFA | Delegated to the embedding app via `AdminActor` |
| Audit / history | `LogEntry` (separate from the save) | Activity log, revisions | None | `adminx`: audit sink | Transactional `_admin_audit_logs` with before/after JSON |
| Masking / field permissions | Exclude fields, custom forms | Field-level permissions by role | None | Via authorizer | Built-in mask list enforced at render and write |
| Read-only / permissions | View permission per model | Role-based | None | RBAC | Config-level read-only + allowlists; app middleware for policy |
| DDL / SQL console | No | Directus schema editor; Hasura SQL tab | Yes, full SQL + DDL | Mostly no (migrations) | Deliberately not built | 
| File uploads | Yes | Yes (assets) | Blobs only | `adminx` attachments | Deferred to v0.2 |
| Zero-build UI | Yes (server templates) | No (SPA) | Yes (PHP) | `adminx`: Tailwind CDN by default; `reinhardt-admin`/`actix-crud-admin`: own UI | Askama + vendored Alpine, fully embedded |
| ORM requirement | Django ORM | None (DB-first) | N/A | `adminx`: SeaORM/Mongo; framework-specific peers | None: raw SQLx |
| Framework | Django itself | Standalone Node service | Standalone PHP / desktop | Axum+Actix (`adminx`), Actix, Reinhardt, Rango | Axum 0.8 + Actix-web 4, shared core |

## Sources

- Django admin docs (fetched): <https://docs.djangoproject.com/en/stable/ref/contrib/admin/> — `ModelAdmin` options, actions, inlines, `LogEntry`, autocomplete fields.
- Adminer homepage (fetched): <https://www.adminer.org/> — feature list for DB-level tooling (DDL, SQL, export, processes, users).
- pgAdmin 4 docs (fetched): <https://www.pgadmin.org/docs/pgadmin4/latest/index.html> — object explorer, query tool, ERD, backup/restore, RLS policies.
- ActiveAdmin v3 docs (fetched): <https://activeadmin.info/docs/v3/> — filters, scopes, downloads, sidebars, action items.
- Directus docs (fetched): <https://docs.directus.io/getting-started/introduction.html> — Data Studio, APIs, roles, flows.
- Forest Admin docs (fetched): <https://docs.forestadmin.com/> (redirects to <https://docs.forest.app/>) — collections, actions, workflows, approvals, audit/decision traces, MCP.
- `adminx` rustdoc (fetched): <https://docs.rs/adminx/latest/adminx/> — closest Rust competitor: framework-neutral, SeaORM/Mongo, Resource trait, audit/RBAC/attachments/search modules.
- crates.io API (fetched): <https://crates.io/api/v1/crates?q=admin> , `q=admin panel`, `q=crud admin` — confirms a crowded field of framework/ORM-coupled admin crates (`reinhardt-admin`, `actix-crud-admin`, `actix-web-admin`, `armature-admin`, `relativelylight`, `rango-admin`, `navree-helm`, etc.) and no dominant standalone product.
- Hasura: general product knowledge; console docs could not be fetched in this runtime (confidence MEDIUM).
- SPEC.md and PROJECT.md in this repository: scope, guardrails, out-of-scope list, v0.1 requirement set.

---

*Feature research for: sqlx-admin — drop-in admin UI for SQLx + PostgreSQL on Axum and Actix-web*
*Researched: 2026-12-20*
