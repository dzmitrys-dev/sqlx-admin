# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project follows
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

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
