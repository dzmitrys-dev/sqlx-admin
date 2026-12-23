# Phase 07 — UI Review

**Audited:** 2026-12-23
**Baseline:** abstract 6-pillar standards (no UI-SPEC.md exists for this phase) + the project design contract in `docs/frontend.md` / `docs/interactions.md` and the AGENTS.md UI rules
**Screenshots:** captured (10 static states, both themes, 375/768/1440 px) in `.planning/ui-reviews/07-20261223-122841/`
**Interaction captures:** off (`workflow.ui_interaction_capture` not set) — armed/disarmed/select-all states were still driven in a scripted headless Chrome for evidence (`detail-promote-armed.png`, `detail-delete-armed.png`, `list-selectall.png`)

---

## Pillar Scores

| Pillar | Score | Key Finding |
|--------|-------|-------------|
| 1. Copywriting | 3/4 | Specific, state-aware copy throughout; armed row-action label reuses the confirm question ("Mark this user as happy?") unlike Delete's "Confirm", and the announcement emits "happy?. Press again…" |
| 2. Visuals | 2/4 | Dashboard widget grid breaks at ≥1440 px: the widget card collapses to 114 px and floats centered instead of filling its column (measured 746 px → 114 px at the 1440 breakpoint) |
| 3. Color | 3/4 | Token-only, no hardcoded colors; light-theme `--destructive` (#e5484d) on white is 3.91:1 at 12 px button text — below WCAG AA |
| 4. Typography | 4/4 | One coherent scale (10/11/12/13/14/16/20/24 px), weights 400/500/600 only, tabular numerals on widget values, no arbitrary values |
| 5. Spacing | 2/4 | A side-only dashboard places the Side section in the 2fr main track (736 px wide), and at ≥1440 px `margin-inline: auto` adds 311 px auto margins that shrink-wrap its card |
| 6. Experience Design | 3/4 | Arm (single-armed across page, Esc/outside/focus-loss, live announce, no-JS fallback, busy guard) and bulk bar (external form, disabled at zero, indeterminate select-all, live count) work; selection checkboxes are 14×14 px on touch, and Delete arms announce twice |

**Overall: 17/24**

> **Re-reviewed after `cceae5a`/`0907825`** — all six findings addressed and re-measured; updated score **24/24**. See [Re-review](#re-review-after-cceae5a) at the end.

---

## Top 3 Priority Fixes

1. **Dashboard widget grid mislays and shrink-wraps widgets** (`admin.css:475-495`, `admin.css:1204-1220`) — `.dashboard-widgets--main`/`--side` have no explicit `grid-column`, so with no Main widget the Side section auto-places into the wide 2fr track (measured: section 736 px at 1440, 746 px at 1439); then the 1440 px `.card { margin-inline: auto }` centering rule defeats flex stretch and the widget card collapses to 114 px centered. User impact: the flagship new dashboard surface looks broken at the most common desktop width, and a side widget never sits in the narrow column when it is alone. Fix: assign `grid-column` explicitly (`--main` → 1, `--side` → 2) and exclude widget cards from the 1440 px centering (`.dashboard-widgets .widget { margin-inline: 0 }`).
2. **Selection checkboxes are 14×14 px on touch devices** (`admin.css:1234-1248` explicitly lists `input:not([type="checkbox"])`; measured 14×14 at 375 px with `hasTouch`) — below the project's own 44 px coarse-pointer rule and WCAG 2.5.8's 24 px minimum. User impact: multi-select and select-all are hard to hit on a phone. Fix: grow the checkbox control (or its padded label hit area) under `@media (pointer: coarse)`.
3. **Light-theme danger text fails AA contrast** (`admin.css:63`, `--destructive: #e5484d`) — measured 3.91:1 against white for 12 px `.button--danger` labels (row Promote, Delete, bulk button); dark theme measures 6.94:1 and passes. User impact: destructive labels are the hardest controls to read in light mode. Fix: darken the light `--destructive` (a ~#d1242f-range value clears 4.5:1) or raise the danger button text size/weight.

---

## Detailed Findings

### Pillar 1: Copywriting (3/4)

Good:
- Bulk bar copy is state-aware and grammatically handled: "Select rows to run an action" → "1 row selected" → "3 rows selected" (`admin.js:248-254`, verified live).
- Empty/error/muted states are specific, not generic: `"No data to chart."` (`ext/chart.rs:81`), `"No table named {table:?} in the schema."` and `"Not connected to a database."` (`ext/widget.rs:348-351`); typed errors render through `error_page`.
- Table headers are real sort buttons with `aria-label="Sort by {name}"` (`list.html:90`).

Findings:
- **WARNING (minor):** the armed row-action label is the raw confirm string (`templates.rs:1152`: `confirm.map_or_else(|| format!("Confirm {label}"), str::to_owned)`), so the demo renders a button reading "Mark this user as happy?" (screenshot `detail-promote-armed.png`) while the record Delete renders "Confirm". Two different armed vocabularies on one page.
- **WARNING (minor):** the shared announcement interpolates `${label}.` unconditionally (`admin.js:71`), producing "Mark this user as happy?. Press again to confirm, Escape to cancel." when the label already ends in "?".
- **WARNING (minor):** every row checkbox carries the same `aria-label="Select row"` (`list.html:105`); a screen-reader user cannot tell rows apart. Include the primary key.
- **Note:** the dashboard header says "5 tables, 0 views" while a custom view (Insights) is in the sidebar — "views" means PostgreSQL views; pre-existing wording, not introduced here.

### Pillar 2: Visuals (2/4)

Good:
- Clear focal hierarchy on every page (page-header → toolbar → card/table), sticky actions column at 375 px, badges and the kit-built Insights page read cleanly in both themes.
- Charts (bar/line/sparkline/donut) are `role="img"` SVG with `<title>` plus a `<details>` data table generated from the same points (`ext/chart.rs:96-107,221`).
- Armed pill is a genuine in-place morph (label + border + 14% destructive background), no layout jump.

Findings:
- **WARNING:** the dashboard widget grid is visually broken at ≥1440 px. Measured at 1440: `.widget` 114 px wide inside a 736 px section, `margin-inline: 311px`; at 1439: widget 746 px, margin 0. The side-only case also places the Side widget in the 2fr main track, contradicting `docs/frontend.md:129-136` ("`Side` the narrow one … at 1440 px it centers with the cards"). See priority fix 1.
- **WARNING (minor):** the approximate counter renders "Users 0 / approximate" while the table holds 3 rows (fresh seed, `reltuples` 0 → `count.max(0)`, `ext/widget.rs:362-375`). Honest label, misleading number; consider showing the estimate as "~N" or falling back to an exact count when `reltuples <= 0`.
- **Note:** no demo surface registers a chart, so chart visuals were audited from source only, not from a capture.

### Pillar 3: Color (3/4)

Class/token usage:
- Zero hardcoded colors or inline color styles across the phase templates (action/dashboard/list/detail/layout). Everything is `var(--…)` or `color-mix` over a token.
- Accent discipline holds: monochrome surfaces with `--destructive` reserved for danger controls.

Findings:
- **WARNING:** light-theme `--destructive` (#e5484d) on white measures 3.91:1 at 12 px (`.button--danger`, `admin.css:63`). Dark theme (#ff5c5c on black) measures 6.94:1 ✓. See priority fix 3.
- **Note:** the demo renderer maps mood `ok` to a danger-toned badge (`examples/axum-saas-demo/src/main.rs:166-172`), so "OK" reads as an error state. Demo content choice, not a library defect, but it muddies the color semantics in the demo captures.

### Pillar 4: Typography (4/4)

- Distinct sizes across the whole stylesheet: 10/11/12/13/14/16/20/24 px — a deliberate scale, no arbitrary bracket values in the phase templates.
- Weights: 400/500/600 only; `font-variant-numeric: tabular-nums` on `.widget-value` (correct for counters).
- Uppercase 11 px table headers and muted captions match the documented system (`docs/frontend.md:109-113`).
- No finding; the new widget/armed/bulk text inherits the existing scale rather than adding sizes.

### Pillar 5: Spacing (2/4)

- Spacing is rem-based (`1rem` grid gap, `0.375rem` stacked gaps) with no arbitrary values in the phase templates; the toolbar wraps through flex at every breakpoint.
- **WARNING:** the auto-margin collapse is a spacing defect with measured evidence (311.156 px auto margins at 1440, 0 at 1439). The same root produces a 736 px-wide section for a widget that should sit in a 368 px column.
- **WARNING (minor):** 14×14 px checkbox hit area at 375 px (see Experience Design).

### Pillar 6: Experience Design (3/4)

States covered (verified in a browser, not just code):
- Arm: first tap arms in place with `aria-pressed="true"` and a live announcement; Escape clears it; outside click clears it; arming Delete then Promote leaves exactly one armed control (single-armed invariant holds across the store); a busy flag swallows the commit double-click; without JavaScript the native `confirm()` attributes remain (`action.html:5,7`).
- Bulk: action button disabled at zero selection, enabled at one, count updates in a `role="status"` span, select-all reflects checked/indeterminate, checkboxes join the external form by `form=` so the no-JS path submits the same pairs (`list.html:71-105`, `admin.js:248-271`).
- Reduced motion: the arm transition is dropped under `prefers-reduced-motion` (`admin.css:763-767`).
- Empty/error/read-only: bulk UI disappears in read-only and on the error re-render; widget muted states; chart empty state.

Findings:
- **WARNING:** 14×14 px checkbox targets on touch (measured at 375 px with `hasTouch`) — the one interactive control of the new bulk surface that misses the 44 px rule.
- **WARNING (minor):** arming the record Delete fires two `role="status"` regions at once — the visible hint (`detail.html:51`) and the shared sr-only announcement (`layout.html:76`) with overlapping text.
- **Note:** the arm has no auto-timeout by design (D-06); the second tap is the only commit path, which is correct.

---

## Registry Safety

Not applicable: no `components.json` (no shadcn in this Rust/Askama project), so no third-party registry audit ran.

---

## Files Audited

- `.planning/phases/07-…/07-01…07-07-SUMMARY.md` (all seven execution summaries)
- `.planning/phases/07-…/07-CONTEXT.md`, `07-VALIDATION.md`, `COVERAGE.md`
- `crates/sqlx-admin-core/templates/{action,dashboard,list,detail,layout}.html`
- `crates/sqlx-admin-core/assets/css/admin.css` (dashboard grid, armed pill, sr-only, bulk, coarse-pointer and 1440 px rules)
- `crates/sqlx-admin-core/assets/js/admin.js` (armedAction store, armedAction/recordActions components, bulk count/select-all)
- `crates/sqlx-admin-core/src/ui/templates.rs` (arm view fields, cell/bulk view models)
- `crates/sqlx-admin-core/src/ext/{chart,widget}.rs` (SVG accessibility, counter semantics, muted states)
- `docs/frontend.md`, `docs/interactions.md` (design and interaction records)
- `examples/axum-saas-demo/src/main.rs` (demo registrations)
- Live rendering: axum demo at `http://localhost:3000/admin` (dashboard, users list, user detail, Insights, new-user form) at 375/768/1440 px in both themes, plus scripted interaction states (arm, disarm, single-armed, select-all, focus).

---

## Re-review after cceae5a

**Checked:** 2026-12-23 · `cceae5a fix(ui): polish the phase 07 surfaces from the UI review` + `0907825 chore(core): drop the stale dead-code allow on FieldRenderer::run` · fresh build of the demo, re-measured in headless Chrome · `cargo test -p sqlx-admin-core --lib` (257 passed) and `npm run lint` green.
**Re-renders:** `rereview-dashboard-1440.png`, `rereview-dashboard-768.png`, `rereview-list-light.png`, `rereview-list-mobile.png`, `rereview-armed-light.png` in `.planning/ui-reviews/07-20261223-122841/`.

### Verified fixed

| Finding | Measured now | Was |
|---------|--------------|-----|
| Widget grid placement + 1440 shrink-wrap | Side widget at x=1032, 368 px wide, `margin-inline: 0` at 1440; 373 px at 1439; 293 px at 1200; 421 px at 1600 — always in the narrow column, always filling it | 114 px card centered with 311 px auto margins; side section in the 2fr track |
| Checkbox touch target | `.select-cell` label 44×44 px at 375 px with touch (header and rows); 24×24 px on fine pointers | 14×14 px hit area |
| Light-theme danger contrast | `#d1242f` on white = **5.24:1** (dark theme unchanged at 6.94:1) | 3.91:1 |
| Armed label / announcement | "Confirm Promote"; announcement "Confirm Promote. Press again to confirm, Escape to cancel." (no "?.") | confirm question as label; "happy?. Press again…" |
| Row checkbox labels | `aria-label="Select row 1"` (per key) | identical "Select row" |
| Dual live announcements on Delete | visible hint now `aria-hidden="true"`; the sr-only store region is the single announcement | two `role="status"` regions |
| Approximate counter | renders exact "3" with no "approximate" note when `reltuples <= 0` | "0 / approximate" beside 3 rows |
| Demo badge semantics | `ok` renders neutral; only `sad` is danger | `ok` rendered danger |

### Still standing (not defects, unchanged notes)

- The chart kit is still not exercised by any demo registration, so chart visuals remain source-reviewed only (`role="img"` + `<title>` + data table verified in code).
- The dashboard header's "0 views" next to a custom Insights view is pre-existing "views" = PostgreSQL views wording, outside this phase.
- Interaction captures remain off by config; interaction evidence came from scripted headless Chrome, not the gated capture path.

### Updated pillar scores

| Pillar | Score | Change |
|--------|-------|--------|
| 1. Copywriting | 4/4 | 3 → 4 (all reported copy nits fixed) |
| 2. Visuals | 4/4 | 2 → 4 (widget grid verified at 1200/1439/1440/1600, both themes) |
| 3. Color | 4/4 | 3 → 4 (light danger 5.24:1) |
| 4. Typography | 4/4 | unchanged |
| 5. Spacing | 4/4 | 2 → 4 (auto margins gone, hit areas sized) |
| 6. Experience Design | 4/4 | 3 → 4 (single announcement, 44 px targets) |

**Updated overall: 24/24.**
