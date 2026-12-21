---
phase: 04-crud-write-paths
plan: 01
subsystem: security
tags: [csrf, hmac, sha2, cookies, meta-tag, askama]

# Dependency graph
requires:
  - phase: 03-schema-introspection-read-only-browser
    provides: The rendered page shell and AdminResponse cookies
provides:
  - CsrfContext (token + Set-Cookie) threaded into every page
  - Constant-time token verification
  - AdminConfig::csrf_secret with per-process default
affects: [04-03, 04-07]

# Actuals (#2632)
actuals:
  tokens: 9000
  tasks: 2
  commits: 1

tech-stack:
  added:
    - "hmac 0.12, sha2 0.10, hex 0.4 (SPEC-pinned)"
  patterns:
    - "Double-submit CSRF: HttpOnly SameSite=Strict cookie + HMAC-signed meta token"

key-files:
  created:
    - crates/sqlx-admin-core/src/csrf.rs
  modified:
    - Cargo.toml
    - crates/sqlx-admin-core/Cargo.toml
    - crates/sqlx-admin-core/src/config.rs
    - crates/sqlx-admin-core/src/lib.rs
    - crates/sqlx-admin-core/src/panel.rs
    - crates/sqlx-admin-core/src/ui/templates.rs
    - crates/sqlx-admin-core/templates/layout.html
    - crates/sqlx-admin-core/src/query/list.rs
    - crates/sqlx-admin-core/src/query/detail.rs
    - crates/sqlx-admin-core/tests/contract.rs

key-decisions:
  - "The CSRF cookie value is two UUIDv4 drawings - randomness from an existing dependency."
  - "Verification uses Hmac::verify_slice (constant time); every failure is AdminError::CsrfInvalid."
  - "The Set-Cookie is attached in handle() around dispatch, so every HTML response keeps the pair consistent."

patterns-established:
  - "One CsrfContext per request threads token + cookie through all page builders."

requirements-completed: [SEC-01]

coverage:
  - id: D1
    description: "Every HTML page carries a signed meta token matching its HttpOnly SameSite=Strict cookie"
    requirement: SEC-01
    verification:
      - kind: integration
        ref: "crates/sqlx-admin-core/tests/contract.rs#html_pages_carry_a_csrf_token_and_its_cookie"
        status: pass
    human_judgment: false
  - id: D2
    description: "Verification is constant-time and every mismatch is the typed 403"
    requirement: SEC-01
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/csrf.rs#every_mismatch_is_csrf_invalid"
        status: pass
    human_judgment: false

duration: 25 min
completed: 2026-12-21
status: complete
---

# Phase 4 Plan 1: CSRF Foundation Summary

**A double-submit CSRF pair on every page - HMAC-SHA256 meta token matched against an HttpOnly SameSite=Strict cookie, verified in constant time**

## Performance

- **Duration:** 25 min
- **Started:** 2026-12-21T13:10:00Z
- **Completed:** 2026-12-21T13:35:00Z
- **Tasks:** 2
- **Files modified:** 12

## Accomplishments

- `CsrfContext::from_request` reuses an existing cookie or issues a fresh 256-bit value, and always derives the signed token from it.
- `handle` now wraps `dispatch`: every HTML response carries the matching `Set-Cookie`, including error pages.
- `verify` compares with `Hmac::verify_slice`; absent, malformed and mismatched tokens are all `AdminError::CsrfInvalid`.
- Every page struct gained `csrf_token`, rendered as `<meta name="csrf-token">`.

## Task Commits

1. **Tasks 1-2: token lifecycle and verification** - `2d111e1` (feat)

**Plan metadata:** this SUMMARY commit (docs).

## Files Created/Modified

- `src/csrf.rs` - context, signing, constant-time verify, tests
- `src/config.rs` - `csrf_secret` builder/accessor with a per-process default
- `src/panel.rs` - handle/dispatch split and cookie attachment
- `src/ui/templates.rs`, `templates/layout.html`, `src/query/{list,detail}.rs` - token threading
- `tests/contract.rs` - meta/cookie round-trip

## Decisions Made

- Randomness reuses `uuid` v4 instead of adding `rand`/`getrandom` directly.
- The cookie is set on every fresh-browser HTML response, not only on mutations.

## Deviations from Plan

- `authorize_mutation` was not added as dead code: the gate is wired in 04-03 where write routes exist.

## Issues Encountered

- Clippy forced `ListRequest` grouping (too many arguments), the `if let` form, and a non-slicing truncation in the test.

## Next Phase Readiness

- 04-02 builds the form model on these pages; 04-03 verifies mutations with this token pair.

---
*Phase: 04-crud-write-paths*
*Completed: 2026-12-21*
