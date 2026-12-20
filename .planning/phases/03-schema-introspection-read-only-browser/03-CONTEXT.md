# Phase 3: Schema Introspection & Read-Only Browser - Context

**Gathered:** 2026-12-20
**Status:** Ready for planning

<domain>
## Phase Boundary

Introspect a live PostgreSQL schema into `SchemaGraph` and render secure, schema-aware read-only list and detail views from it. Covers SCHEMA-01..05 (tables/views/columns/PKs/FKs/enums/refresh), QUERY-01..07 (safe dynamic queries, pagination, sort, search, filters, detail by PK, deep-page fallback, allowlisting), and UI-01..05 (Askama views, embedded assets, Alpine data grid, responsive/accessible design through ui-ux-pro-max). No create/edit/delete forms, no CSRF, no audit viewer - those are phases 4-5.

</domain>

<decisions>
## Implementation Decisions

### SchemaGraph & introspection
- **D-01:** `SchemaGraph` is an immutable owned struct: `tables: BTreeMap<TableId, TableInfo>` (columns, primary key, foreign keys), `enums: BTreeMap<String, Vec<String>>`; the panel holds it as `Arc<RwLock<SchemaGraph>>` (the Phase 1 minimal `AdminPanel` grows its pool + graph here).
- **D-02:** Introspection queries `pg_catalog` (pg_class, pg_attribute, pg_constraint, pg_type, pg_enum) through sqlx row structs, one query per concern (tables, columns, FKs, enums), run at startup and on refresh. Allowed schemas default to `["public"]`; `_sqlx_migrations` and `_admin_audit_logs` are always excluded.
- **D-03:** `TableId` is a newtype over (schema, name) with a quoting helper; every identifier crossing into SQL goes through the graph allowlist and is double-quoted (internal quotes doubled). Raw names are never interpolated.
- **D-04:** Foreign-key display column heuristic: prefer `name`, `title`, `email`, `slug`, else the parent primary key. Column metadata carries data_type, udt_name, is_nullable, column_default, is_primary_key, character_maximum_length.
- **D-05:** `/schema/refresh` rebuilds under the write lock and swaps atomically; failures map to `AdminError` and keep the previous graph. Both GET and POST are accepted (Phase 1 dispatcher decision).

### Dynamic query engine
- **D-06:** Pagination: `?page` (1-based, default 1), `?per_page` (default 25, hard server-side cap 100). Row counts are exact via COUNT for small tables and approximated from `pg_class.reltuples` when the estimate exceeds 100 000.
- **D-07:** Sorting: `?sort=<column>&dir=asc|desc`, allowlisted against the graph, direction is an enum, default is primary-key ascending. Invalid column/direction is a typed 400.
- **D-08:** Search: `?q` over configured search columns or all string-typed columns, bound as `ILIKE '%' || $n || '%'` - never concatenated into SQL.
- **D-09:** Filters: `?filter[<column>]=<value>` with the v0.1 operator set (eq default, contains, gt, lt, is null) resolved from an allowlisted column+operator pair; every value goes through `QueryBuilder::push_bind`.
- **D-10:** Detail view reads one record by primary key. Phase 3 introduces a minimal `PrimaryKey` tuple codec over the single decoded path segment (separator-based), which Phase 4 replaces with the property-tested codec; composite keys work in list/detail from day one.
- **D-11:** Deep pages fall back to keyset pagination when `page * per_page` exceeds 10 000, keyed on the active sort column plus the primary key as tiebreaker; the response states which mode was used.
- **D-12:** One query-builder module owns SELECT list, WHERE, ORDER BY and LIMIT/OFFSET; QUERY-07 is proven by hostile-identifier fixtures that never reach SQL and by tests asserting all values are bound.

### UI stack
- **D-13:** Askama templates in core (`layout.html`, `list.html`, `detail.html`) with a sidebar of graph tables, and `rust-embed` assets (vendored `alpine.min.js`, CSS, icons) served from `/assets` with `mime_guess` MIME types.
- **D-14:** Alpine `dataTable()` owns search/filter/sort URL state via `history.replaceState`; dark/light mode follows `localStorage` + `prefers-color-scheme`; FK combobox is deferred to Phase 4.
- **D-15:** Responsive at 375/768/1024/1440 px with visible focus states, 4.5:1 contrast and keyboard operability; design decisions are recorded in `docs/frontend.md`.
- **D-16:** ALL UI/UX work (templates, styling, docs-site visuals, design tokens, a11y review) goes through the `ui-ux-pro-max` skill, per the user's explicit instruction and UI-05. If it is not installed in the environment, install it with `npx -y ui-ux-pro-max-cli init` before starting UI work and record the outcome in `docs/frontend.md`; never hand-roll a new visual language.

### the agent's Discretion
- Exact template file names beyond the three listed, CSS organization, pagination widget markup, and test organization.
- Exact separator for the minimal Phase 3 tuple codec (must round-trip through one decoded segment).
- Introspection query shape (separate queries vs joins) as long as D-02's per-concern contract and typed row structs hold.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Product and scope
- `SPEC.md` §4.2 (introspection), §4.3 (dynamic query & type mapping), §4.6 (UI & frontend architecture) - the blueprint this phase realizes.
- `.planning/ROADMAP.md` § Phase 3 - goal and five success criteria.
- `.planning/REQUIREMENTS.md` - SCHEMA-01..05, QUERY-01..07, UI-01..05.
- `.planning/PROJECT.md` - constraints: PostgreSQL only, Askama + Alpine + rust-embed, zero Node.js in the product build.

### Prior phase decisions
- `.planning/phases/01-workspace-foundation-core-contract/01-CONTEXT.md` - DTO contract, route parser, error mapping, base_path.
- `.planning/phases/02-dual-framework-walking-skeleton/02-CONTEXT.md` - adapter boundary, E2E parity harness.
- `.planning/phases/02-dual-framework-walking-skeleton/02-VERIFICATION.md` - what the dual-framework proof established.

### Engineering rules
- `AGENTS.md` - zero-panic, SQL injection prevention, templates/assets in core, UI via ui-ux-pro-max, quality gates.
- `docs/architecture.md`, `docs/security.md`, `docs/frontend.md` - documentation that must stay in sync.

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `crates/sqlx-admin-core/src/{panel,request,response,route,error,config}.rs`: the dispatcher, DTOs, route grammar and error mapping this phase builds handlers on.
- `crates/sqlx-admin-core/tests/contract.rs` and `crates/sqlx-admin-e2e/`: the public-API and parity test patterns to extend.
- Root `Cargo.toml` `[workspace.dependencies]`: `sqlx` (default features off), `http`, `thiserror`, `serde_json` already declared; `askama`, `rust-embed`, `mime_guess` must be added here.
- `docs/frontend.md` and `docs/security.md`: the existing docs pages for the UI and security decisions.

### Established Patterns
- Owned DTOs on `http` types; identifiers allowlisted then quoted, values always bound.
- Zero-panic lint policy (`unwrap`/`expect`/`panic`/`indexing_slicing`/`as` casts denied) - slice patterns and iterators.
- Inline unit tests + `tests/` integration suites; docs on every public item.

### Integration Points
- `crates/sqlx-admin-core/src/panel.rs`: the 501 arms become real handlers for list/detail/assets/dashboard/refresh.
- `crates/sqlx-admin-core/src/config.rs`: allowed schemas, search columns, per-page cap, masking config arrive here.
- `crates/sqlx-admin-e2e/`: extend the shared table with DB-backed cases once a PostgreSQL fixture exists (docker compose or sqlx::test).
- `.github/workflows/quality.yml`: the PostgreSQL service is already configured for DB-backed tests.

</code_context>

<specifics>
## Specific Ideas

- SPEC §4.3 parameter conventions: `?page=1&per_page=25&sort=created_at&dir=desc&q=search_term&filter[status]=active`.
- SPEC §4.6: `<meta name="admin-base-path">` for Alpine URL building; `x-data="dataTable()"` for grid state.
- ui-ux-pro-max pre-delivery checklist: contrast 4.5:1, visible focus states, 44x44 touch targets, `prefers-reduced-motion`, responsive at 375/768/1024/1440.

</specifics>

<deferred>
## Deferred Ideas

- FK lookup endpoint + Alpine combobox, forms, CSRF, audit viewer - phases 4-5.
- Bulk actions, saved views, export - v2 backlog.

</deferred>

---

*Phase: 3-Schema Introspection & Read-Only Browser*
*Context gathered: 2026-12-20*
