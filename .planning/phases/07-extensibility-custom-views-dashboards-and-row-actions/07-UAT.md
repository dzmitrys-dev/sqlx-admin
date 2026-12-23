---
status: testing
phase: 07-extensibility-custom-views-dashboards-and-row-actions
source: [07-VERIFICATION.md]
started: 2026-12-23T10:05:46Z
updated: 2026-12-23T10:05:46Z
---

## Current Test

number: 1
name: Armed danger row action and Delete
expected: |
  First activation arms (label/colour swap, aria-pressed on buttons, nothing
  submitted); the second commits exactly once with no second confirm dialog;
  Escape, an outside click and focus loss each disarm; at most one danger
  control is armed page-wide (row actions and record Delete share the store);
  the armed message is announced once through the hidden live region.
awaiting: user response

## Tests

### 1. Armed danger row action and Delete
expected: Two-tap commit with no second confirm dialog; single armed control page-wide; each disarm route works; live region announced once (screen reader).
result: [pending]

### 2. Widget grid responsiveness
expected: Top row full width, main/side columns above 768 px, one column below; no overflow or contrast regressions at 375/768/1024/1440 px in both themes with every widget state (closure, counter, link, badges, chart).
result: [pending]

### 3. Bulk selection column and bulk bar
expected: Readable bar and correct counts at the four breakpoints in both themes; select-all checked/indeterminate; buttons disabled at zero selected; usable 44x44 targets on coarse pointers.
result: [pending]

### 4. Field-renderer slot
expected: Registered HTML replaces only its cell across renderer, default, NULL, link, JSON and masked states on list and detail pages at the four breakpoints in both themes.
result: [pending]

### 5. Documentation accuracy sign-off
expected: Every documented helper, context method and rule in docs/extensibility.md exists as described in crates/sqlx-admin-core/src/ext.rs.
result: [pending]

## Summary

total: 5
passed: 0
issues: 0
pending: 5
skipped: 0
blocked: 0

## Gaps
