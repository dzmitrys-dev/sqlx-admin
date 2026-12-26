# Roadmap: sqlx-admin

## Overview

sqlx-admin starts from an already-shipped documentation-first bootstrap and ends with five crates published at `v0.1.0`. The journey follows one dependency chain: the five-crate workspace and the framework-agnostic core contract come first; the dual-framework adapter boundary is proven with a walking skeleton before any SQL exists; then the same `SchemaGraph` drives the read-only browser, the CRUD write paths and the security/audit guardrails. The final phase closes the loop with the umbrella facade, the optional derive macro, runnable demos, documentation and an ordered, rehearsed publication.

## Phases

**Phase Numbering:**
- Integer phases (1, 2, 3): Planned milestone work
- Decimal phases (2.1, 2.2): Urgent insertions (marked with INSERTED)

Decimal phases appear between their surrounding integers in numeric order.

- [x] **Phase 1: Workspace Foundation & Core Contract** - Five-crate workspace, CI gates, crate reservations and the framework-agnostic core contract. (completed 2026-12-20)
- [x] **Phase 2: Dual-Framework Walking Skeleton** - Axum and Actix-web adapters proven identical by one shared end-to-end HTTP suite. (completed 2026-12-20)
- [x] **Phase 3: Schema Introspection & Read-Only Browser** - `SchemaGraph` from live PostgreSQL drives secure list and detail browsing. (completed 2026-12-21)
- [x] **Phase 4: CRUD Write Paths** - Type-aware forms, transactional mutations, CSRF and read-only enforcement. (completed 2026-12-21)
- [x] **Phase 5: Security Guardrails & Audit** - Masking, table allow-lists, `AdminActor` and a transactional audit viewer. (completed 2026-12-21)
- [x] **Phase 6: Umbrella, Macros, Demos & v0.1.0 Release** - Feature-complete facade, derive macro, demos, docs and publication. (completed 2026-12-26)
- [x] **Phase 7: Extensibility: custom views, dashboards and row actions** (completed 2026-12-26)

## Phase Details

### Phase 1: Workspace Foundation & Core Contract
**Goal**: Establish the five-crate workspace, the CI quality gates, the crates.io name reservations and the framework-agnostic core contract (owned DTOs, typed errors, route parser, `AdminPanel` dispatcher skeleton).
**Mode:** mvp
**Depends on**: Nothing (first phase)
**Requirements**: SETUP-01, SETUP-02, SETUP-03, CORE-01, CORE-02, CORE-03, CORE-04
**Success Criteria** (what must be TRUE):
  1. `cargo build --workspace --all-features` succeeds on Rust 1.94 / edition 2024, and the CI gates (fmt, clippy `-D warnings`, tests, MSRV check, `cargo deny`, `cargo audit`, docs/config linters) pass on a fresh clone.
  2. All five crate names are owned on crates.io at `v0.0.1` with real metadata (description, license, repository, docs.rs config).
  3. Every documented route (`/`, `/assets/{file}`, `/{table}`, `/{table}/new`, `/{table}/{pk}`, `/api/fk-lookup/{table}`, `/audit-logs`, `/schema/refresh`) parses into a typed route; malformed requests produce a typed 400/404, never a panic.
  4. `AdminPanel::handle(AdminRequest) -> Result<AdminResponse, AdminError>` is the single dispatch entry point, and library code contains no `.unwrap()`/`.expect()` (enforced by lints).
  5. `cargo tree -p sqlx-admin-core` shows no `axum` or `actix-web` anywhere in core's dependency tree, dev-dependencies included.
**Plans:** 5/5 plans complete

Plans:
**Wave 1**
- [x] 01-01-PLAN.md - Walking skeleton: one request end-to-end through the core contract
- [x] 01-02-PLAN.md - docs.rs metadata, deny-policy hashbrown skip, framework-separation CI gate

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 01-03-PLAN.md - Complete admin route grammar (TDD)
- [x] 01-04-PLAN.md - Full AdminError taxonomy and AdminResponse constructors

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 01-05-PLAN.md - DTOs, base-path config, dispatcher matrix, integration suite, docs sync

### Phase 2: Dual-Framework Walking Skeleton
**Goal**: Mount the panel through both the Axum 0.8 and Actix-web 4 adapters and prove identical behavior with one shared end-to-end HTTP suite.
**Mode:** mvp
**Depends on**: Phase 1
**Requirements**: ADAPT-01, ADAPT-02, ADAPT-03, ADAPT-04
**Success Criteria** (what must be TRUE):
  1. An Axum 0.8 app mounts the panel with one extension-trait call and receives admin HTML from the core dispatcher.
  2. An Actix-web 4 app mounts the same panel and returns identical status codes, headers and bodies for the same requests.
  3. The shared end-to-end HTTP suite runs unchanged against both framework test servers and passes.
  4. Mounting under an arbitrary base path (e.g. `/admin`) works identically in both adapters, and generated links include the base path.
  5. Each adapter crate stays under 500 LOC and contains no business logic or HTML.
**Plans:** 5/5 plans complete

Plans:
**Wave 1**
- [x] 02-01-PLAN.md - Walking skeleton: one request end-to-end through the Axum adapter and the shared suite
- [x] 02-02-PLAN.md - Query-preserving 301 redirect in core (TDD)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 02-05-PLAN.md - Walking skeleton on Actix-web: same suite unchanged, http 0.2 -> 1.x boundary, deny skips

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 02-03-PLAN.md - Full parity matrix over four mount prefixes plus adapter LOC guards

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 02-04-PLAN.md - Documentation sync: mount snippets, e2e crate, adapter READMEs

### Phase 3: Schema Introspection & Read-Only Browser
**Goal**: Introspect a live PostgreSQL schema into `SchemaGraph` and render secure, schema-aware read-only list and detail views from it.
**Mode:** mvp
**Depends on**: Phase 2
**Requirements**: SCHEMA-01, SCHEMA-02, SCHEMA-03, SCHEMA-04, SCHEMA-05, QUERY-01, QUERY-02, QUERY-03, QUERY-04, QUERY-05, QUERY-06, QUERY-07, UI-01, UI-02, UI-03, UI-04, UI-05
**Success Criteria** (what must be TRUE):
  1. Pointing the panel at a PostgreSQL database shows every table and view of the allowed schemas in the sidebar with no configuration, while `_sqlx_migrations` and audit tables stay hidden; `/schema/refresh` picks up a newly created table without a restart.
  2. A user can browse any table with capped pagination, allowlisted sorting, free-text search and column filters - hostile identifier fixtures never reach SQL and every value is bound.
  3. A user can open one record by primary key (composite keys included) and follow foreign-key links to the parent record's display column; enum and nullable columns render correctly.
  4. Large tables stay usable: approximate counts are shown and deep pages still work through the keyset fallback.
  5. The interface is responsive at 375/768/1024/1440 px with dark/light mode, keyboard-operable controls and 4.5:1 contrast; assets are served from the binary with correct MIME types; the design goes through ui-ux-pro-max and is recorded in `docs/frontend.md`.
**Plans:** 13/13 plans complete

Plans:
**Wave 1**
- [x] 03-01-PLAN.md - Async dispatcher contract: one awaited dispatch path through core and both adapters

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 03-02-PLAN.md - PostgreSQL dev infrastructure, Phase 3 dependencies and the DB test harness

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 03-03-PLAN.md - SchemaGraph domain model and identifier quoting (TDD)

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 03-04-PLAN.md - Catalog introspection, panel schema state and atomic refresh
- [x] 03-05-PLAN.md - Query parameter parsing (TDD)

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 03-06-PLAN.md - SQL builder, typed binding and row decoding with the hostile-identifier proof

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 03-07-PLAN.md - List page end-to-end, counts and keyset fallback

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 03-08-PLAN.md - Detail page, primary-key codec and foreign-key display

**Wave 8** *(blocked on Wave 7 completion)*
- [x] 03-09-PLAN.md - Embedded assets (CSS, fonts, icons) with MIME and lint configuration

**Wave 9** *(blocked on Wave 8 completion)*
- [x] 03-10-PLAN.md - Alpine dataTable, theme and the URL-state contract (has a blocking checkpoint)

**Wave 10** *(blocked on Wave 9 completion)*
- [x] 03-11-PLAN.md - Responsive, themed, accessible UI completion and the design record

**Wave 11** *(blocked on Wave 10 completion)*
- [x] 03-12-PLAN.md - DB-backed E2E parity and the adapter pool-retention proof

**Wave 12** *(blocked on Wave 11 completion)*
- [x] 03-13-PLAN.md - Documentation sync (README, llms.txt, docs pages, AGENTS.md)
**UI hint**: yes

### Phase 4: CRUD Write Paths
**Goal**: Create, edit and delete records through type-aware forms, with CSRF and read-only enforcement on every mutation.
**Mode:** mvp
**Depends on**: Phase 3
**Requirements**: CRUD-01, CRUD-02, CRUD-03, CRUD-04, CRUD-05, CRUD-06, CRUD-07, CRUD-08, SEC-01, SEC-02
**Success Criteria** (what must be TRUE):
  1. A user can create, edit and delete records of every v0.1 column type through generated form widgets, with missing/null/value distinguished for nullable fields.
  2. Foreign-key fields offer a keyboard-navigable lookup combobox, delete asks for explicit confirmation, and composite-key records work on every write route.
  3. PostgreSQL constraint violations (unique, foreign key, not-null) appear as field-level messages while the submitted values stay in the form.
  4. A mutation without a valid HMAC-signed CSRF token is rejected; the token travels via `<meta>` + `HttpOnly; SameSite=Strict` cookie and is verified from `X-CSRF-Token` in core.
  5. With `read_only(true)` every mutation returns 403 (proven by tests, not hidden buttons), and writes to masked columns are rejected.
**Plans**: 8/8 plans complete
- [x] 04-08-PLAN.md
- [x] 04-07-PLAN.md
- [x] 04-06-PLAN.md
- [x] 04-05-PLAN.md
- [x] 04-04-PLAN.md
- [x] 04-03-PLAN.md
- [x] 04-02-PLAN.md
- [x] 04-01-PLAN.md
**UI hint**: yes

### Phase 5: Security Guardrails & Audit
**Goal**: Enforce table/column policies and the injected `AdminActor` everywhere, and record every mutation in a transactional audit log with a browsable viewer.
**Mode:** mvp
**Depends on**: Phase 4
**Requirements**: SEC-03, SEC-04, SEC-05, AUDIT-01, AUDIT-02, AUDIT-03
**Success Criteria** (what must be TRUE):
  1. Configured table include/exclude lists hide tables from navigation and reject direct URL access to them.
  2. Masked column values never appear in any HTML response, FK lookup, filter, search or audit diff - a sentinel-absence sweep across every route proves it - and masked writes stay rejected.
  3. The embedding app's `AdminActor` is visible in the audit trail for each change, on both frameworks.
  4. Each successful mutation writes exactly one audit row in the same transaction: a failed or rolled-back mutation leaves no audit row and no data change.
  5. A user can browse and filter audit entries and open a before/after JSON diff drawer with sensitive values redacted.
**Plans**: 4/4 plans complete
- [x] 05-04-PLAN.md
- [x] 05-03-PLAN.md
- [x] 05-02-PLAN.md
- [x] 05-01-PLAN.md
**UI hint**: yes

### Phase 6: Umbrella, Macros, Demos & v0.1.0 Release
**Goal**: Ship `v0.1.0` - wire the umbrella crate's features, deliver the optional `AdminResource` derive, prove both frameworks with runnable demos, complete the documentation and publish all five crates.
**Mode:** mvp
**Depends on**: Phase 5
**Requirements**: MACRO-01, RELEASE-01, RELEASE-02, RELEASE-03
**Success Criteria** (what must be TRUE):
  1. `sqlx-admin` compiles in every feature combination (axum/actix/audit-log/macros on and off), and enabling one adapter never pulls the other framework into the dependency tree.
  2. `#[derive(AdminResource)]` works behind the `macros` feature, and the Axum and Actix demo apps run against ephemeral PostgreSQL with seeded data going through the panel.
  3. Rustdoc passes `#![warn(missing_docs)]` and `RUSTDOCFLAGS="-D warnings"`, with runnable doctests for both frameworks.
  4. README, the documentation site and both `llms.txt` files describe the shipped API.
  5. All five crates are published at `v0.1.0` in dependency order (core → macros → adapters → umbrella) with docs.rs builds green, and a fresh project can depend on the published `sqlx-admin`.
**Plans**: 4/4 plans complete
- [x] 06-04-PLAN.md
- [x] 06-03-PLAN.md
- [x] 06-01-PLAN.md
- [x] 06-02-PLAN.md

## Progress

**Execution Order:**
Phases execute in numeric order: 1 → 2 → 3 → 4 → 5 → 6 → 7

| Phase | Plans Complete | Status | Completed |
|-------|----------------|--------|-----------|
| 1. Workspace Foundation & Core Contract | 5/5 | Complete    | 2026-12-20 |
| 2. Dual-Framework Walking Skeleton | 5/5 | Complete    | 2026-12-20 |
| 3. Schema Introspection & Read-Only Browser | 13/13 | Complete    | 2026-12-21 |
| 4. CRUD Write Paths | 8/8 | Complete    | 2026-12-21 |
| 5. Security Guardrails & Audit | 4/4 | Complete    | 2026-12-21 |
| 6. Umbrella, Macros, Demos & v0.1.0 Release | 4/4 | Complete    | 2026-12-26 |
| 7. Extensibility: custom views, dashboards and row actions | 7/7 | Complete    | 2026-12-26 |

### Phase 7: Extensibility: custom views, dashboards and row actions

**Goal**: Extend the shipped extension API with the refinements the user decided: inline arm confirmation for danger row actions, a view toolkit with a template registry, dashboard widgets and accessible charts, a layered write API on `ActionContext`, bulk actions and custom field renderers - documented and parity-tested on both frameworks.
**Requirements**: DATA-02, EXT-02, EXT-04 (v2 requirements promoted by this phase)
**Depends on:** Phase 6
**Plans:** 7/7 plans complete

Plans:
**Wave 1**
- [x] 07-01-PLAN.md - View toolkit, render contexts and template registry
- [x] 07-02-PLAN.md - Arm confirmation UX for danger row actions

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 07-03-PLAN.md - Dashboard widgets, charts and the widget grid

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 07-04-PLAN.md - Layered write API on ActionContext

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 07-05-PLAN.md - Bulk actions

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 07-06-PLAN.md - Custom field renderers

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 07-07-PLAN.md - Docs, demo and e2e parity
