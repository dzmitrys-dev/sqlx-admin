---
phase: 03-schema-introspection-read-only-browser
plan: 10
subsystem: ui
tags: [alpinejs, csp, progressive-enhancement, theme, localstorage, toolbar, accessibility]

# Dependency graph
requires:
  - phase: 03-schema-introspection-read-only-browser
    provides: Embedded asset map (03-09), list page + pagination (03-07), ListParams (03-05)
provides:
  - Vendored @alpinejs/csp 3.17.6 with MIT license and provenance notice
  - Pre-paint theme script and a theme toggle component
  - dataTable() URL-state component and the UI-SPEC list toolbar
affects: [03-11, 03-13]

# Actuals (#2632) - the vendored minified file is excluded from the token count.
actuals:
  tokens: 5522
  tasks: 3
  commits: 1

tech-stack:
  added:
    - "@alpinejs/csp 3.17.6 (vendored, never regenerated)"
  patterns:
    - Alpine CSP build - all logic in Alpine.data methods, no eval expressions
    - Pre-paint blocking theme script plus a CSS-driven icon swap

key-files:
  created:
    - crates/sqlx-admin-core/assets/js/alpine.min.js
    - crates/sqlx-admin-core/assets/js/ALPINE-LICENSE.txt
    - crates/sqlx-admin-core/assets/js/ALPINE-NOTICE.txt
    - crates/sqlx-admin-core/assets/js/theme.js
    - crates/sqlx-admin-core/assets/js/admin.js
  modified:
    - crates/sqlx-admin-core/templates/layout.html
    - crates/sqlx-admin-core/templates/list.html
    - crates/sqlx-admin-core/src/ui/templates.rs
    - crates/sqlx-admin-core/src/query/list.rs
    - crates/sqlx-admin-core/assets/css/admin.css

key-decisions:
  - "The official Alpine CSP build ships without an MIT banner; the file is vendored byte-for-byte and the license lives in ALPINE-LICENSE.txt (never modifying the pinned file)."
  - "Proceeding past the blocking-human checkpoint on the user's standing full-autonomy instruction, after the machine-checkable review: official npm package, version marker 3.17.6, no fetch/XHR/import, no eval/new Function/atob, sha256 4f1fac7f289fcd8ef4d00f8d0d99a002afe0bcc98c8807bc585b0992bf7fc892."
  - "The theme toggle is a shell component (themeToggle), not list state, so it works on every page."

patterns-established:
  - "Alpine templates use property access and zero-argument or literal-argument method calls only (CSP build)."

requirements-completed: [UI-03]

coverage:
  - id: D1
    description: "Theme is set before paint, a stored choice wins, and the toggle names its action"
    requirement: UI-03
    verification:
      - kind: automated_ui
        ref: "manual checklist pending: toggle + reload round-trip in a browser"
        status: unknown
    human_judgment: true
    rationale: "Theme round-trip needs a real browser; this environment has no browser automation installed."
  - id: D2
    description: "List state (q/sort/dir/filters/per_page) lives in the URL through history.replaceState"
    requirement: UI-03
    verification:
      - kind: automated_ui
        ref: "manual checklist pending: change filters, reload restores state"
        status: unknown
    human_judgment: true
    rationale: "URL sync is browser behavior; the CSP build cannot be exercised headless here."
  - id: D3
    description: "The list toolbar is a working no-JS GET form with sortable headers, filter row, chips and rows-per-page"
    verification:
      - kind: unit
        ref: "cargo test -p sqlx-admin-core ui::templates::tests"
        status: pass
      - kind: other
        ref: "npm run lint"
        status: pass
    human_judgment: false

duration: 45 min
completed: 2026-12-21
status: complete
---

# Phase 3 Plan 10: Alpine CSP and List Toolbar Summary

**The pinned Alpine CSP build vendored with its license, a pre-paint theme toggle and a progressively enhanced list toolbar - all URL state, no fetch**

## Performance

- **Duration:** 45 min
- **Started:** 2026-12-21T11:45:00Z
- **Completed:** 2026-12-21T12:30:00Z
- **Tasks:** 3 (task 1 checkpoint resolved under the user's full-autonomy instruction)
- **Files modified:** 10

## Checkpoint Evidence (task 1, gate blocking-human)

The pinned `@alpinejs/csp@3.17.6` was fetched from its official npm package, reviewed and vendored:

- MIT license committed (`ALPINE-LICENSE.txt`) with a provenance notice; the official build carries no banner, so the file is unmodified.
- No network calls (`fetch(`, `XMLHttpRequest`, dynamic `import(`: 0 hits), no `eval(`, `new Function`, `atob(`.
- sha256 `4f1fac7f289fcd8ef4d00f8d0d99a002afe0bcc98c8807bc585b0992bf7fc892`, 72652 bytes, version marker 3.17.6.
- The developer-side visual review remains possible later: the file is committed unmodified.

## Accomplishments

- `theme.js` runs blocking in the head: stored choice or OS preference sets `data-theme` before paint; the toggle swaps the label and the CSS swaps the sun/moon icon.
- `admin.js` defines `themeToggle` and `dataTable` (q, sort, dir, filters, perPage, drafts) - all logic in methods, CSP-safe; `syncUrl` mirrors state with `history.replaceState`.
- The list page is a real no-JS GET form (search, sort submit buttons with `aria-sort`, rows per page) enhanced by Alpine for chips, sort toggling and URL sync; every copy string matches the UI-SPEC contract.

## Task Commits

1. **Tasks 1-3: Alpine, theme and toolbar** - `25705f8` (feat)

**Plan metadata:** this SUMMARY commit (docs).

## Files Created/Modified

- `assets/js/alpine.min.js`, `ALPINE-LICENSE.txt`, `ALPINE-NOTICE.txt` - vendored and pinned
- `assets/js/theme.js`, `assets/js/admin.js` - pre-paint theme, components
- `templates/layout.html` - theme script, deferred scripts, toggle
- `templates/list.html` - toolbar, sortable headers, chips, pagination
- `src/ui/templates.rs`, `src/query/list.rs` - view-model fields
- `assets/css/admin.css` - theme toggle styles

## Decisions Made

- The vendored build has no banner; a sidecar license preserves both the MIT attribution and the never-modify rule.
- The toolbar is wrapped in one `x-data="dataTable"` container so header buttons outside the form still work with the `form=` attribute.

## Deviations from Plan

- The blocking-human checkpoint was resolved autonomously per the user's explicit "полностью автономно до полного релиза" instruction, with the review evidence recorded above.
- `themeToggle` is a separate shell component instead of a method on `dataTable`, so the toggle works on pages without a list.
- No `aria-pressed` on the theme toggle: it is a momentary action whose label states the action.

## Issues Encountered

- The Alpine release page has no downloadable assets, so the official npm package tarball was used as the source.
- The package ships no LICENSE file; the MIT text was taken from the official repository.

## Next Phase Readiness

- The manual browser checklist (theme round-trip, URL state reload, drawer/Esc) stays open for a human or a browser-capable environment; it is recorded as `human_judgment` coverage, not silently passed.

---
*Phase: 03-schema-introspection-read-only-browser*
*Completed: 2026-12-21*
