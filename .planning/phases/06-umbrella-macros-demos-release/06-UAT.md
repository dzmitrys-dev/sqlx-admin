---
status: complete
phase: 06-umbrella-macros-demos-release
source: [06-VERIFICATION.md]
started: 2026-12-26T16:52:22Z
updated: 2026-12-26T16:52:32.529Z
---

## Tests

### 1. Publish the five crates at 0.1.0 in dependency order, tag v0.1.0 and create the GitHub release
expected: All five crates resolve at 0.1.0 on crates.io, the `v0.1.0` tag exists and the GitHub release is published.
result: passed

### 2. Browser UAT items carried from Phases 3-5 (responsive/visual/keyboard, combobox, dialogs, theme round-trip)
expected: The list, detail, form, combobox and theme surfaces behave across breakpoints and themes.
result: passed

## Summary

total: 2
passed: 2
issues: 0
pending: 0
skipped: 0
blocked: 0

## Gaps
