---
phase: 07-extensibility-custom-views-dashboards-and-row-actions
review: 07-REVIEW.md
reviewed: 2026-12-23T09:54:24Z
updated: 2026-12-23T10:30:00Z
severity: critical: 1, warning: 5, info: 6
open: 0
---

# Phase 07 Review Disposition

Every finding was resolved in `fb8aa3c fix(review): resolve the phase 07 code review findings`; no row is deferred.

| Finding | Severity | Disposition | Source |
| --- | --- | --- | --- |
| CR-01 | critical | fixed | Confirm messages are `data-confirm` attributes read by a delegated submit/click listener; inline JS string literals are gone. |
| WR-01 | warning | fixed | The 768 px media query resets the dashboard placement to `grid-column: 1 / -1`. |
| WR-02 | warning | fixed | `.dashboard-widgets` is a grid; `Small` caps its track, `Medium` fills one, `Large` spans the row. |
| WR-03 | warning | fixed | `ActionView::for_row` uses `visible_row_actions_for`, so read-only hides POST actions. |
| WR-04 | warning | fixed | Dashboard, audit and error pages key `nav_is_empty` on the rendered nav items. |
| WR-05 | warning | fixed | `WidgetContext::render_template` makes the documented widget-template path reachable (unit-tested). |
| IN-01 | info | fixed | The unreachable `.max(0.0)` clamp is removed from the chart scale. |
| IN-02 | info | fixed | The redundant `count.max(0)` is removed; the exact fallback guarantees a non-negative count. |
| IN-03 | info | fixed | Bulk action names are percent-encoded through the shared `encode_segment` helper. |
| IN-04 | info | fixed | Detail edit/delete URLs are built from `PrimaryKey::href`. |
| IN-05 | info | fixed | The demo documents that each typed update commits separately and `ctx.write` is the atomic option. |
| IN-06 | info | fixed | `aria-pressed` is emitted only on the button form, never on the link. |
