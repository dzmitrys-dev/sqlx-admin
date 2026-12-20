# Phase 1: Workspace Foundation & Core Contract - Research

**Researched:** 2026-12-20
**Domain:** Rust five-crate Cargo workspace + framework-agnostic HTTP core contract (owned DTOs, typed errors, route parser, dispatcher)
**Confidence:** HIGH - the proposed core contract was compiled and tested (21 tests) against the exact workspace lint policy in a throwaway probe; every workspace/CI claim was checked against the real files and crates.io.

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions
- **D-01:** `Route` is a pure enum describing the path only; `Route::Row { table: String, pk: String }` keeps `pk` as a single `String` for now. In Phase 4 it becomes a `PrimaryKey` type (`Vec<String>` + tuple codec) without breaking the enum shape.
- **D-02:** Paths are normalized (trailing slash, empty segments) and a non-canonical path answers `301` redirect to the canonical URL; each segment is percent-decoded before matching. Malformed percent-encoding (`%ZZ`, `%2`) is a typed `AdminError::BadRequest` (400), never a panic.
- **D-03:** HTTP method is not part of `Route`. `AdminPanel::handle` matches `(method, route)` and answers `405 Method Not Allowed` with an `Allow` header when the path is known but the method is not.
- **D-04:** `AdminRequest.query_string` stays a raw string in this phase; typed parsing (`page`, `per_page`, `sort`, `dir`, `q`, `filter[...]`) belongs to the Phase 3 query engine.
- **D-05:** `/assets/{file}` is a nested path: `Route::Asset { path: Vec<String> }` captures everything after `/assets/`, matching rust-embed's nested path model.
- **D-06:** Static routes always win: matching order is static paths (`/assets`, `/api/fk-lookup`, `/audit-logs`, `/schema/refresh`, `/`) → `/{table}/new` → `/{table}/{pk}` → `/{table}`. Reserved names are documented and tested as unavailable table names.
- **D-07:** `{table}` accepts any non-empty decoded segment in Phase 1; validation against the `SchemaGraph` allowlist stays in Phase 3 (CORE-04 is parsing only).
- **D-08:** `AdminPanel::handle` returns `AdminError::NotImplemented { route }` → `501` with an empty body for routes whose real handlers arrive in later phases; every one of the eight routes is exercised by tests under CORE-01.
- **D-09:** `AdminPanel` is a minimal skeleton: `AdminPanel { config: AdminConfig }` plus `handle()`. `PgPool` and `SchemaGraph` are added in Phase 3 with the first SQL handlers.
- **D-10:** Adapters strip the mount base path and pass an already-relative path in `AdminRequest.path`; `base_path` lives in `AdminConfig` and is rendered into links/templates by core.
- **D-11:** `AdminResponse` carries a typed body enum `ResponseBody { Empty, Html(String), Json(serde_json::Value), Bytes(Vec<u8>) }` with constructors (`html`, `json`, `redirect`, `bytes`) that set `Content-Type` themselves. — **Reversibility:** costly — it is the public contract every adapter and handler matches on; changing it later touches both adapter crates and all handlers.
- **D-12:** `AdminRequest`/`AdminResponse` use the `http` crate (`http::Method`, `http::StatusCode`, `http::HeaderMap`). CORE-03 forbids `axum`/`actix-web`, not `http`; adapters translate trivially. — **Reversibility:** costly — swapping to hand-rolled types would touch every DTO, adapter and test.
- **D-13:** The full `AdminError` taxonomy exists from Phase 1 (including `Database(#[from] sqlx::Error)`, `CsrfInvalid`, `ReadOnly`, `MaskedColumn`, `Forbidden`, `BadRequest`, `NotFound`, `MethodNotAllowed { allowed }`, `NotImplemented { route }`, `Internal`), even where variants are only exercised in later phases.
- **D-14:** Error→HTTP mapping and body rendering live in core: `AdminError::status_code()` and `AdminError::into_response(self) -> AdminResponse`. Adapters only convert `AdminResponse` into their framework type. — **Reversibility:** costly — it is the split that keeps adapters thin; moving it later would duplicate rendering across both adapter crates.
- **D-15:** Error bodies in Phase 1 are `text/plain` (code + message, e.g. `404 not_found: no route matches /nope`); the Askama error page arrives with the UI in Phase 3. Raw `sqlx::Error` text is not written into the body.

### the agent's Discretion
- CI pipeline structure: extending the existing `quality.yml` vs a separate Rust workflow, job layout, caching, and when the PostgreSQL service container appears (no DB tests exist in Phase 1).
- Internal crate version strategy (workspace `0.0.0` during development vs pre-bumped versions) and dependency ordering inside the workspace.
- Contents of the `v0.0.1` placeholder crates (empty `lib.rs`, README, metadata) and the exact `cargo publish` hand-off to the maintainer, whose token is required.
- Test organization for the shared route/error/dispatcher suites and fixture naming.

### Deferred Ideas (OUT OF SCOPE)
None — discussion stayed within phase scope.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| SETUP-01 | Five-crate workspace builds on Rust 1.94 / edition 2024 with `[lints] workspace = true` in every crate | Workspace already scaffolded (`crates/*`); baseline `cargo build/fmt/clippy/test` green; every crate inherits the root lint policy. Only core dependencies are missing. |
| SETUP-02 | All five names reserved on crates.io at `v0.0.1` with real metadata | All five crates exist on crates.io at `0.0.1` (verified via API). Remaining gap: `[package.metadata.docs.rs]` for the next publish (crates.io metadata is immutable). |
| SETUP-03 | CI gates pass: fmt, clippy `-D warnings`, test, MSRV 1.94, cargo deny, cargo audit, docs/config linters | `quality.yml` already runs every gate behind a "crates exist" guard. Blocking finding: `cargo deny check` fails on duplicate `hashbrown` once sqlx is a dependency - a `skip` entry is required. Local docs/config linters (markdownlint, taplo, typos) are green today. |
| CORE-01 | `AdminPanel::handle(AdminRequest) -> Result<AdminResponse, AdminError>` dispatches every admin route in core | Dispatcher skeleton validated in the probe: all 8 routes reach `NotImplemented`, wrong method → 405 with `Allow`, non-canonical path → 301. |
| CORE-02 | One typed `AdminError` enum (`thiserror`); core never panics on request data | Full taxonomy compiled under `unwrap_used`/`expect_used`/`panic` deny lints; status mapping and safe bodies tested (no sqlx text leak). |
| CORE-03 | `sqlx-admin-core` has zero `axum`/`actix-web` dependencies (dev-dependencies included) | `http`, `thiserror`, `percent-encoding`, `serde_json` and `sqlx` (no default features) pull neither framework (probe `cargo tree`). A CI `cargo tree` gate is recommended so this cannot regress. |
| CORE-04 | Route parsing covers `/`, `/assets/{file}`, `/{table}`, `/{table}/new`, `/{table}/{pk}`, `/api/fk-lookup/{table}`, `/audit-logs`, `/schema/refresh` | 10-case parser matrix validated: static precedence, reserved names, nested assets, encoded slash, dot segments, malformed `%` escapes, UTF-8 errors, redirects. |
</phase_requirements>

## Summary

Phase 1 is half plumbing, half first code. The plumbing half is largely finished already: the five crates exist and all five names are owned on crates.io at `0.0.1` [VERIFIED: crates.io API], the virtual workspace declares the shared package metadata and the strict lint policy, and `quality.yml` already contains every Rust gate the requirement names (fmt, clippy `-D warnings`, tests, MSRV 1.94, cargo-deny, cargo-audit) plus the docs/config linters [VERIFIED: .github/workflows/quality.yml]. `cargo build --workspace --all-features`, `cargo fmt --all --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --all-features` and `RUSTDOCFLAGS=-D warnings cargo doc` all pass on the current tree [VERIFIED: local run].

The second half is the framework-agnostic core contract, and that is where the risk lives: every line must satisfy a deny-by-default lint policy (`unwrap_used`, `panic`, `indexing_slicing`, `arithmetic_side_effects`, `as_conversions`, `string_slice`, `variant_size_differences`, ...). To de-risk it, a reference skeleton of the whole contract - `Route` enum + parser, `AdminError` + status mapping + `into_response`, `AdminResponse`/`ResponseBody`, `AdminRequest`/`AdminActor`, `AdminConfig`/`AdminPanel::handle` - was written in a throwaway probe crate configured with the exact workspace lint policy. It compiles cleanly under `clippy --all-targets -- -D warnings` and its 21 tests pass [VERIFIED: local probe]. The recommended implementation shape below is therefore validated, not speculative.

Two findings change the plan materially. First, `percent_encoding::percent_decode_str` does **not** reject malformed escapes - `%ZZ` and `%2` pass through literally [VERIFIED: local probe] - so D-02's 400 requirement needs an explicit pre-validation pass over each segment before decoding. Second, `sqlx 0.9.1` itself pulls two `hashbrown` versions, so `cargo deny check` fails under the current `multiple-versions = "deny"` policy the moment sqlx is added; a documented `skip = [{ crate = "hashbrown" }]` makes it pass [VERIFIED: cargo-deny 0.22.3 run]. `cargo-audit` is clean for the same dependency set [VERIFIED: cargo-audit 0.23.0].

**Primary recommendation:** Implement core in this order - route parser (with `%` pre-validation) → error taxonomy + response constructors → request/response DTOs → config/panel/dispatcher - with `http 1`, `thiserror 2`, `percent-encoding 2`, `serde_json 1` and `sqlx 0.9` (`default-features = false`) as core dependencies; keep the adapters and umbrella as dependency-free stubs; fix `deny.toml`, add docs.rs metadata and a CI framework-separation check.

**Workspace state note:** `git status` shows one uncommitted deletion - `.planning/phases/01-workspace-foundation-core-contract/01-DISCUSS-CHECKPOINT.json` - left over from the discussion step. The executor should decide deliberately whether to commit or restore it, never sweep it into an unrelated commit.

**Recommended plan decomposition (discretion area):** four plans are a natural fit - (1) dependencies + workspace plumbing (`[workspace.dependencies]`, core `Cargo.toml`, `deny.toml` skip, docs.rs metadata), (2) route parser + tests, (3) error taxonomy + response constructors + tests, (4) DTOs + config + dispatcher + tests + CI framework-separation step + documentation sync.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Path normalization, percent-decoding, route matching | Core library | — | Must behave identically for both frameworks; pure logic with no framework types. |
| Request/response DTOs | Core library | Adapters (translate only) | One owned contract; adapters convert to/from native types. |
| Error taxonomy and HTTP mapping | Core library | Adapters (convert `AdminResponse` only) | D-14 keeps rendering in core so both adapters return identical status/bodies/headers. |
| Method dispatch (405 + `Allow`) | Core library | — | Routing policy, not framework routing. |
| Mount base-path stripping | Adapters | Core (renders `base_path` into links) | Only the adapter knows the framework's mount/prefix mechanics. |
| CSRF token generation/verification (later) | Core library | Adapters (cookie/header extraction) | Security logic must be shared; extraction is framework-specific. |
| Crate metadata, publishing, CI gates | Build/release tooling | CI | Nothing at runtime; handled by manifests and `quality.yml`. |

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `http` | 1.6.0 | `Method`, `StatusCode`, `HeaderMap`, `HeaderValue` for the DTOs | The protocol-types crate used by Axum/Tower; CORE-03 forbids frameworks, not `http`. [VERIFIED: docs.rs/http + crates.io] |
| `thiserror` | 2.0.21 | `AdminError` derive with `#[error]`/`#[from]` | The de-facto typed-error derive; SPEC §3 names it. [VERIFIED: docs.rs/thiserror + crates.io] |
| `percent-encoding` | 2.3.2 | Segment decoding | Servo's URL-crate decoder; MSRV 1.51. [VERIFIED: docs.rs/percent-encoding + crates.io] |
| `serde_json` | 1.0.157 | `ResponseBody::Json(serde_json::Value)` | D-11 fixes the JSON body as a `Value`. [VERIFIED: docs.rs/serde_json + crates.io] |
| `sqlx` | 0.9.1 | `AdminError::Database(#[from] sqlx::Error)` (D-13) | Declared MSRV 1.94.0 - the exact workspace MSRV. Phase 1 uses `default-features = false`. [VERIFIED: crates.io API + docs.rs]

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| `serde` [ASSUMED] | 1.0.230 | Derives for future form/query types | Phase 3+ (not needed in Phase 1; `serde_json` already depends on it). |
| `tracing` [ASSUMED] | 0.1.45 | Log `Database`/`Internal` source errors | When error logging is added - keep raw sqlx text out of responses (D-15), log it instead. |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Hand-written segment matcher | `regex` or `matchit` | Extra dependency, no benefit: the grammar is 8 fixed shapes and `matchit` hides the precedence rules D-06 requires. Hand-written slice matching was validated under the lint policy. |
| `percent-encoding` | Hand-rolled decoder | The crate is battle-tested; only the malformed-escape validation is ours (the crate silently passes `%ZZ` through). |
| `cookie` crate for cookies | `Vec<(String, String)>` + raw `Set-Cookie` strings | `actix-web`'s default `cookies` feature pulls `cookie 0.16`; core on `cookie 0.18` would add a duplicate version and trip `cargo deny`. Parse pairs in core instead. |
| `bytes::Bytes` for bodies | `Vec<u8>` | Owned DTO with no extra dependency; adapters can convert cheaply. |

**Installation (workspace dependencies):**

```toml
[workspace.dependencies]
http = "1"
thiserror = "2"
percent-encoding = "2"
serde_json = "1"
sqlx = { version = "0.9", default-features = false }
```

```bash
cargo add --package sqlx-admin-core http thiserror percent-encoding serde_json
cargo add --package sqlx-admin-core sqlx --no-default-features
```

**Version verification performed this session** (all from crates.io API + docs.rs):

```text
http 1.6.0 (MSRV 1.57) | thiserror 2.0.21 (1.77) | percent-encoding 2.3.2 (1.51)
serde 1.0.230 (1.71)   | serde_json 1.0.157 (1.71) | sqlx 0.9.1 (rust_version 1.94.0)
axum 0.8.9 (1.80)      | actix-web 4.24.2 (1.89)    | tower 0.5.3 | tracing 0.1.45
```

Every dependency's declared `rust-version` is at or below the workspace MSRV 1.94, so the MSRV job cannot fail because of these crates [VERIFIED: crates.io API `rust_version` fields].

## Package Legitimacy Audit

Run with `gsd-tools query package-legitimacy check --ecosystem crates <packages>`; all verdicts were `OK`, so all package names are `[VERIFIED]` alongside the docs.rs confirmation above.

| Package | Registry | Age | Downloads | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| `http` | crates.io | ~12 yrs (2014) | 32.8M/wk | github.com/hyperium/http | OK | Approved |
| `thiserror` | crates.io | ~7 yrs (2019) | 53.1M/wk | github.com/dtolnay/thiserror | OK | Approved |
| `percent-encoding` | crates.io | ~9.5 yrs (2017) | 28.8M/wk | github.com/servo/rust-url | OK | Approved |
| `serde` | crates.io | ~12 yrs (2014) | 42.8M/wk | github.com/serde-rs/serde | OK | Approved |
| `serde_json` | crates.io | ~11 yrs (2015) | 43.2M/wk | github.com/serde-rs/json | OK | Approved |
| `sqlx` | crates.io | ~7.5 yrs (2019) | 5.75M/wk | github.com/launchbadge/sqlx | OK | Approved |
| `axum` (Phase 2) | crates.io | ~5 yrs (2021) | 16.6M/wk | github.com/tokio-rs/axum | OK | Approved |
| `actix-web` (Phase 2) | crates.io | ~9 yrs (2017) | 1.16M/wk | github.com/actix/actix-web | OK | Approved |
| `tower` (Phase 2) | crates.io | ~10 yrs (2016) | 24.2M/wk | github.com/tower-rs/tower | OK | Approved |
| `tracing` | crates.io | ~9 yrs (2017) | 27.9M/wk | github.com/tokio-rs/tracing | OK | Approved |

**Packages removed due to `SLOP` verdict:** none
**Packages flagged as suspicious `SUS`:** none

## Architecture Patterns

### System Architecture Diagram

Data flow through the Phase 1 contract (adapters arrive in Phase 2, shown dashed):

```text
 Axum/Actix request (Phase 2)
        │
        ▼
 ┌──────────────────┐   strip base path, build owned DTO
 │ adapter          │ ─────────────────────────────┐
 └──────────────────┘                              │
                                                   ▼
                                     AdminRequest { method, path, query_string,
                                                    headers, cookies, body_bytes, actor }
                                                   │
                                                   ▼
                                     ┌────────────────────────────────────────┐
                                     │ AdminPanel::handle                     │
                                     │  Route::parse(path)                    │
                                     │   ├─ non-canonical ──> 301 + Location   │
                                     │   ├─ malformed %  ──> 400 BadRequest    │
                                     │   ├─ unknown path ──> 404 NotFound      │
                                     │   └─ Route                             │
                                     │  (method, route) check                 │
                                     │   ├─ method not allowed ─> 405 + Allow  │
                                     │   └─ recognized ────────> 501 (Phase 1) │
                                     └────────────────────────────────────────┘
                                                   │
                          Ok(AdminResponse) or Err(AdminError)
                                                   │
                                                   ▼
                                     AdminError::into_response()  (core, D-14)
                                                   │
                                                   ▼
                                     AdminResponse { status, headers,
                                                     cookies, body }
                                                   │
                                                   ▼
                                     adapter converts to native response
```

### Recommended Project Structure

```text
crates/sqlx-admin-core/src/
├── lib.rs          # crate docs, module wiring, re-exports
├── config.rs       # AdminConfig (base_path normalization)
├── error.rs        # AdminError, status_code(), code(), into_response()
├── panel.rs        # AdminPanel, handle(), (method, route) dispatch
├── request.rs      # AdminRequest, AdminActor
├── response.rs     # AdminResponse, ResponseBody + constructors
└── route.rs        # Route enum, ParsedPath, ParseError, parse_path()

crates/sqlx-admin-core/tests/
└── contract.rs     # integration test through the public API only
```

Unit tests stay inline in `#[cfg(test)] mod tests` next to each module (AGENTS.md: "Unit tests live next to the module; integration tests in `tests/`").

### Pattern 1: Route matching with slice patterns

**What:** canonicalize the raw path, decode segments, then match on `segments.as_slice()` with `[first, rest @ ..]` patterns.
**When to use:** the whole route parser - it is the only way to satisfy `indexing_slicing = "deny"` without `get()` chains.

```rust
// Validated: compiled with the workspace lint policy; 10 parser tests pass.
let route = match segments.as_slice() {
    [] => Route::Dashboard,
    [first, rest @ ..] => match first.as_str() {
        "assets" => {
            if rest.is_empty() {
                return Err(ParseError::NotFound);
            }
            Route::Asset { path: rest.to_vec() }
        }
        "api" => match rest {
            [fk, table] if fk == "fk-lookup" => Route::FkLookup { table: table.clone() },
            _ => return Err(ParseError::NotFound),
        },
        "audit-logs" => {
            if rest.is_empty() {
                Route::AuditLogs
            } else {
                return Err(ParseError::NotFound);
            }
        }
        "schema" => match rest {
            [refresh] if refresh == "refresh" => Route::SchemaRefresh,
            _ => return Err(ParseError::NotFound),
        },
        table => match rest {
            [] => Route::List { table: table.to_owned() },
            [new] if new == "new" => Route::New { table: table.to_owned() },
            [pk] => Route::Row { table: table.to_owned(), pk: pk.clone() },
            _ => return Err(ParseError::NotFound),
        },
    },
};
```

### Pattern 2: Error taxonomy owns the HTTP mapping

**What:** one enum, `status_code()` + `code()` + `into_response()` in core; adapters never match error variants.
**When to use:** always - it is D-14 and the only way both adapters stay identical.

```rust
// Validated: `variant_size_differences` passes with sqlx::Error (48 bytes).
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum AdminError {
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    // ... CsrfInvalid, ReadOnly, MaskedColumn, Forbidden, BadRequest, NotFound,
    // MethodNotAllowed, NotImplemented, Internal
}

impl AdminError {
    #[must_use]
    pub fn status_code(&self) -> StatusCode { /* match -> 400/403/404/405/500/501 */ }

    #[must_use]
    pub fn into_response(self) -> AdminResponse {
        let status = self.status_code();
        let body = format!("{} {}: {}", status.as_u16(), self.code(), self.public_message());
        let mut response = AdminResponse::text(status, body);
        if let Self::MethodNotAllowed { allowed } = &self {
            let allow = allowed.iter().map(Method::as_str).collect::<Vec<_>>().join(", ");
            if let Ok(value) = allow.parse::<HeaderValue>() {
                response.headers.insert(ALLOW, value);
            }
        }
        response
    }
}
```

### Pattern 3: Owned DTOs made of `http` types

**What:** `AdminRequest`/`AdminResponse` own everything (`String`, `Vec`, `HeaderMap`) - no lifetimes, no framework types.
**When to use:** any type crossing the adapter boundary.

```rust
#[derive(Debug, Clone)]
pub struct AdminRequest {
    pub method: Method,
    pub path: String,
    pub query_string: Option<String>,
    pub headers: HeaderMap,
    pub cookies: Vec<(String, String)>,
    pub body_bytes: Vec<u8>,
    pub actor: Option<AdminActor>,
}
```

### Anti-Patterns to Avoid

- **Borrowed DTOs (`&str` fields with lifetimes):** forces lifetime plumbing through both adapters and the dispatcher; use owned types.
- **Matching on `AdminError` in adapters:** duplicates status/header logic and lets the two frameworks drift (violates D-14 and ADAPT-* intent).
- **Regex routing:** heavier than the grammar needs and hides the static-first precedence.
- **Manual percent decoding:** `%` handling, UTF-8 and edge cases are already solved by `percent-encoding` - only the malformed-escape check is ours.
- **`as` casts / indexing / `i += 1` loops:** all three are denied workspace-wide; write iterator and slice-pattern code from the start (see Pitfalls).
- **Echoing `sqlx::Error` into a response body:** D-15 forbids it; log it and render a generic `database_error` message.
- **Treating reserved first segments as tables:** `/audit-logs/foo` must be 404, never a table named `audit-logs`.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Percent-decoding | A custom decoder | `percent-encoding` | UTF-8 validation, edge cases; only the malformed-escape check is custom. |
| HTTP primitives | Own `Method`/`StatusCode`/`HeaderMap` | `http` 1.x | Used by Axum/Tower; adapters convert trivially (D-12). |
| Error boilerplate | Manual `Display`/`Error`/`From` impls | `thiserror` 2 | Standard, and `#[from] sqlx::Error` is one line. |
| JSON response bodies | A JSON serializer | `serde_json::Value` | D-11 fixes the body type; no extra dependency. |
| Workspace lint policy | Per-crate `[lints]` blocks | Root `[workspace.lints]` + `[lints] workspace = true` | AGENTS.md requires it; single source of policy. |
| CI tool installation | `cargo install` steps | `taiki-e/install-action` (already used) | Prebuilt binaries, caching, reproducible. |
| Dependency policy | Ad-hoc version pins | `cargo-deny` + `deny.toml` fix | The duplicate is in sqlx's own graph; only a documented skip works. |

**Key insight:** in this domain the hand-rolled parts are the *policy* (route grammar, error mapping, dispatch), and the library parts are the *mechanisms* (decoding, HTTP types, error derive). Keep that boundary.

## Common Pitfalls

### Pitfall 1: `percent_decode_str` silently accepts malformed escapes
**What goes wrong:** `%ZZ` and `%2` are passed through literally, so D-02's 400 requirement is never met if you only call `decode_utf8()`.
**Why it happens:** the crate decodes valid `%XX` only; it is a decoder, not a validator.
**How to avoid:** walk each raw segment's bytes first - every `b'%'` must be followed by two `is_ascii_hexdigit()` bytes - then decode. `decode_utf8()` still catches invalid UTF-8 (`%FF`).
**Warning signs:** a test asserting `parse_path("/users/%ZZ") == Err(BadPercent)` fails. [VERIFIED: local probe]

### Pitfall 2: `cargo deny check` fails on duplicate `hashbrown`
**What goes wrong:** `sqlx 0.9.1` pulls `hashbrown 0.16.1` (via `hashlink`) and `hashbrown 0.17.2` (via `indexmap`); `multiple-versions = "deny"` rejects that, so the Rust policy CI job goes red with the first sqlx dependency.
**Why it happens:** the duplicate is inside sqlx's own dependency graph - nothing we can pin away.
**How to avoid:** add a documented `skip` entry in `deny.toml`:
```toml
[bans]
skip = [
    # sqlx 0.9.1 uses hashbrown 0.16 (hashlink) and 0.17 (indexmap) internally.
    { crate = "hashbrown" },
]
```
**Warning signs:** `error[duplicate]: found 2 duplicate entries for crate 'hashbrown'`. [VERIFIED: cargo-deny 0.22.3 against the probe]

### Pitfall 3: A future `http` 0.2 vs 1.x duplicate once Actix is added
**What goes wrong:** `axum 0.8.9` depends on `http ^1.0`, but `actix-http 3.11.1` depends on `http ^0.2.7`; the workspace-wide deny graph then contains two `http` majors.
**Why it happens:** Actix-web has not migrated its internal HTTP types.
**How to avoid:** plan for a `{ crate = "http" }` skip in Phase 2 (with rationale) and convert between the two in the Actix adapter (`as_str().parse()` for methods). Do not let core see the 0.2 type.
**Warning signs:** Phase 2's `cargo deny check` reports duplicate `http` even though Phase 1 was green. [VERIFIED: crates.io dependency metadata]

### Pitfall 4: `indexing_slicing`, `arithmetic_side_effects`, `as_conversions` are denied
**What goes wrong:** `segments[0]`, `i += 1`, `len as u32`, `&s[..n]` all fail clippy.
**Why it happens:** the workspace policy denies them (root `Cargo.toml`).
**How to avoid:** slice patterns (`[first, rest @ ..]`), iterators (`iter.next()`), checked arithmetic if ever needed, `StatusCode::as_u16()` methods instead of casts, `strip_prefix` instead of string slicing. This style was validated end-to-end in the probe.
**Warning signs:** clippy errors `clippy::indexing_slicing`, `clippy::arithmetic_side_effects`, `clippy::as_conversions`.

### Pitfall 5: `variant_size_differences` with the sqlx error
**What goes wrong:** `Database(sqlx::Error)` could make one variant much larger than the rest.
**Why it happens:** `sqlx::Error` is 48 bytes (measured); `Route` holding two `String`s is 56 bytes.
**How to avoid:** nothing - the planned enum passes the lint as-is (validated). If a future variant grows, box the payload (`Database(Box<sqlx::Error>)` needs a manual `From`).
**Warning signs:** `clippy::variant_size_differences` fires after adding a large variant. [VERIFIED: size measured in probe, lint passed]

### Pitfall 6: Redirect loops / losing the query string
**What goes wrong:** a redirect target that is itself non-canonical loops forever; a redirect that drops `?page=2` changes the request.
**Why it happens:** canonicalization is computed from raw segments; query strings are separate.
**How to avoid:** build the canonical path from the *raw* non-empty segments (it is canonical by construction), and append `request.query_string` to the `Location` when present. Never decode before rebuilding the canonical URL - `/users/a%2Fb` would become `/users/a/b` and re-parse as a different route.
**Warning signs:** test `parse("//users")` and `parse("/users/")` both redirect to `/users`; a second parse of the target never redirects again.

### Pitfall 7: Open redirect / header injection through `Location`
**What goes wrong:** a Location built from user input could become `//evil.com` or contain CR/LF.
**Why it happens:** canonicalization collapses `//host` to `/host`, so the Location always starts with exactly one `/`; `HeaderValue` parsing rejects raw CR/LF.
**How to avoid:** never special-case a path into a protocol-relative form; reject control characters in decoded segments; build the header with `HeaderValue` parsing (no `from_static` on user data).
**Warning signs:** a Location value starting with `//`; a path containing `%0d%0a` surviving into a header.

### Pitfall 8: Static-route precedence and reserved names
**What goes wrong:** `/audit-logs/foo` becomes a detail page for a table named `audit-logs`; `/users/new` cannot open a record whose PK is `new`.
**Why it happens:** greedy `/{table}/{pk}` matching.
**How to avoid:** match static first segments first (D-06), document the reserved names (`assets`, `api`, `audit-logs`, `schema` as first segment; `new` as second), and test each.
**Warning signs:** the reserved-names tests fail after reordering match arms.

### Pitfall 9: Percent-encoded separators
**What goes wrong:** `%2F` is decoded before splitting, so `/users/a%2Fb` becomes three segments.
**Why it happens:** decoding too early.
**How to avoid:** split the raw path on `/` first, decode each segment after. Then `%2F` stays inside the pk (validated), while for asset paths a decoded `/` or `\` should be rejected explicitly (nested path ambiguity).
**Warning signs:** pk `a/b` unparsable; asset path escaping `/assets/`.

### Pitfall 10: `missing_docs` + `-D warnings` breaks the build on undocumented fields
**What goes wrong:** every public struct field, enum variant and method needs a doc comment, including DTO fields.
**Why it happens:** `missing_docs = "warn"` is promoted to an error by `-D warnings` in clippy.
**How to avoid:** document public items as you write them; this is also RELEASE-01 practice.
**Warning signs:** `error: missing documentation for a struct field`.

### Pitfall 11: MSRV drift - local stable is newer than CI's 1.94
**What goes wrong:** using a std method stabilized after 1.94 compiles locally (1.98) and fails the MSRV job.
**Why it happens:** `rust-toolchain.toml` follows stable; only CI overrides to 1.94.0.
**How to avoid:** stick to long-stable APIs (the probe uses only pre-1.65 features); when in doubt check the std docs stability badge. Optionally `rustup toolchain install 1.94.0` locally.
**Warning signs:** MSRV job fails with "method not found in `...`".

### Pitfall 12: docs.rs metadata only affects the *next* published version
**What goes wrong:** adding `[package.metadata.docs.rs]` now does not change the already-published `0.0.1`.
**Why it happens:** crates.io metadata is immutable per version.
**How to avoid:** treat it as preparation for `v0.1.0`; SETUP-02's published-metadata half is already satisfied, the docs.rs config half only takes effect at the next publish.

### Pitfall 13: Publishing path dependencies without a version
**What goes wrong:** `cargo publish` refuses a path dependency that has no `version`.
**Why it happens:** path deps are rewritten at publish time only if a version is present.
**How to avoid:** when the umbrella/adapters start depending on core, write `sqlx-admin-core = { path = "../sqlx-admin-core", version = "0.0.1" }`.
**Warning signs:** `error: all dependencies must have a version specified when publishing`.

### Pitfall 14: Doctests run as part of `cargo test`
**What goes wrong:** a doc example that does not compile fails the test job.
**Why it happens:** `cargo test` runs doctests by default.
**How to avoid:** every code block in docs is either `no_run`/`ignore`d deliberately or valid; no `.unwrap()` in doctests either (examples are exempt from `unwrap_used` only via the clippy test allowance, not doctests).

## Code Examples

All examples below are the validated probe code [VERIFIED: local probe - compiled with the workspace lint policy, 21 tests passed].

### Route enum, parse errors and canonicalization

```rust
/// Typed admin route - the path only, never the HTTP method.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Route {
    Dashboard,
    List { table: String },
    New { table: String },
    Row { table: String, pk: String },
    FkLookup { table: String },
    AuditLogs,
    SchemaRefresh,
    Asset { path: Vec<String> },
}

/// Outcome of parsing a request path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedPath {
    Route(Route),
    Redirect(String),
}

/// Path parsing failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("path must be absolute")]
    NotAbsolute,
    #[error("malformed percent-encoding")]
    BadPercent,
    #[error("percent-decoded segment is not UTF-8")]
    BadUtf8,
    #[error("segment contains a forbidden character")]
    BadSegment,
    #[error("no route matches")]
    NotFound,
}

/// Parse a request path into a route or a canonicalizing redirect.
pub fn parse_path(path: &str) -> Result<ParsedPath, ParseError> {
    let path = path.split_once('?').map_or(path, |(head, _)| head);
    let Some(rest) = path.strip_prefix('/') else {
        return Err(ParseError::NotAbsolute);
    };
    let raw_segments: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
    let canonical = format!("/{}", raw_segments.join("/"));
    if canonical != path {
        return Ok(ParsedPath::Redirect(canonical));
    }
    let segments = raw_segments
        .iter()
        .map(|raw| decode_segment(raw))
        .collect::<Result<Vec<_>, _>>()?;
    if segments.iter().any(|s| is_forbidden(s)) {
        return Err(ParseError::BadSegment);
    }
    // ... slice-pattern match from Pattern 1 ...
    Ok(ParsedPath::Route(route))
}

fn decode_segment(raw: &str) -> Result<String, ParseError> {
    let mut iter = raw.as_bytes().iter();
    while let Some(byte) = iter.next() {
        if *byte == b'%' {
            let hi = iter.next().ok_or(ParseError::BadPercent)?;
            let lo = iter.next().ok_or(ParseError::BadPercent)?;
            if !hi.is_ascii_hexdigit() || !lo.is_ascii_hexdigit() {
                return Err(ParseError::BadPercent);
            }
        }
    }
    percent_encoding::percent_decode_str(raw)
        .decode_utf8()
        .map(std::borrow::Cow::into_owned)
        .map_err(|_| ParseError::BadUtf8)
}

fn is_forbidden(segment: &str) -> bool {
    segment.chars().any(char::is_control) || segment == "." || segment == ".."
}
```

### Response constructors

```rust
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ResponseBody {
    Empty,
    Html(String),
    Json(serde_json::Value),
    Bytes(Vec<u8>),
}

#[derive(Debug, Clone)]
pub struct AdminResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub cookies: Vec<String>,
    pub body: ResponseBody,
}

impl AdminResponse {
    #[must_use]
    pub fn empty(status: StatusCode) -> Self {
        Self { status, headers: HeaderMap::new(), cookies: Vec::new(), body: ResponseBody::Empty }
    }

    #[must_use]
    pub fn text(status: StatusCode, body: impl Into<String>) -> Self {
        let mut response = Self::empty(status);
        response.headers.insert(CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=utf-8"));
        response.body = ResponseBody::Html(body.into()); // string body; header decides
        response
    }

    #[must_use]
    pub fn redirect(location: &str) -> Self {
        let mut response = Self::empty(StatusCode::MOVED_PERMANENTLY);
        if let Ok(value) = location.parse::<HeaderValue>() {
            response.headers.insert(LOCATION, value);
        }
        response
    }
}
```

### Dispatcher

```rust
impl AdminPanel {
    pub fn handle(&self, request: AdminRequest) -> Result<AdminResponse, AdminError> {
        let AdminRequest { method, path, .. } = request;
        let parsed = match parse_path(&path) {
            Ok(parsed) => parsed,
            Err(ParseError::NotFound) => return Err(AdminError::NotFound { path }),
            Err(other) => return Err(AdminError::BadRequest { message: other.to_string() }),
        };
        match parsed {
            ParsedPath::Redirect(to) => Ok(AdminResponse::redirect(&to)),
            ParsedPath::Route(route) => {
                if !route.allows(&method) {
                    return Err(AdminError::MethodNotAllowed {
                        allowed: route.allowed_methods().to_vec(),
                    });
                }
                Err(AdminError::NotImplemented { route })
            }
        }
    }
}

impl Route {
    #[must_use]
    pub fn allowed_methods(&self) -> &'static [Method] {
        match self {
            Self::SchemaRefresh => &[Method::GET, Method::POST],
            _ => &[Method::GET],
        }
    }

    #[must_use]
    pub fn allows(&self, method: &Method) -> bool {
        self.allowed_methods().contains(method)
    }
}
```

### Validated test matrix (10 parser + 4 error + 7 dispatcher/config tests)

```text
/, /assets/css/app.css, /users, /users/new, /users/42,
/api/fk-lookup/users, /audit-logs, /schema/refresh   -> matching Route

//users, /users/, /assets//css/app.css                 -> Redirect(canonical)
/users/%ZZ, /users/%2                                -> BadPercent
/users/%FF                                          -> BadUtf8
/audit-logs/foo, /api/foo, /schema/foo, /assets      -> NotFound
/new, /new/new, /new/42                             -> List/New/Row (table "new")
/users/a%2Fb                                        -> Row { pk: "a/b" }
/assets/../secret, /users/%2e%2e                     -> BadSegment
/users/1/2                                          -> NotFound
"", users                                           -> NotAbsolute
/users?page=2                                       -> List (query stripped defensively)

POST /                                              -> MethodNotAllowed { allowed: [GET] }
every documented route                              -> NotImplemented { .. }
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| `thiserror` 1 | `thiserror` 2 | 2024 | Same derive syntax; 2.x is MSRV 1.77. |
| edition 2021 / resolver 2 | edition 2024 / resolver 3 | Rust 1.85 (2025) | `resolver = "3"` requires edition 2024; already configured. |
| `http` 0.2 everywhere | `http` 1.x in Axum/Tower, still 0.2 inside Actix-http | 2023-2024 | Phase 2 adapters must convert between the two. |
| `sqlx` 0.8 | `sqlx` 0.9 | 2025 | MSRV 1.94; `postgres`/`runtime-tokio`/`tls-rustls-ring` feature names. |
| Loose clippy defaults | `[workspace.lints]` with all/pedantic + explicit denies | Already in repo | Everything must be written lint-clean from day one. |

**Deprecated/outdated:**
- `cookie` 0.16 (pulled by actix-web defaults): do not add `cookie` 0.18 to core - duplicate version.
- `Method::from_str` via `as` casts: use `as_str()`/`parse`.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Plain-text error bodies reuse `ResponseBody::Html(String)` (D-11 has no `Text` variant) | Code Examples | Cosmetic: a reader may expect `Html` to mean HTML; alternatively use `Bytes` with a text/plain header, or amend D-11. |
| A2 | Request cookies as `Vec<(String, String)>` and response cookies as raw `Vec<String>` instead of the `cookie` crate | Standard Stack | If CSRF later needs typed cookie attributes, a small helper is added then; avoids a version conflict now. |
| A3 | `/assets` with no file is 404 | Common Pitfalls / test matrix | Could be 301 to `/` or an index asset; 404 is simplest and typed. |
| A4 | Query string is preserved when redirecting to a canonical path | Common Pitfalls | If not preserved, `//users?page=2` loses `page=2`. |
| A5 | `/schema/refresh` accepts GET and POST; every other route GET only | Code Examples | If refresh becomes POST-only, the method table changes in one place. |
| A6 | `HEAD` is not handled in Phase 1 (it would get 405) | Open Questions | HTTP clients commonly send HEAD; may need to treat HEAD as GET with an empty body before Phase 2. |
| A7 | Core depends on `sqlx` with `default-features = false` in Phase 1 | Standard Stack | If the driver features are wanted immediately, the tree grows but still contains no Axum/Actix. |
| A8 | Adapters and umbrella stay dependency-free stubs in Phase 1 | Architectural Responsibility Map | If they depend on core now, `cargo publish` ordering and graph size change; not required by any Phase 1 criterion. |
| A9 | Umbrella feature flags (`axum`, `actix`, `audit-log`, `macros`) are deferred until there is something to gate | Standard Stack | `--all-features` is a no-op today; adding empty features early is harmless but meaningless. |
| A10 | `[package.metadata.docs.rs]` uses `all-features = true` per crate | Standard Stack | If one adapter must not be built with all features, docs.rs config needs per-crate `features` instead. |
| A11 | `serde` 1.0.230 and `tracing` 0.1.45 are the versions to use later | Standard Stack | Registry metadata only (no docs.rs page fetched for them this session); re-check before adding in a later phase. |

## Open Questions (RESOLVED)

All eight questions are resolved. Decisions (auto mode, based on the recommendations above and the locked CONTEXT.md decisions):

| # | Resolution |
|---|------------|
| 1 | `NotImplemented` → 501 with an **empty** body (D-08 is specific); D-15's text/plain applies to 400/403/404/405/500. |
| 2 | `HEAD` is treated as `GET` in `allows()` (adapters drop the body); `OPTIONS` answers 405 + `Allow` in Phase 1, revisited in Phase 2. |
| 3 | Adapters stay independent of core in Phase 1; `{ path, version }` deps arrive in Phase 2. |
| 4 | Keep D-11's four variants: string bodies use `Html`, plain text uses `Bytes` with a `text/plain` header. |
| 5 | Targeted `[bans] skip` entries with a per-crate comment; never relax `multiple-versions`. |
| 6 | Keep the PostgreSQL service in CI. |
| 7 | Start with `sqlx default-features = false`; enable driver features in Phase 3. |
| 8 | Update `docs/architecture.md`; leave `SPEC.md` untouched without maintainer approval and list the discrepancies in the PR description. |

1. **`NotImplemented` body: empty or text?**
   - What we know: D-08 says "501 with an empty body"; D-15 says error bodies are text/plain.
   - What's unclear: which decision wins for the 501 case.
   - Recommendation: D-08 is specific - return 501 with an empty body for `NotImplemented`; apply D-15's text/plain format to 400/403/404/405/500. Test both.

2. **HEAD/OPTIONS semantics**
   - What we know: the route table is method-agnostic; D-03 only requires 405 + `Allow`.
   - What's unclear: whether HEAD should behave like GET (standard HTTP) and whether OPTIONS should answer `Allow`.
   - Recommendation: treat HEAD as GET in `allows()` and let adapters drop the body; answer OPTIONS with 405 + `Allow` in Phase 1 (simple), revisit in Phase 2.

3. **Should adapters depend on core now?**
   - What we know: no Phase 1 criterion requires it; Phase 2 proves the adapters.
   - What's unclear: whether wiring path deps early saves churn.
   - Recommendation: keep them independent in Phase 1; add `{ path, version }` deps in Phase 2.

4. **`ResponseBody::Html` for plain text**
   - What we know: D-11 locks four variants.
   - What's unclear: if a fifth `Text` variant is acceptable.
   - Recommendation: keep D-11; use `Html` for string bodies or `Bytes(input.into_bytes())` with `text/plain`.

5. **`cargo deny` skip policy going forward**
   - What we know: `hashbrown` is required now; `http` will be required in Phase 2.
   - What's unclear: whether the maintainer prefers `skip` (per crate) or `skip-tree` (per parent).
   - Recommendation: targeted `skip` entries with a comment each; never downgrade `multiple-versions` itself.

6. **PostgreSQL service in the `rust` CI job**
   - What we know: Phase 1 has no DB tests; the service is already configured.
   - What's unclear: whether to remove it until Phase 3.
   - Recommendation: keep it - it costs a few seconds and prevents touching CI twice.

7. **`sqlx` feature set timing**
   - What we know: `sqlx::Error` compiles with no features; `PgPool` needs `runtime-tokio`, `tls-rustls-ring`, `postgres`.
   - What's unclear: whether to enable them now for one workspace-wide definition.
   - Recommendation: start minimal (`default-features = false`), enable driver features in Phase 3 with the first SQL.

8. **Documentation-contract sync (AGENTS.md requires it in the same PR)**
   - What we know: `docs/architecture.md` says adapters implement `IntoResponse`/`ResponseError` for `AdminError`, but D-14 puts the mapping in core and limits adapters to converting `AdminResponse`. `SPEC.md` §4.1 shows `handle(...) -> AdminResponse`, while ROADMAP criterion 4 and D-08 fix `handle(...) -> Result<AdminResponse, AdminError>`.
   - What's unclear: whether the maintainer wants `SPEC.md` edited now (AGENTS.md: "Do not edit it without maintainer approval") or only the docs site.
   - Recommendation: update `docs/architecture.md`'s error-model paragraph and `docs/development.md` if commands change; leave `SPEC.md` untouched and list the two discrepancies in the PR description for maintainer approval.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust stable | build/test/clippy | ✓ | 1.98.0 | — |
| Rust 1.94.0 toolchain | MSRV check | ✗ | — | CI `msrv` job; `rustup toolchain install 1.94.0` locally |
| `cargo-deny` | SETUP-03 locally | ✗ (installed to `/tmp/opencode/bin` for this research) | 0.22.3 | CI installs it via `taiki-e/install-action` |
| `cargo-audit` | SETUP-03 locally | ✗ (installed to `/tmp/opencode/bin` for this research) | 0.23.0 | CI installs it |
| Node.js + `node_modules` | docs/config linters | ✓ | node 24.10.0 / npm 11.6.1 | — |
| `markdownlint-cli2`, `taplo` | docs/config linters | ✓ via `npx --no-install` | from `package-lock.json` | CI runs `npm ci` |
| `typos` | spelling gate | ✓ | 1.53.0 | CI |
| `yamllint`, `lychee`, `gitleaks`, `shellcheck`, `sqlfluff`, `stylelint`, `eslint`, `htmlhint` | remaining linters | ✗ locally | — | CI (`quality.yml`) |
| Docker | ephemeral PostgreSQL (Phase 3+) | ✓ | — | — |
| `psql` client | DB debugging (later) | ✗ | — | docker exec / no DB work in Phase 1 |

**Missing dependencies with no fallback:** none that block Phase 1.

**Missing dependencies with fallback:** the 1.94 toolchain (MSRV is enforced in CI), cargo-deny/cargo-audit and the non-Rust linters (all installed by CI).

## Validation Architecture

`workflow.nyquist_validation` is `true` in `.planning/config.json` [VERIFIED: .planning/config.json:27].

### Test Framework

| Property | Value |
|----------|-------|
| Framework | Rust built-in test harness (`cargo test`, libtest) + doctests |
| Config file | none - inline `#[cfg(test)]` modules; no dev-dependencies needed |
| Quick run command | `cargo test -p sqlx-admin-core` |
| Full suite command | `cargo test --workspace --all-features` |

### Phase Requirements → Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| SETUP-01 | Workspace builds with all features on 1.94/edition 2024 | smoke | `cargo build --workspace --all-features` | ✅ workspace exists; core deps pending |
| SETUP-02 | Five names owned on crates.io at 0.0.1 | manual (external registry) | `cargo search sqlx-admin` or crates.io API | ✅ done (verified this session) |
| SETUP-03 | All CI gates green | integration | `scripts/lint.sh` + CI matrix | ❌ Wave 0: deny.toml skip; local tools missing |
| CORE-01 | `handle` dispatches every route | unit | `cargo test -p sqlx-admin-core panel::tests::every_documented_route_reaches_the_dispatcher` | ❌ Wave 0 |
| CORE-02 | Typed error, no panic on request data | unit + lint gate | `cargo test -p sqlx-admin-core error::tests` + clippy deny lints | ❌ Wave 0 |
| CORE-03 | No axum/actix in core's tree (incl. dev) | shell/smoke | `! cargo tree -p sqlx-admin-core -e normal,dev --prefix none \| grep -Eq '^(axum\|actix-web)( \|$)'` | ❌ Wave 0: add CI step (command validated in probe: catches a dev-dependency) |
| CORE-04 | All 8 routes parse; malformed input typed | unit | `cargo test -p sqlx-admin-core route::tests` | ❌ Wave 0 |

### Sampling Rate

- **Per task commit:** `cargo test -p sqlx-admin-core`
- **Per wave merge:** `cargo fmt --all --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test --workspace --all-features`
- **Phase gate:** full suite + `cargo deny check` + `cargo audit` + docs/config linters green before `/gsd-verify-work`

### Wave 0 Gaps

- [ ] `crates/sqlx-admin-core/src/route.rs` - parser tests (the 10-case matrix above)
- [ ] `crates/sqlx-admin-core/src/error.rs` - status mapping, Allow header, no-sqlx-leak tests
- [ ] `crates/sqlx-admin-core/src/panel.rs` - 8-route dispatch, 405, redirect tests
- [ ] `crates/sqlx-admin-core/tests/contract.rs` - public-API integration test (DTO construction → handle → response)
- [ ] `deny.toml` - `hashbrown` skip entry
- [ ] `.github/workflows/quality.yml` - framework-separation `cargo tree` step (CORE-03)

## Security Domain

`security_enforcement: true`, ASVS level 1 [VERIFIED: .planning/config.json:52-54]. Phase 1 handles untrusted path input only; CSRF, auth and audit arrive in phases 4-5.

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | The embedding app owns auth; core only receives `AdminActor`. |
| V3 Session Management | no | No sessions in Phase 1. |
| V4 Access Control | no | Table policies arrive in Phase 5. |
| V5 Input Validation | yes | Typed parser: `percent-encoding` + explicit `%XX` validation + UTF-8 check + control/dot-segment rejection + reserved-name precedence + typed 400/404. |
| V6 Cryptography | no | CSRF HMAC is Phase 4 (`hmac`/`sha2`). |

### Known Threat Patterns for the Rust core contract

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Path traversal in `/assets/{file}` | Tampering / Information disclosure | Reject `.`/`..`/control segments after decoding; rust-embed serves only embedded keys (exact map), so no filesystem access. |
| Malformed percent-encoding | Tampering | Pre-validate every `%` + two hex digits; typed 400. |
| Invalid UTF-8 after decoding | Tampering | `decode_utf8()` → typed 400. |
| Header injection via `Location` | Tampering | `HeaderValue` parsing rejects CR/LF; decoded control characters are rejected; redirect always starts with a single `/`. |
| Open redirect | Spoofing | Canonical path collapses `//host` to `/host`; never accept an absolute URL from request data. |
| NUL / control characters in table or pk | Tampering | Reject decoded control chars in Phase 1; `SchemaGraph` allowlist later. |
| Panic-based DoS on hostile input | Denial of service | `Result`-based parser + `unwrap_used`/`expect_used`/`panic` denied; no indexing/slicing. |
| Oversized path DoS | Denial of service | Accepted in Phase 1 (bounded by the HTTP server's request limits); consider a max length when adapters land. |
| SQL injection (later phases) | Tampering | Not Phase 1, but the contract keeps identifiers as validated strings and values bindable - never interpolate. |

## Sources

### Primary (HIGH confidence - verified in this session)
- Local probe `/tmp/opencode/core-probe` - the full contract skeleton compiled under the workspace lint policy; 21 tests passed; `cargo tree -d` and `cargo-deny`/`cargo-audit` run against it.
- crates.io API (`/api/v1/crates/...`) - versions, `rust_version`, licenses, publish dates, downloads for `http`, `thiserror`, `percent-encoding`, `serde`, `serde_json`, `sqlx`, `axum`, `actix-web`, `tower`, `tracing`, `cookie`, and the five `sqlx-admin*` crates.
- Repository files read this session: `SPEC.md`, `AGENTS.md`, `Cargo.toml`, `clippy.toml`, `deny.toml`, `rust-toolchain.toml`, `rustfmt.toml`, `.taplo.toml`, `scripts/lint.sh`, `.github/workflows/quality.yml`, `docs/development.md`, `docs/architecture.md`, `.planning/{PROJECT,REQUIREMENTS,ROADMAP,STATE}.md`, `.planning/config.json`, `01-CONTEXT.md`, and every crate manifest/lib.rs.
- Local tool runs: `cargo build/fmt/clippy/test/doc` on the repository; `markdownlint-cli2`, `taplo fmt --check`, `taplo lint`, `typos`; `package-legitimacy check` (all OK); `cargo-deny 0.22.3`; `cargo-audit 0.23.0`.

### Secondary (MEDIUM confidence - official docs)
- docs.rs: `http` 1.6.0, `thiserror` 2.0.21, `percent-encoding` 2.3.2, `serde_json` 1.0.157, `sqlx::Error` and sqlx feature flags (0.9.1), docs.rs metadata page.
- The Cargo Book, "Publishing on crates.io": https://doc.rust-lang.org/cargo/reference/publishing.html
- The Rust Edition Guide, Rust 2024: https://doc.rust-lang.org/edition-guide/rust-2024/index.html

### Tertiary (LOW confidence - training knowledge, needs validation)
- HEAD/OPTIONS handling conventions.
- Asset path policy for decoded `/` and `\` (no spec text yet; recommended defense in depth).
- The exact plan decomposition (4 plans) - a recommendation, not a contract.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - every crate verified on crates.io and docs.rs, legitimacy all OK, MSRVs checked against 1.94.
- Architecture: HIGH - the full contract skeleton compiled and passed 21 tests under the exact lint policy.
- Pitfalls: HIGH - each major pitfall was reproduced (percent pass-through, hashbrown duplicate, http 0.2/1.x split, lint denials, size measurement).

**Research date:** 2026-12-20
**Valid until:** 2027-01-19 (30 days; crates are stable, but sqlx 0.9.x and actix-web 4.x move quickly - re-check versions when starting Phase 2)
