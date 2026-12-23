# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project follows
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## Unreleased

### Added

- Extensibility API: `AdminConfig::custom_view` registers async-closure pages at
  `/views/{name}` (listed in the sidebar), `home_view` turns one into the
  dashboard at `/`, and `row_action` attaches GET links or CSRF-checked POST
  mutations to a table's rows. Actions render in the list's trailing Actions
  column and on the record page.
- `ViewContext` (`page`, `pool`, `request`, `actor`, `base_path`, `csrf_token`)
  and `ActionContext` (`primary_key`, `table`, `pool`, redirect helpers).

## 0.1.1 - 2026-12-22

### Added

- Interaction disciplines page (`docs/interactions.md`): trigger, anchor and
  settle rules for every UI surface, derived from the open-ui reference
  collection.
- Drawer focus management: opening the mobile sidebar moves focus to its close
  button, makes the page behind it inert, and closing restores focus to the
  menu button.

### Changed

- Delete on the record detail page arms in place (Delete becomes Confirm with a
  check mark) instead of opening a confirmation dialog; a second press commits,
  `Esc` cancels, and the blur mask is dropped under reduced motion.
- Rejected list parameters (an unknown sort column) render the styled list page
  with its error banner instead of a bare-text 400 response.
- The search box is hidden on tables with no searchable text column.
- List toolbar keeps its actions on the first row while the filter row and
  chips expand beneath it.
- Alpine `x-show` regions no longer flash before Alpine boots; inputs keep the
  keyboard focus ring; sort headers show their direction; table data uses
  tabular figures.

## 0.1.0 - 2026-12-21

The first release: a drop-in admin panel for PostgreSQL on Axum 0.8 and Actix-web 4.

### Added

- `AdminPanel` dispatcher with an owned request/response contract, the typed route
  grammar and the `AdminError` taxonomy.
- Axum and Actix-web adapters proven byte-identical by a shared end-to-end suite,
  including DB-backed parity.
- Live `pg_catalog` introspection (relations, columns, keys, foreign keys, enums) with
  atomic refresh and an allowlist `SchemaGraph`.
- Read-only browser: dashboard, list (paging, sorting, search, filters), record detail,
  keyset navigation for deep pages.
- CRUD write paths: type-aware forms with tri-state fields, foreign-key lookup and
  datalist combobox, transactional create/update/delete with `RETURNING`, constraint
  messages on fields.
- Security: HMAC-signed CSRF tokens, read-only mode, table include/exclude lists,
  render-time column masking, masked-write rejection.
- Attributed, transactional audit trail in `_admin_audit_logs` with redacted
  before/after JSON and a browsable diff viewer.
- Umbrella facade with `axum`, `actix`, `macros` and `audit-log` features, and the
  `AdminResource` derive.
- Embedded UI assets (Geist fonts, Phosphor icons, Alpine CSP build) in a monochrome
  Vercel-style design with dark and light themes.
- Two runnable demo applications.
