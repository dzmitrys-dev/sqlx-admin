# Phase 7: Extensibility: custom views, dashboards and row actions - Context

**Gathered:** 2026-12-23
**Status:** Ready for planning

<domain>
## Phase Boundary

Extension points of the panel: custom pages, custom dashboards and custom actions on table rows. The base API (`CustomView`, `RowAction`, `ViewContext`, `ActionContext`, `/views/{name}` and `/{table}/{pk}/actions/{name}`) already ships in `crates/sqlx-admin-core/src/ext.rs`; this phase's remaining work is the refinements decided below. No new data sources, no auth/authorizer hook (EXT-01), no i18n (EXT-03) - those are separate v2 requirements.

</domain>

<decisions>
## Implementation Decisions

### Extension API shape (already implemented)
- **D-01:** Registration is builder + async closures (`CustomView::new(name, title, handler)`, `RowAction::new(table, name, label, handler)`), never a user-implemented trait. Handlers receive owned contexts, so `async move` works without lifetime parameters. — **Reversibility:** costly — it is the public API of the extension surface.
- **D-02:** Row actions render in the trailing `Actions` column of the list page and beside the record actions on the detail page; the actions column is sticky on narrow screens. — **Reversibility:** costly — templates, view models and docs depend on it.
- **D-03:** An action is a `GET` link by default; `.post()` makes it a CSRF-checked form post that works without JavaScript. Read-only mode hides `POST` actions and the dispatcher rejects them. A `POST` action answers `405` to `GET`; an unknown action is a `404`.
- **D-04:** Registrations live on `AdminConfig`; routes are `/views/{name}` (with `views` reserved) and `/{table}/{pk}/actions/{name}` (with `actions` reserved as the third segment). `home_view(name)` points `/` at a registered view and falls back to the table index when the name is unknown.

### Action UX
- **D-05:** Dangerous actions confirm with the same inline arm used by Delete (open-ui Snippets 022), not a browser `confirm()`: the first tap arms the button, the second confirms, `Esc` cancels. Without JavaScript the form falls back to submitting directly (native `confirm()` may stay as the no-JS path).
- **D-06:** Arm applies only to danger-styled actions; at most one button is armed at a time; the armed state resets on `Esc`, a click outside, and focus loss.

### View toolkit
- **D-07:** Custom views get all three options, deliberately: (a) design-system helpers for common pieces (table by schema, badges, toolbar, cards), (b) raw HTML through `ctx.page(html)`, and (c) the user's own template - the user renders their Askama template and passes the HTML in.
- **D-08:** The template hook also offers a template registry (register by name, panel renders with a context) and a section composer (`ctx.section(title, html)` and friends); the three approaches compose rather than exclude each other.

### Dashboard composition
- **D-09:** Both dashboard paths stay: `home_view` replaces the home page, and widgets can be added to the default dashboard (EXT-04). No path removes the table index from the sidebar.
- **D-10:** Widget registration supports all three shapes: builder + async closure (`AdminConfig::dashboard_widget(Widget::new("Metrics", handler))` in registration order), declarative widgets (table counter, link card, badge list), and an explicit grid with placement (`main` / `side` / `top`, size).

### Action semantics
- **D-11:** `ActionContext` exposes every level of write support: the raw `PgPool`, a transaction/audit helper, the typed `create` / `update` / `delete` operations with `RETURNING` and audit in one transaction, the low-level `FormField` / `FieldValue` + `parse_form()` API, and a transaction closure (`ctx.write(|tx| async { ... })`) for arbitrary SQL.
- **D-12:** Custom actions own their transaction when they use the closure path; the typed operations write the audit row themselves, exactly like the built-in mutations.

### Flexibility preference
- **D-13:** When a trade-off is "one way vs every way", the user consistently chooses to expose all variants for flexibility (six of six such questions). Downstream agents should prefer composable APIs that keep each option available, with the simple path as the default.

### the agent's Discretion
- Exact helper names and signatures for the view toolkit, widget placement types and write-API wrappers.
- How the arm state is shared between multiple action buttons (one Alpine store vs per-button state).
- Test organization for the new extension paths.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Product and scope
- `.planning/ROADMAP.md` § Phase 7 - goal and dependency on Phase 6.
- `.planning/REQUIREMENTS.md` - v2 requirements this phase promotes: DATA-02 (bulk and custom row actions), EXT-02 (plugin system and custom field renderers), EXT-04 (dashboard widgets and charts).
- `.planning/PROJECT.md` - constraints: PostgreSQL only, Askama + Alpine + rust-embed, zero Node.js in the product build.

### Design and interaction
- `docs/frontend.md` - design system, tokens, accessibility checklist (ui-ux-pro-max workflow).
- `docs/interactions.md` - trigger / anchor / settle disciplines derived from open-ui; the inline arm is Snippets 022.
- `docs/extensibility.md` - the shipped extension API and its documented behavior.
- <https://github.com/21ar/open-ui> - reference collection; read `AI.md` and `guides/index.json` before copying an interaction pattern.

### Code
- `crates/sqlx-admin-core/src/ext.rs` - `CustomView`, `RowAction`, `ViewContext`, `ActionContext`.
- `crates/sqlx-admin-core/src/config.rs` - registration methods and `visible_row_actions_for`.
- `crates/sqlx-admin-core/src/route.rs` - `/views/{name}` and `/{table}/{pk}/actions/{name}` parsing.
- `crates/sqlx-admin-core/src/panel.rs` - dispatch, method checks, CSRF gate, custom view runner.
- `crates/sqlx-admin-core/src/ui/templates.rs` - `ActionView`, `RowView`, `CustomPage`.
- `crates/sqlx-admin-core/templates/action.html`, `custom.html`, `list.html`, `detail.html`.
- `examples/axum-saas-demo/src/main.rs` - demo registrations (Insights view, Promote action).

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `AdminConfig` builder: new registrations follow the `_value()` accessor convention and the `Handler<T>` pointer-identity wrapper that keeps `PartialEq` without comparing closures.
- `ActionView` / `RowView` / `CustomPage` view models and the `action.html` partial: reuse them for any new action surface instead of new markup.
- `PrimaryKey::action_href` and `PrimaryKey::href`: the only place row URLs are built.
- `AdminPanel::authorize_mutation`: the read-only + CSRF gate every mutating extension must pass.
- `crate::ui::templates::error_page`: render typed errors as styled pages instead of bare text.
- `nav_items(config, graph, active_table, active_view)`: the single sidebar builder - custom views plug in there.

### Established Patterns
- Owned DTO contexts across the adapter boundary; no framework type ever reaches core.
- `pub(crate)` Askama view structs with precomputed values; templates own all markup.
- Zero-panic library code, typed `AdminError`, `#[must_use]` accessors.
- Dual-adapter parity is proven by the shared table in `crates/sqlx-admin-e2e`.
- Tests live beside the module plus DB-backed integration tests in `crates/sqlx-admin-core/tests`.

### Integration Points
- `route.rs` parse match, `panel.rs` dispatch chain, `ui/templates.rs` view models, the Askama templates, and `docs/extensibility.md`.

</code_context>

<specifics>
## Specific Ideas

- The inline arm interaction follows open-ui Snippets 022 (Delete to Confirm): blur mask, label and color swap in place, second tap commits, `Esc` cancels.
- The user explicitly asked to keep ui-ux-pro-max and <https://github.com/21ar/open-ui> as design references for this phase.

</specifics>

<deferred>
## Deferred Ideas

None - discussion stayed within phase scope. EXT-01 (authorizer/RBAC hook) and EXT-03 (i18n) remain separate v2 requirements.

</deferred>

---

*Phase: 7-Extensibility: custom views, dashboards and row actions*
*Context gathered: 2026-12-23*
