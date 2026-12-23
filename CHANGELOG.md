# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project follows
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## 0.2.0 - 2026-12-23

### Added

- View toolkit for custom views: the escaping-safe `Html` type, a `Page`
  section composer, design-system helpers (`card`, `badge`, `toolbar`,
  `schema_table`) and a named template registry (`AdminConfig::template`,
  `ViewContext::render_template`). `ViewContext` also exposes the panel
  `config` and the schema `graph`.
- `AdminConfig::custom_view` registers async-closure pages at `/views/{name}`
  (listed in the sidebar), `home_view` turns one into the dashboard at `/`,
  and `row_action` attaches GET links or CSRF-checked POST mutations to a
  table's rows.
- Dashboard widgets: `AdminConfig::dashboard_widget` with closure, declarative
  (`Widget::counter`, `counter_exact`, `link`, `badges`) and grid shapes
  (`WidgetSlot` top/main/side, `WidgetSize` small/medium/large).
  `WidgetContext` carries the request data and `render_template`.
- Accessible SVG charts: `ChartData` rendered as bar, line, sparkline or donut
  with a `<title>` and a matching data table in a `<details>` disclosure.
- Danger row actions arm inline on the first activation and commit on the
  second; `Esc`, an outside click and focus loss disarm, one danger control is
  armed page-wide (the record Delete shares the state), and the label swap is
  announced through a live region.
- Layered write API on `ActionContext`: `write` (managed transaction),
  `write_owned` (manual commit), a transactional `audit` helper, typed
  `create`/`update`/`delete` with audit, and `form_fields`/`record_fields`/
  `parse_form`. Every state-changing helper requires read-only mode to be off
  and the request to be a `POST` that passed the dispatcher's CSRF gate.
- Bulk actions: `AdminConfig::bulk_action` with `BulkAction` and
  `BulkActionContext`; the list gains a selection column, a CSRF-checked POST
  form and a bulk bar, and the dispatcher decodes, dedupes and arity-checks
  every submitted key before the handler runs.
- Custom field renderers: `FieldRenderer` registered per table and column
  replaces one cell on the list and detail pages, after masking.

### Changed

- Confirmations are `data-confirm` attributes handled by a delegated
  listener; no inline JavaScript is emitted.
- The light theme's danger color is darker (5.2:1 on white), selection
  checkboxes meet the touch size rule through their label, and dashboard
  widget cards fill their grid track at every breakpoint.
- Read-only mode hides `POST` row actions instead of rendering buttons the
  dispatcher rejects; sidebars list registered custom views even when the
  schema graph is empty.

### Fixed

- Approximate widget counters fall back to an exact count when PostgreSQL's
  `reltuples` estimate is zero.
- Bulk action names and detail edit/delete URLs are percent-encoded.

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
