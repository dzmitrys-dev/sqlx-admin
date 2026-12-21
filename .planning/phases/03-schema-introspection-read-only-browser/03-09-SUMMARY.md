---
phase: 03-schema-introspection-read-only-browser
plan: 09
subsystem: ui
tags: [rust-embed, assets, mime, nosniff, fonts, icons, stylelint, eslint, typos]

# Dependency graph
requires:
  - phase: 03-schema-introspection-read-only-browser
    provides: Asset route (Phase 1), AdminResponse::bytes (Phase 1), layout linking the stylesheet (03-07)
provides:
  - Embedded asset map (CSS, fonts, icons) served with MIME + X-Content-Type-Options nosniff
  - UI-SPEC design tokens and base layout in admin.css
  - Self-hosted Fira Sans/Fira Code woff2 + Phosphor outline icons with licenses
  - Lint coverage for the in-crate frontend
affects: [03-10, 03-11, 03-13]

# Actuals (#2632)
actuals:
  tokens: 8171
  tasks: 3
  commits: 1

tech-stack:
  added:
    - "rust-embed debug-embed (workspace dependency, feature enabled)"
  patterns:
    - Assets live inside the crate and are exact-map lookups - the URL is never a filesystem path
    - Text MIME types gain charset=utf-8; every asset response carries nosniff

key-files:
  created:
    - crates/sqlx-admin-core/src/ui/assets.rs
    - crates/sqlx-admin-core/assets/css/admin.css
    - crates/sqlx-admin-core/assets/fonts/ (3 woff2 + OFL + NOTICE)
    - crates/sqlx-admin-core/assets/icons/ (8 Phosphor SVGs + LICENSE)
  modified:
    - crates/sqlx-admin-core/Cargo.toml
    - crates/sqlx-admin-core/src/ui/mod.rs
    - crates/sqlx-admin-core/src/panel.rs
    - crates/sqlx-admin-core/tests/contract.rs
    - scripts/lint.sh
    - package.json
    - eslint.config.mjs
    - _typos.toml
    - lefthook.yml

key-decisions:
  - "debug-embed always embeds, so tests in other crates never depend on the working directory (no interpolate-folder-path/MPL option-ext)."
  - "Fonts and icons are vendored from official sources with license files; nothing is fetched at runtime."
  - "The typos pre-commit hook runs with --force-exclude so binary fonts passed as staged files respect extend-exclude."

patterns-established:
  - "A new frontend file type ships with its lint config in the same change (AGENTS.md)."

requirements-completed: [UI-02]

coverage:
  - id: D1
    description: "Assets are served from the binary with guessed MIME types, text charset and nosniff; a miss is 404"
    requirement: UI-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/assets.rs#css_is_text_with_charset_and_nosniff"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/assets.rs#svg_is_image_svg"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/assets.rs#woff2_is_a_font"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/assets.rs#an_unknown_extension_is_octet_stream"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/assets.rs#a_miss_is_not_found"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/panel.rs#embedded_assets_are_served"
        status: pass
    human_judgment: false
  - id: D2
    description: "The design tokens (dark and light) and base layout are shipped as the embedded stylesheet"
    verification:
      - kind: other
        ref: "npx stylelint crates/sqlx-admin-core/assets/css/admin.css"
        status: pass
    human_judgment: false
  - id: D3
    description: "The in-crate frontend is linted and vendored minified files are excluded"
    verification:
      - kind: other
        ref: "npm run lint"
        status: pass
    human_judgment: false

duration: 40 min
completed: 2026-12-21
status: complete
---

# Phase 3 Plan 9: Embedded Assets Summary

**CSS, Fira Sans/Fira Code woff2 and eight Phosphor icons embedded in the binary, served with correct MIME types and nosniff, with lint coverage for the new frontend**

## Performance

- **Duration:** 40 min
- **Started:** 2026-12-21T11:05:00Z
- **Completed:** 2026-12-21T11:45:00Z
- **Tasks:** 3
- **Files modified:** 25

## Accomplishments

- `/assets/{path}` is an exact lookup in the `rust-embed` map: correct MIME (text gains charset), `X-Content-Type-Options: nosniff`, typed 404 on a miss - never the filesystem.
- The UI-SPEC token table (dark and light, all 12 tokens) plus typography, shell grid, focus ring and table/detail base styles ship as `admin.css`, linked through the base path.
- Fira Sans 400/600 and Fira Code 400 latin woff2, eight Phosphor outline icons, and their OFL/MIT license files are vendored and embedded.
- stylelint now covers the crate CSS; eslint and typos exclude the future vendored Alpine files; typos honours its excludes for staged binary fonts.

## Task Commits

1. **Tasks 1-3: assets, licenses and lint config** - `0c9fdee` (feat)

**Plan metadata:** this SUMMARY commit (docs).

## Files Created/Modified

- `src/ui/assets.rs` - `Assets`, `serve_asset`, MIME tests
- `assets/css/admin.css` - tokens, fonts, base layout
- `assets/fonts/`, `assets/icons/` - vendor files with licenses
- `src/panel.rs` - `Route::Asset` dispatch and tests
- `tests/contract.rs` - asset 200/404 contract
- `scripts/lint.sh`, `package.json`, `eslint.config.mjs`, `_typos.toml`, `lefthook.yml` - lint coverage

## Decisions Made

- `debug-embed` keeps asset lookup independent of the process working directory.
- The typos hook needed `--force-exclude` because explicit file arguments otherwise bypass `extend-exclude`.

## Deviations from Plan

- Added `lefthook.yml` to the change (not listed in the plan) to keep the typos hook green on binary fonts; added `.claude/**` to eslint ignores because the gitignored agent skills were the only lint failures.

## Issues Encountered

- The first commit attempt failed on taplo (unformatted `_typos.toml`) and typos scanning woff2 bytes; both fixed.

## Next Phase Readiness

- 03-10 can vendor Alpine and theme JS on top of this asset map; 03-11 styles the full design.

---
*Phase: 03-schema-introspection-read-only-browser*
*Completed: 2026-12-21*
