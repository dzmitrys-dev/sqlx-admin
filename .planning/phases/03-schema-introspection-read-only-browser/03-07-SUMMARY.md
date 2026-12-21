---
phase: 03-schema-introspection-read-only-browser
plan: 07
subsystem: ui
tags: [askama, templates, list-view, pagination, keyset, count, xss-escaping, accessibility]

# Dependency graph
requires:
  - phase: 03-schema-introspection-read-only-browser
    provides: SchemaGraph (03-04), ListParams (03-05), SelectQuery/Bind/Cell (03-06)
provides:
  - GET /{table} rendered as an Askama list page (layout + list templates, view models, render bridge)
  - Exact or honestly approximate row counts, page bounds, pagination links
  - Deep-page keyset fallback with a NULL-safe predicate and a URL cursor
affects: [03-08, 03-09, 03-10, 03-11, 03-12, 03-13, phase-4]

# Actuals (#2632)
actuals:
  tokens: 14129
  tasks: 3
  commits: 3

tech-stack:
  added: []
  patterns:
    - Askama view models precompute booleans/strings so templates stay logic-light
    - Option-valued view fields replace boolean flags (clippy::struct_excessive_bools)
    - Keyset cursor is a percent-encoded "~"-joined anchor carried by after=

key-files:
  created:
    - crates/sqlx-admin-core/templates/layout.html
    - crates/sqlx-admin-core/templates/list.html
    - crates/sqlx-admin-core/src/ui/mod.rs
    - crates/sqlx-admin-core/src/ui/templates.rs
    - crates/sqlx-admin-core/src/query/list.rs
    - crates/sqlx-admin-core/src/query/keyset.rs
  modified:
    - crates/sqlx-admin-core/src/lib.rs
    - crates/sqlx-admin-core/src/panel.rs
    - crates/sqlx-admin-core/src/query/mod.rs
    - crates/sqlx-admin-core/src/query/params.rs
    - crates/sqlx-admin-core/src/query/builder.rs
    - crates/sqlx-admin-core/tests/query.rs

key-decisions:
  - "Paging math lives in one Paging struct; the anchor probe targets the LAST row of the previous page so the strictly-after keyset predicate does not drop the page's first row."
  - "The next link carries the cursor (after=), the previous link returns to page-1 OFFSET; backward keyset is deferred."
  - "Past-the-last-page renders the empty state with the note and a Back to page 1 link instead of the generic empty copy."
  - "Count is skipped entirely in keyset mode; the reltuples estimate or no count is shown with the keyset label."

patterns-established:
  - "Template inheritance: list.html extends layout.html; both structs duplicate the shell fields Askama resolves from the child context."
  - "Every SQL fragment in keyset.rs is a fixed keyword sequence plus graph-owned quoted columns; values stay binds."

requirements-completed: [QUERY-01, QUERY-02, QUERY-06, QUERY-07, UI-01]

coverage:
  - id: D1
    description: "GET /{table} renders a server-side HTML list page; an unknown table is still a 404 before SQL"
    requirement: UI-01
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#list_page_renders_rows_over_http"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#list_page_renders_rows_and_the_active_entry"
        status: pass
    human_judgment: false
  - id: D2
    description: "Askama auto-escapes every DB value; no |safe on cells, names or tables"
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#hostile_values_are_escaped"
        status: pass
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#hostile_db_values_render_escaped"
        status: pass
    human_judgment: false
  - id: D3
    description: "Counts are exact for small tables and explicitly approximate above the threshold"
    requirement: QUERY-06
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#list_count_is_approximate_for_big_estimates"
        status: pass
    human_judgment: false
  - id: D4
    description: "Empty states, past-the-last-page note and pagination links follow the URL state"
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#empty_states_use_the_documented_copy"
        status: pass
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#pagination_links_follow_the_url_state"
        status: pass
    human_judgment: false
  - id: D5
    description: "A view without a primary key lists fine"
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#view_without_primary_key_lists"
        status: pass
    human_judgment: false
  - id: D6
    description: "Deep pages switch to keyset and state the mode"
    requirement: QUERY-06
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#deep_page_uses_keyset"
        status: pass
    human_judgment: false
  - id: D7
    description: "The NULL-safe keyset predicate matches PostgreSQL's own NULLS LAST window - no row lost or duplicated"
    requirement: QUERY-07
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/query.rs#keyset_keeps_null_rows_across_the_boundary"
        status: pass
    human_judgment: false
  - id: D8
    description: "Sidebar marks relations with their icon and the view badge"
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#sidebar_marks_relations"
        status: pass
    human_judgment: false

duration: 35 min
completed: 2026-12-21
status: complete
---

# Phase 3 Plan 7: List Page and Deep-Page Keyset Summary

**A real vertical slice - HTTP -> graph -> SQL -> rows -> Askama HTML - with exact/approximate counts and a NULL-safe keyset fallback that matches PostgreSQL's own ordering window**

## Performance

- **Duration:** 35 min
- **Started:** 2026-12-21T10:00:00Z
- **Completed:** 2026-12-21T10:35:00Z
- **Tasks:** 3
- **Files modified:** 12

## Accomplishments

- `GET /{table}` renders the layout + list page: sidebar with relation icons and `aria-current`, table caption/headers/cells, empty states, count line and pagination.
- Counts are exact for small relations; above a 100k planner estimate the estimate is shown with `~` and `COUNT(*)` is skipped. Deep pages state the keyset mode and never run a count.
- Deep pages anchor with one `OFFSET` probe on the previous page's last row, then scan with a NULL-safe predicate and `NULLS LAST` ordering; the next link carries the cursor.
- A 10k-row NULL-heavy fixture proves the keyset page equals PostgreSQL's own `ORDER BY ... NULLS LAST` window exactly.

## Task Commits

1. **Task 1: Askama list page** - `90d5d2d` (feat)
2. **Task 2: panel dispatch, counts and page bounds** - `2d23c17` (feat)
3. **Task 3: keyset fallback** - `9ad3f1b` (feat)

**Plan metadata:** this SUMMARY commit (docs).

## Files Created/Modified

- `templates/layout.html`, `templates/list.html` - shell and list markup (no inline styles or handlers)
- `src/ui/mod.rs`, `src/ui/templates.rs` - view models, render bridge, escaping tests
- `src/query/list.rs` - orchestration, counts, paging, cursor links
- `src/query/keyset.rs` - page mode, anchor codec, probe, NULL-safe predicate
- `src/query/builder.rs` - count mode, keyset assembly hooks, shared `sort_column`
- `src/query/params.rs` - `after` cursor parameter
- `src/panel.rs` - `Route::List` dispatch
- `tests/query.rs` - 10 new DB-backed tests

## Decisions Made

- The probe anchors on the last row of the previous page; anchoring on the page boundary itself would drop that row from the keyset page.
- Forward keyset only: the next link carries `after=`; Previous returns to the page-1 OFFSET address.
- A page past the end renders the empty state with `Page {n} is past the last page` and a `Back to page 1` link.

## Deviations from Plan

- Backward keyset is not implemented: `Previous` navigates by page number and re-anchors. The response still states the mode on the following hop.
- The approximate-count test asserts the rendered label rather than timing the skipped COUNT; the skip is structural (the count is only built in the Offset branch).

## Issues Encountered

- The anchor probe initially pushed `LIMIT 1` as SQL text plus a bind, producing a stray `$2`; fixed by binding both LIMIT and OFFSET.
- Clippy pedantic forced grouping `Paging::new` inputs into a `PageRequest` and replacing flag fields with options.

## Next Phase Readiness

- UI-01 stays open until 03-08/03-11/03-12 finish; QUERY-07 until 03-12.
- Assets (CSS/JS) are not shipped yet: templates link `/assets/css/admin.css`, which 501s until 03-09.

---
*Phase: 03-schema-introspection-read-only-browser*
*Completed: 2026-12-21*
