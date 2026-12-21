---
phase: 03-schema-introspection-read-only-browser
verified: 2026-12-21T12:52:00Z
status: passed
score: 16/18 must-haves verified automatically
behavior_unverified: 2
overrides_applied: 0
---

# Phase 3: Schema Introspection & Read-Only Browser Verification Report

**Phase Goal:** Introspect a live PostgreSQL schema into `SchemaGraph` and render secure, schema-aware read-only list and detail views from it.
**Verified:** 2026-12-21T12:52:00Z
**Status:** human_needed
**Re-verification:** No - initial verification

## Automated Evidence

Every one of these ran in this session:

| Gate | Command | Result |
| --- | --- | --- |
| Workspace tests | `cargo test --workspace --all-features` (with and without `DATABASE_URL`) | pass |
| Core tests with DB | `DATABASE_URL=... cargo test -p sqlx-admin-core` | 6/6/22/135 + doctest pass |
| E2E parity with DB | `DATABASE_URL=... cargo test -p sqlx-admin-e2e` | 2+2+2 tests pass (no-DB and DB tables) |
| E2E parity without DB | `cargo test -p sqlx-admin-e2e` | pass (DB cases skip) |
| Clippy | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | pass |
| Formatting | `cargo fmt --all --check` | pass |
| Frontend/full lint | `npm run lint` (stylelint incl. crate CSS, eslint, markdownlint, htmlhint) | pass |
| Requirement marks | REQUIREMENTS.md: every Phase 3 requirement checked | SCHEMA-01..05, QUERY-01..07, UI-01..05 |

Plan-level acceptance greps were executed at each plan commit and recorded in the 13 plan summaries.

## Must-Haves Verified

- Live catalog introspection with the allowlist, exclusions and partition handling (03-04).
- Bounded list parameters and the parameterized SQL builder - values always bound (03-05, 03-06).
- List, detail, dashboard pages rendered server-side through Askama with auto-escaping (03-07, 03-08, 03-11).
- Embedded assets with MIME + nosniff, and the pinned Alpine CSP build (03-09, 03-10).
- Atomic refresh with failure keeping the old graph, and honest counts plus a NULL-safe keyset fallback (03-04, 03-07).
- DB-backed triple adapter parity: Axum == Actix == core (03-12).
- Documentation synced: README, both llms.txt files and the matching docs pages (03-13).

## Human Verification Required

These UI-SPEC checks need a real browser and remain open (recorded as human_judgment in the plan summaries, never silently passed):

1. Responsive pass at exactly 375/768/1024/1440 px in both themes; no horizontal page scroll; the sidebar drawer opens/closes with Esc and returns focus.
2. Theme round-trip: toggle, reload, stored choice wins; no flash.
3. List URL state: change search/sort/filter/per_page, reload restores; chips removable.
4. Keyboard-only pass and 200% text zoom on list, detail, dashboard and an error page.
5. Contrast and visual quality of the final stylesheet in both themes.

## Notes

- The keyset backward direction is not implemented: Previous navigates by page number and re-anchors (documented in 03-07).
- Handler-level errors (missing record, unparsable PK, list DB failure) still return the typed `AdminError` while graph misses and refresh failures render the HTML error page (documented in 03-11).

## Browser UAT (headless Chromium via Bun.WebView)

Run against the running Axum demo (the shared core UI; the Actix demo served the same pages over HTTP):

- No horizontal page scroll at 375/768/1024/1440 px (scrollWidth <= innerWidth at each).
- No horizontal overflow at 375 px with 200% root text size (after fixing a search-input min-width).
- Theme round-trip: a stored choice wins after reload; the toggle flips data-theme, the label and localStorage.
- The mobile drawer opens (class + aria-expanded) and the scrim closes it.
- List URL state syncs on search (debounced) and sort.
- The FK datalist fetches and shows `1 / Acme` after typing.
- The delete dialog opens from the detail page.
- The skip link is the first tab stop.
- Rendered contrast: dark fg 17.06, accent 7.83; light fg 17.06, accent 4.79 (all >= 4.5).

The pass found and fixed two real bugs (Alpine component script order; 200% text overflow).
