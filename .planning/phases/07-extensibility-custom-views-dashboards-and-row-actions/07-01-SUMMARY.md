---
phase: 07-extensibility-custom-views-dashboards-and-row-actions
plan: 01
subsystem: ui
tags: [rust, askama, html-escaping, extension-api, template-registry]

# Dependency graph
requires:
  - phase: 06
    provides: the shipped extension surface (CustomView, ViewContext, /views/{name})
provides:
  - Html newtype escaped by construction (Askama's own escaper)
  - Page section composer plus card, badge, toolbar and schema_table helpers
  - RenderContext snapshot and the named template registry
  - ViewContext config/graph accessors, page_html, section and render_template
  - AdminConfig template registration with first-match lookup
affects: [07-03 widgets, 07-06 field renderers, 07-07 docs]

# Actuals (#2632) - same chars/4 scale as the plan estimate, measured from the realized diff.
actuals:
  tokens: 7438
  tasks: 3
  commits: 5

tech-stack:
  added: []
  patterns:
    - "Escaped-by-construction HTML newtype: every helper returns Html, raw is explicit"
    - "Template registry stores factory closures behind Handler<T> identity"

key-files:
  created:
    - crates/sqlx-admin-core/src/ext/kit.rs
    - crates/sqlx-admin-core/src/ext/registry.rs
  modified:
    - crates/sqlx-admin-core/src/ext.rs
    - crates/sqlx-admin-core/src/config.rs
    - crates/sqlx-admin-core/src/panel.rs

key-decisions:
  - "Html::text delegates to askama::filters::escape(_, Html); the Infallible error is matched away, never unwrapped"
  - "Html converts into String by value so helpers consume the fragment instead of triggering clippy::needless_pass_by_value"
  - "Page::push marks a bare fragment with an empty title sentinel - documented, and an empty-titled section renders bare too"
  - "TemplateEntry::new takes Fn(&RenderContext) -> T (a factory, not an instance) because askama::Template is not dyn-compatible"
  - "Duplicate template names keep the first registration, the same rule as custom_view_named"
  - "nav_is_empty in run_custom_view is computed from the nav entries, not the schema graph"

patterns-established:
  - "Kit helper contract: no helper returns a bare String of HTML; only Html carries markup"
  - "Registry entries map askama::Error to AdminError::Internal with a diagnostic message"

requirements-completed: [EXT-02]

coverage:
  - id: D1
    description: "A custom view reads config and graph, emits kit-escaped HTML and renders in the shell with its sidebar link even when the schema is empty"
    requirement: EXT-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/panel.rs#panel::tests::ext_custom_view_renders_escaped_html"
        status: pass
    human_judgment: false
  - id: D2
    description: "Html escapes tags, quotes and ampersands exactly once; raw markup is an explicit opt-in; Page composes sections and bare fragments in registration order; card, badge and toolbar reuse the design-system classes"
    requirement: EXT-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ext/kit.rs#ext::kit::tests"
        status: pass
    human_judgment: false
  - id: D3
    description: "schema_table renders one escaped row per column of an allowlisted relation and a typed NotFound for an unknown table"
    requirement: EXT-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ext/kit.rs#ext::kit::tests::schema_table_renders_one_row_per_column"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ext/kit.rs#ext::kit::tests::schema_table_rejects_an_unknown_table"
        status: pass
    human_judgment: false
  - id: D4
    description: "A registered Askama template renders by name with the request context; an unknown name is a typed error; duplicates keep the first registration; registration order is preserved"
    requirement: EXT-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ext/registry.rs#ext::registry::tests"
        status: pass
    human_judgment: false
  - id: D5
    description: "ViewContext::section wraps one composed section in the standard admin shell"
    requirement: EXT-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ext.rs#ext::tests::a_kit_section_renders_a_card"
        status: pass
    human_judgment: false

duration: 15min
completed: 2026-12-23
status: complete
plan_head_before: 029d70b6d90931145cfad7e920c0566b30c6b11c
plan_head_after: dc1e758263bb1fb1acd537cf7b0f6e3276014af5
---

# Phase 7 Plan 01: View Toolkit and Template Registry Summary

**Escaped-by-construction `Html` toolkit, a section composer and a named Askama template registry, wired into `ViewContext` with the panel config and schema graph**

## Performance

- **Duration:** 15 min (commit span)
- **Tasks:** 3
- **Files modified:** 5 (2 created, 3 modified)

## Accomplishments
- `Html` newtype backed by Askama's own HTML escaper, with `Html::raw` as the only documented trusted-markup door and an `Into<String>` conversion for consumers
- Design-system helpers (`card`, `badge`/`BadgeTone`, `toolbar`) and `schema_table` (allowlisted relation to escaped table markup, typed `NotFound` otherwise)
- `Page` section composer and `ViewContext::section`, rendering through the standard shell
- `RenderContext` snapshot plus the factory-closure template registry on `AdminConfig` (`template`, `templates_value`, `template_named` first-match) and `ViewContext::render_template`
- `ViewContext` now carries `AdminConfig` and a cloned `SchemaGraph`; `run_custom_view` derives sidebar emptiness from the nav entries, so custom views survive an empty schema

## Task Commits

Each task was committed atomically (TDD tasks carry a RED and a GREEN commit):

1. **Task 1: End-to-end - a custom view renders escaped kit HTML through the panel** - `866a1ec` (feat)
2. **Task 2: Section composer and design-system helpers** - `bf24ad0` (test, RED) then `76274d8` (feat, GREEN)
3. **Task 3: Template registry on the config** - `6e17a81` (test, RED) then `dc1e758` (feat, GREEN)

**Plan metadata:** the SUMMARY/STATE/ROADMAP commit that follows this file.

## TDD Gate Compliance

| Task | RED evidence | GREEN |
|------|--------------|-------|
| 2 | `bf24ad0`: `cargo test -p sqlx-admin-core kit` → FAILED, 3 passed / 8 failed on assertions (e.g. `sections_compose_in_registration_order` panicked at "section one renders") | `76274d8`: same command → 11 passed |
| 3 | `6e17a81`: `cargo test -p sqlx-admin-core registry` → FAILED, 2 passed / 2 failed (`a_registered_template_renders_with_the_context`, `a_duplicate_template_name_keeps_the_first_registration`) | `dc1e758`: same command → 4 passed |

Semantic assessment: in both RED runs the named target tests executed and failed on the planned assertion for the intended reason (stub output), not on setup, import or fixture faults; no target test was missing, skipped or unexpectedly green.

Note on format: `cargo test` emits neither TAP nor JUnit, so no machine-readable RED record was produced for the gsd evidence classifier; the RED commits and the command output above are the durable record.

## Files Created/Modified
- `crates/sqlx-admin-core/src/ext/kit.rs` - `Html`, `BadgeTone`, `Page`, `card`, `badge`, `toolbar`, `schema_table` and their unit tests
- `crates/sqlx-admin-core/src/ext/registry.rs` - `RenderContext`, `TemplateEntry` and their unit tests
- `crates/sqlx-admin-core/src/ext.rs` - kit/registry submodules and re-exports, `ViewContext` config/graph fields and accessors, `page_html`, `section`, `render_template`
- `crates/sqlx-admin-core/src/config.rs` - `templates` field, `template`, `templates_value`, `template_named`
- `crates/sqlx-admin-core/src/panel.rs` - `run_custom_view` passes the config and graph, derives `nav_is_empty` from the nav; the `ext_custom_view_renders_escaped_html` dispatcher test

## Decisions Made
- `Html` converts into `String` by value: helpers that only embed a fragment consume it, which keeps the by-value API without a `needless_pass_by_value` allow.
- `Page` stores `(escaped title, Html)` pairs; an empty title marks a bare fragment (`push`), and a section with an empty title renders bare the same way - documented on `push`.
- `TemplateEntry` stores a factory closure (`Fn(&RenderContext) -> T`) rather than a template instance, because `askama::Template` is not dyn-compatible; the entry renders fresh values per request.

## Deviations from Plan

None - plan executed exactly as written. (The RED commits carry minimal compiling skeletons so the repository's pre-commit clippy gate stays green; the GREEN commits replace them with the real behavior.)

## Issues Encountered
- Clippy's `needless_pass_by_value` fired on the first `page_html` shape; resolved by adding the consuming `From<Html> for String` conversion instead of an allow.
- `format_push_string` in `Page::render`; resolved by pushing the markup pieces directly.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- The kit and registry are ready for the widget registry (07-03) and the field-renderer lookup (07-06) to build on the same `Html` and `Handler<T>` conventions.
- `ViewContext` now carries the config and graph, so later view helpers need no further context plumbing.

---
*Phase: 07-extensibility-custom-views-dashboards-and-row-actions*
*Completed: 2026-12-23*

## Self-Check: PASSED

All created files and all five task commits verified present.
