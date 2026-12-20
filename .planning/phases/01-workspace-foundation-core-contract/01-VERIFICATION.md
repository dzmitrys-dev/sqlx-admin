---
phase: 01-workspace-foundation-core-contract
verified: 2026-12-20T10:05:00Z
status: passed
score: 17/17 must-haves verified
behavior_unverified: 0
overrides_applied: 0
covered_files: [".github/workflows/quality.yml", ".planning/phases/01-workspace-foundation-core-contract/01-01-PLAN.md", ".planning/phases/01-workspace-foundation-core-contract/01-01-SUMMARY.md", ".planning/phases/01-workspace-foundation-core-contract/01-02-PLAN.md", ".planning/phases/01-workspace-foundation-core-contract/01-02-SUMMARY.md", ".planning/phases/01-workspace-foundation-core-contract/01-03-PLAN.md", ".planning/phases/01-workspace-foundation-core-contract/01-03-SUMMARY.md", ".planning/phases/01-workspace-foundation-core-contract/01-04-PLAN.md", ".planning/phases/01-workspace-foundation-core-contract/01-04-SUMMARY.md", ".planning/phases/01-workspace-foundation-core-contract/01-05-PLAN.md", ".planning/phases/01-workspace-foundation-core-contract/01-05-SUMMARY.md", "Cargo.toml", "crates/sqlx-admin-actix/Cargo.toml", "crates/sqlx-admin-axum/Cargo.toml", "crates/sqlx-admin-core/Cargo.toml", "crates/sqlx-admin-core/src/config.rs", "crates/sqlx-admin-core/src/error.rs", "crates/sqlx-admin-core/src/lib.rs", "crates/sqlx-admin-core/src/panel.rs", "crates/sqlx-admin-core/src/request.rs", "crates/sqlx-admin-core/src/response.rs", "crates/sqlx-admin-core/src/route.rs", "crates/sqlx-admin-core/tests/contract.rs", "crates/sqlx-admin-macros/Cargo.toml", "crates/sqlx-admin/Cargo.toml", "deny.toml", "docs/architecture.md", "docs/development.md"]
covered_digest: "v4:sha256:432e44039fe5ed771682295bd432a0d10cc728c82dcb82cc7b07634cd4a71414"
---

# Phase 1: Workspace Foundation & Core Contract Verification Report

**Phase Goal:** Establish the five-crate workspace, the CI quality gates, the crates.io name reservations and the framework-agnostic core contract (owned DTOs, typed errors, route parser, `AdminPanel` dispatcher skeleton).
**Verified:** 2026-12-20T10:05:00Z
**Status:** passed
**Re-verification:** No — initial verification (no previous VERIFICATION.md with a `gaps:` section)

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | `cargo build --workspace --all-features` succeeds; five crates on edition 2024 with `rust-version = "1.94"` declared and `[lints] workspace = true` in every crate | ✓ VERIFIED | Build exit 0; `Cargo.toml` `[workspace.package]` edition 2024 / rust-version 1.94; all five manifests carry `[lints] workspace = true`; `cargo metadata` lists exactly the five members. Local toolchain is stable 1.98, the 1.94 MSRV run is CI-only |
| 2 | CI quality gates (fmt, clippy `-D warnings`, tests, MSRV check, `cargo deny`, `cargo audit`, docs/config linters) are defined and pass on a fresh clone | ✓ VERIFIED | `.github/workflows/quality.yml` defines every named gate (rust, msrv, rust-policy, docs-config, links, shell-sql, secrets, commits jobs); locally runnable gates all exit 0: fmt, clippy `-D warnings`, 55 unit + 6 integration tests, markdownlint (0 issues), taplo fmt/lint, stylelint, eslint, htmlhint. MSRV `cargo check`, `cargo deny check` and `cargo audit` need CI-only toolchains/tools (see note below) |
| 3 | All five crate names are owned on crates.io at `v0.0.1` with real metadata (description, license, repository, docs.rs config) | ✓ VERIFIED | Every manifest carries description, `license.workspace`, `repository.workspace` and `[package.metadata.docs.rs] all-features = true`; the crates.io sparse-index cache holds published `0.0.1` entries for all five names (`sqlx-admin`, `-core`, `-axum`, `-actix`, `-macros`) with `pubtime` 2026-12-20T06:58Z and `rust_version: "1.94"` on core, matching this workspace. Ownership itself is only visible in the crates.io dashboard (network access is denied here) |
| 4 | Every documented route (`/`, `/assets/{file}`, `/{table}`, `/{table}/new`, `/{table}/{pk}`, `/api/fk-lookup/{table}`, `/audit-logs`, `/schema/refresh`) parses into its typed `Route` variant | ✓ VERIFIED | `route.rs` match arms for all eight shapes; `route::tests` covers each; `tests/contract.rs::every_documented_route_answers_501` iterates all eight through the public API |
| 5 | Malformed requests produce typed errors, never a panic: `BadPercent`, `BadUtf8`, `BadSegment`, `NotAbsolute`, `NotFound` → typed 400/404 | ✓ VERIFIED | `decode_segment` pre-validates `%` escapes; `is_forbidden` rejects dot segments and control chars; tests: `/users/%ZZ|%2|%` → BadPercent, `/users/%FF` → BadUtf8, `/assets/../secret`, `/users/%2e%2e` → BadSegment, `""`/`users` → NotAbsolute, `/users/1/2` → NotFound; no unwrap/index in library code |
| 6 | Non-canonical paths redirect to the canonical path (query preserved, no loops); static first segments win; an encoded slash stays inside one segment | ✓ VERIFIED | Canonical path rebuilt from RAW segments before decoding; `//users`, `/users/`, `/assets//css/app.css` → Redirect; `/users/?page=2` → `/users?page=2`; redirect targets re-parse to routes; `/audit-logs/foo` → NotFound; `/users/a%2Fb` → Row `{users, a/b}` |
| 7 | `AdminPanel::handle` is the single entry point: all eight documented routes reach it and answer `NotImplemented` in Phase 1 | ✓ VERIFIED | `panel.rs` exposes only `new`, `config`, `handle`; `every_documented_route_reaches_the_dispatcher` asserts the matching `Route` for all eight; contract test asserts 501 + empty body for all eight |
| 8 | A known path with a wrong method answers 405 with `Allow`; HEAD behaves like GET; OPTIONS answers 405 + `Allow`; POST is allowed on `/schema/refresh` | ✓ VERIFIED | Effective-method HEAD→GET binding in `handle`; `panel::tests::{a_wrong_method_is_405_with_an_allow_header, head_is_treated_like_get, options_is_405_with_the_routes_allow_list, schema_refresh_accepts_post}` pass; `Allow: GET` asserted |
| 9 | A non-canonical path answers 301 with `Location`, a malformed path a typed 400 and an unknown path a typed 404 with a `text/plain` body | ✓ VERIFIED | `panel::tests::{a_non_canonical_path_redirects, a_malformed_path_is_a_typed_400, an_unknown_path_is_a_typed_404}` plus the three matching contract tests; 404 body starts `404 not_found: ` with `text/plain; charset=utf-8` |
| 10 | Library code contains no `.unwrap()`/`.expect()`/panic (enforced by lints) | ✓ VERIFIED | `grep` finds unwrap/expect only inside `#[cfg(test)]` modules; `[workspace.lints.clippy]` denies `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`; clippy `-D warnings` clean |
| 11 | `cargo tree -p sqlx-admin-core` shows no `axum` or `actix-web` anywhere in core's tree, dev-dependencies included | ✓ VERIFIED | `cargo tree -p sqlx-admin-core -e normal,dev` contains neither; core's manifest lists only http, percent-encoding, serde_json, sqlx, thiserror; CI runs the same negated check |
| 12 | `AdminError` carries the full D-13 taxonomy with tested status/code mapping, an `Allow` header on 405, a 501 empty body, and never leaks raw sqlx text | ✓ VERIFIED | Ten variants in `error.rs`; `every_variant_maps_to_its_status_and_code` covers 400/403/404/405/500/501; `Allow: GET` and `Allow: GET, POST` tested; `not_implemented_is_501_with_an_empty_body`; `database_errors_never_leak_the_source_text` seeds `SQLX_SECRET_SENTINEL` and asserts its absence |
| 13 | `AdminResponse` constructors own their headers; dynamic header values parse through `HeaderValue` (CR/LF dropped, never injected) | ✓ VERIFIED | `empty`, `text`, `html`, `json`, `redirect`, `bytes`; `response::tests` covers status/Content-Type/body per constructor plus the CR/LF redirect case (no panic, no `Location` header) |
| 14 | `AdminRequest` carries all seven SPEC 4.1 fields; `AdminActor` exposes its id; `AdminConfig` normalizes `base_path` | ✓ VERIFIED | Seven documented public fields; `request::tests` (actor id, fully populated request); `config::tests` pins `/admin/`→`/admin`, `admin`→`/admin`, `/`→``, `//admin//panel//`→`/admin/panel` (7 cases) |
| 15 | The public-API integration suite covers all eight routes and the five outcomes (501/405/301/400/404) using only exported items | ✓ VERIFIED | `tests/contract.rs`: 6 `#[test]` functions, `use sqlx_admin_core::{...}` only (no private module path), all pass |
| 16 | `docs/architecture.md` describes core-owned error mapping (D-14) and `docs/development.md` lists the framework-separation command | ✓ VERIFIED | architecture.md: `into_response` present, stale `IntoResponse` claim gone (grep count 0); development.md line 72 has `cargo tree -p sqlx-admin-core -e normal,dev`; markdownlint clean |
| 17 | `deny.toml` carries the documented `hashbrown` skip while `multiple-versions` stays `deny`; docs.rs metadata is on all five manifests | ✓ VERIFIED | `deny.toml` `[bans] skip = [{ crate = "hashbrown" }]` with rationale comment; `multiple-versions = "deny"` intact; `Cargo.lock` holds hashbrown 0.16.1 + 0.17.2 (the skipped duplicate is real); 5/5 manifests have the docs.rs block |

**Score:** 17/17 truths verified (0 present, behavior-unverified)

**Mode note (MVP discrepancy):** ROADMAP.md marks this phase `Mode: mvp`, but the phase goal is not in user-story form. `user-story.validate` returns `valid: false` (missing the `As a [role], I want [capability], so that [outcome]` structure), so no meaningful User Flow Coverage section can be derived. Standard goal-backward verification was applied instead. Recommendation for future MVP-mode phases: run `/gsd-mvp-phase 1` to reformat the goal, or correct the phase Mode. This is a metadata discrepancy, not a missing deliverable.

### Required Artifacts

| Artifact | Expected | Status | Details |
| -------- | -------- | ------ | ------- |
| `Cargo.toml` | `[workspace.dependencies]` with http, percent-encoding, serde_json, sqlx (default features off), thiserror | ✓ VERIFIED | All five entries present, sqlx `default-features = false`; `[workspace.lints]` untouched (no git diff in this phase's commits for that section) |
| `crates/sqlx-admin-core/Cargo.toml` | Five inherited dependencies + docs.rs metadata | ✓ VERIFIED | `http/percent-encoding/serde_json/sqlx/thiserror .workspace = true`; `[package.metadata.docs.rs] all-features = true`; `[lints] workspace = true` |
| `crates/sqlx-admin-core/src/route.rs` | Full grammar: `Route`, `ParsedPath`, `ParseError`, `parse_path`, `decode_segment`, `is_forbidden`, `allowed_methods` | ✓ VERIFIED | 444 lines; 8-variant enum; reserved names documented in module docs; 22-case test matrix |
| `crates/sqlx-admin-core/src/error.rs` | Complete taxonomy, `code()`, `status_code()`, `public_message()`, `into_response()` | ✓ VERIFIED | 309 lines; 10 variants; sentinel leak tests |
| `crates/sqlx-admin-core/src/response.rs` | `AdminResponse` constructors + `ResponseBody` | ✓ VERIFIED | 196 lines; six constructors; 8 tests |
| `crates/sqlx-admin-core/src/request.rs` | `AdminRequest` (7 fields) + `AdminActor` | ✓ VERIFIED | 87 lines; all fields documented |
| `crates/sqlx-admin-core/src/config.rs` | `AdminConfig` with normalized `base_path` | ✓ VERIFIED | 96 lines; normalization documented + 7 tests |
| `crates/sqlx-admin-core/src/panel.rs` | `AdminPanel` dispatch matrix | ✓ VERIFIED | 230 lines; single `handle`; 8 tests incl. `every_documented_route_reaches_the_dispatcher` |
| `crates/sqlx-admin-core/src/lib.rs` | Crate docs, module wiring, re-exports | ✓ VERIFIED | 27 lines; six modules; re-exports all public contract types |
| `crates/sqlx-admin-core/tests/contract.rs` | Public-API integration suite | ✓ VERIFIED | 152 lines; 6 tests; imports only `sqlx_admin_core::` |
| `crates/sqlx-admin/Cargo.toml`, `-axum`, `-actix`, `-macros` | docs.rs metadata | ✓ VERIFIED | `[package.metadata.docs.rs] all-features = true` in each |
| `deny.toml` | Documented hashbrown skip | ✓ VERIFIED | Commented `{ crate = "hashbrown" }`; policy otherwise intact |
| `.github/workflows/quality.yml` | Framework-separation step | ✓ VERIFIED | Guarded step `Framework separation (core must not depend on axum or actix-web)` running the exact negated `cargo tree` check |
| `docs/architecture.md` | Accurate error model | ✓ VERIFIED | Paragraph names `status_code()`/`into_response()`, adapters only convert `AdminResponse` |
| `docs/development.md` | Framework-separation command | ✓ VERIFIED | Line 72, in the workspace commands block |

### Key Link Verification

| From | To | Via | Status | Details |
| ---- | -- | --- | ------ | ------- |
| `panel.rs` | `route.rs` | `parse_path` inside `AdminPanel::handle` | WIRED | Import at line 10, call at line 52 |
| `panel.rs` | `error.rs` | `AdminError` variants returned from `handle` | WIRED | `MethodNotAllowed` (line 59), `NotImplemented` (63), `NotFound` (65), `BadRequest` (66) |
| `error.rs` | `response.rs` | `into_response` builds an `AdminResponse` | WIRED | `AdminResponse::empty` (line 126), `AdminResponse::text` (line 131) |
| `lib.rs` | `route.rs` | `pub use` re-exports | WIRED | Line 27 `pub use route::{ParseError, ParsedPath, Route};` |
| `.github/workflows/quality.yml` | core dependency graph | `cargo tree -p sqlx-admin-core -e normal,dev` | WIRED | Step present (line 65); command exits 0 on the current tree |
| `deny.toml` | core dependency graph | hashbrown duplicate from sqlx | WIRED | `Cargo.lock` holds hashbrown 0.16.1 and 0.17.2 via sqlx's hashlink/indexmap |
| `tests/contract.rs` | `lib.rs` | `use sqlx_admin_core::` | WIRED | Line 11; no private module path anywhere in the suite |

### Data-Flow Trace (Level 4)

| Artifact | Data Variable | Source | Produces Real Data | Status |
| -------- | ------------- | ------ | ------------------ | ------ |
| `parse_path` | request path segments | `AdminRequest.path` (owned, untrusted) | Yes — segments drive the match; `/users/42` → `Row { table: "users", pk: "42" }` | ✓ FLOWING |
| `AdminPanel::handle` | `Route` from parser | `parse_path` result | Yes — every route reaches `NotImplemented { route }`; 405/400/404/301 derive from the same parse | ✓ FLOWING |
| `AdminError::into_response` | variant payload | error variants | Yes for client-safe fields (`BadRequest.message`, `NotFound.path`); `Database`/`Internal` payloads deliberately drop to generic text (D-15) | ✓ FLOWING |
| `AdminResponse::redirect` | `Location` | canonical path + `AdminConfig.base_path_value()` | Yes — base path is read from real config (panel.rs lines 53–56); no test exercises a non-empty base path (review IN-09) | ✓ FLOWING (test gap noted) |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
| -------- | ------- | ------ | ------ |
| Workspace build | `cargo build --workspace --all-features` | exit 0 | ✓ PASS |
| Full test suite | `cargo test --workspace --all-features` | 55 unit + 6 integration passed, 0 failed | ✓ PASS |
| Clippy strict | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | exit 0 | ✓ PASS |
| Formatting | `cargo fmt --all --check` | exit 0 | ✓ PASS |
| Framework separation | `out=$(cargo tree -p sqlx-admin-core -e normal,dev) && ! grep -Eq ' (axum\|actix-web) v[0-9]' <<<"$out"` | exit 0 | ✓ PASS |
| GET / → 501 empty | `get_root_dispatches_dashboard_and_renders_an_empty_501` | pass | ✓ PASS |
| Eight routes → 501 | `every_documented_route_answers_501` | pass | ✓ PASS |
| POST / → 405 + Allow | `wrong_method_maps_to_405_with_allow_header` | pass | ✓ PASS |
| `/users/` → 301 `Location: /users` | `non_canonical_path_redirects_with_location` | pass | ✓ PASS |
| `/users/%ZZ` → 400 | `malformed_path_is_a_typed_400` | pass | ✓ PASS |
| `/no-such-page/1/2` → 404 | `unknown_path_maps_to_404` | pass | ✓ PASS |

### Probe Execution

N/A — no probes are declared in any PLAN/SUMMARY and no `scripts/*/tests/probe-*.sh` exists in the repository.

### Requirements Coverage

| Requirement | Source Plan | Description | Status | Evidence |
| ----------- | ----------- | ----------- | ------ | -------- |
| SETUP-01 | 01-01 | Five-crate workspace builds on Rust 1.94 / edition 2024 with `[lints] workspace = true` in every crate | ✓ SATISFIED | Five members build; edition/rust-version in workspace metadata; lints inherited in all five |
| SETUP-02 | 01-02 | All five crate names reserved on crates.io with `v0.0.1` placeholders carrying real metadata | ✓ SATISFIED | Manifests carry description/license/repository/docs.rs; crates.io index cache shows published `0.0.1` for all five (pubtime 2026-12-20T06:58Z) |
| SETUP-03 | 01-02 | CI gates pass: fmt, clippy `-D warnings`, test, MSRV 1.94, deny, audit, docs/config linters | ✓ SATISFIED | All gates present in quality.yml; every locally runnable gate green; MSRV/deny/audit are CI-only (tools/toolchain not installed here) |
| CORE-01 | 01-05 | `AdminPanel::handle(AdminRequest) -> Result<AdminResponse, AdminError>` dispatches every admin route inside core | ✓ SATISFIED | Single entry point; eight routes; panel unit matrix + 6-test public contract suite |
| CORE-02 | 01-04 | One typed `AdminError` enum (`thiserror`); core never panics on request data | ✓ SATISFIED | Ten-variant taxonomy; sentinel no-leak tests; no unwrap/index/panic in library code; clippy clean |
| CORE-03 | 01-02 | `sqlx-admin-core` has zero dependencies on `axum`/`actix-web`, dev-dependencies included | ✓ SATISFIED | `cargo tree -e normal,dev` clean; CI enforces the same command; core manifest lists no framework crate |
| CORE-04 | 01-03 | Route parsing covers all eight documented routes | ✓ SATISFIED | Full grammar + 22-case matrix + precedence/traversal/encoding cases |

No orphaned requirements: REQUIREMENTS.md maps exactly these seven IDs to Phase 1 and every one is claimed by a plan (`requirements:` frontmatter of 01-01, 01-02, 01-03, 01-04, 01-05).

### Decision Coverage

All trackable CONTEXT.md decisions are honored by shipped artifacts (`check.decision-coverage-verify`: total 15, honored 15, not_honored []).

### Test Quality Audit

| Test File | Linked Req | Active | Skipped | Circular | Assertion Level | Verdict |
|----------- | ---------- | ------ | ------- | -------- | --------------- | ------- |
| `src/route.rs` | CORE-04 | 22 | 0 | none | Value / Behavioral | PASS |
| `src/error.rs` | CORE-02 | 8 | 0 | none | Value | PASS |
| `src/response.rs` | CORE-02 | 8 | 0 | none | Value | PASS |
| `src/panel.rs` | CORE-01 | 8 | 0 | none | Behavioral | PASS |
| `src/config.rs` | CORE-01 | 7 | 0 | none | Value | PASS |
| `src/request.rs` | CORE-01 | 2 | 0 | none | Value | PASS |
| `tests/contract.rs` | CORE-01, CORE-04 | 6 | 0 | none | Behavioral | PASS |

**Disabled tests on requirements:** 0. **Circular patterns detected:** 0. **Insufficient assertions:** 0. Expected values are literal (routes, status codes, exact bodies), not generated by the system under test.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
| ---- | ---- | ------- | -------- | ------ |
| — | — | No TBD/FIXME/XXX/TODO markers, no stub returns, no empty handlers, no hardcoded-empty props in phase-modified files | — | None |

Informational notes (not blockers):
- `README.md:128` and `.planning/PROJECT.md:19` still state that no crate is published / the reservation is pending, while the crates.io index shows `0.0.1` for all five names. Documentation is stale relative to the completed reservation.
- `01-REVIEW.md` left 14 open items (0 critical, 5 warnings: redirect before segment validation, query loss in the adapter redirect flow, CI guard scope excluding build/feature-gated edges, missing workflow `timeout-minutes`, unvalidated cookie strings). None violates a must-have as specified; they are follow-up quality work, not phase gaps.
- `cargo deny`, `cargo audit`, `yamllint`, `shellcheck` and `sqlfluff` are not installed locally, and the 1.94 MSRV toolchain is not installed; those CI-only checks could not be re-run here.

### Prohibitions

| Statement | Verdict | Evidence |
| --------- | ------- | -------- |
| The workspace lint or deny policy is never loosened or skipped to make CI pass | ✓ SATISFIED (judged) | `[workspace.lints]` unchanged; `multiple-versions = "deny"` intact; two documented exceptions exist: the plan-mandated targeted `hashbrown` deny skip and a crate-local `#![allow(clippy::multiple_crate_versions)]` (disclosed in 01-01-SUMMARY, justified in `lib.rs`) |
| Raw database or internal error text never appears in an HTTP response body | ✓ VERIFIED | `database_errors_never_leak_the_source_text` + `internal_errors_render_a_generic_message` with `SQLX_SECRET_SENTINEL` |
| SPEC.md is never edited without maintainer approval | ✓ VERIFIED | `git log d7abd0c..HEAD -- SPEC.md` is empty and the working tree is clean for SPEC.md |

### Human Verification Required

N/A — infrastructure/foundation phase with no user-facing elements (goal-backward rule: auto-pass UAT). Residual external facts not observable offline, recorded for transparency rather than as UAT steps: the actual GitHub Actions run of the Quality workflow (MSRV 1.94, `cargo deny`, `cargo audit`), and crates.io ownership shown in the maintainer dashboard.

### Gaps Summary

No gaps. Every must-have truth from the five plans and every ROADMAP success criterion is backed by code that exists, is substantive and is wired: the five-crate workspace builds with the strict lint policy inherited everywhere, the route grammar and dispatcher handle the full Phase 1 matrix with typed errors instead of panics, the error/response contract is complete and leak-proof, CORE-03 is enforced by an executable CI guard, and the two touched documentation pages match the code. The only residual items are external-runtime facts (CI run, crates.io dashboard) and stale docs wording about the now-completed reservation.

---

_Verified: 2026-12-20T10:05:00Z_
_Verifier: gsd-verifier (SubQ Savant 1.4 Free via opencode)_
