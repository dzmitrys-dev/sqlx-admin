# Phase 1: Workspace Foundation & Core Contract - Pattern Map

**Mapped:** 2026-12-20
**Files analyzed:** 17 (7 core source, 1 integration test, 5 crate manifests, root manifest, deny.toml, CI workflow, docs)
**Analogs found:** 10 / 17 (every code file with real logic has no analog yet - the repo has no Rust implementation code, only placeholder `lib.rs` files)

> **Repo state that drives this map:** the workspace, five crate placeholders, lint policy, CI and linter configs already exist. There is exactly one kind of Rust source in the tree - a 4-6 line crate-level doc comment in each `crates/*/src/lib.rs` - and zero tests. New core modules are therefore patterned from `01-RESEARCH.md`'s validated probe code (compiled under the exact workspace lint policy, 21 tests passing), not from codebase files.

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `crates/sqlx-admin-core/src/route.rs` (create) | route | transform | none in codebase | none |
| `crates/sqlx-admin-core/src/error.rs` (create) | utility | request-response | none in codebase | none |
| `crates/sqlx-admin-core/src/response.rs` (create) | model | transform | none in codebase | none |
| `crates/sqlx-admin-core/src/request.rs` (create) | model | request-response | none in codebase | none |
| `crates/sqlx-admin-core/src/config.rs` (create) | config | transform | none in codebase | none |
| `crates/sqlx-admin-core/src/panel.rs` (create) | controller | request-response | none in codebase | none |
| `crates/sqlx-admin-core/src/lib.rs` (modify) | provider | transform | itself (placeholder doc header) | exact |
| `crates/sqlx-admin-core/tests/contract.rs` (create) | test | request-response | none in codebase | none |
| `crates/sqlx-admin-core/Cargo.toml` (modify) | config | batch | itself (workspace-inheritance manifest) | role-match |
| `crates/sqlx-admin/Cargo.toml` (modify - docs.rs metadata) | config | batch | `crates/sqlx-admin-core/Cargo.toml` | role-match |
| `crates/sqlx-admin-axum/Cargo.toml` (modify - docs.rs metadata) | config | batch | `crates/sqlx-admin-core/Cargo.toml` | role-match |
| `crates/sqlx-admin-actix/Cargo.toml` (modify - docs.rs metadata) | config | batch | `crates/sqlx-admin-core/Cargo.toml` | role-match |
| `crates/sqlx-admin-macros/Cargo.toml` (modify - docs.rs metadata) | config | batch | `crates/sqlx-admin-core/Cargo.toml` | role-match |
| `Cargo.toml` - workspace root (modify) | config | batch | itself (`[workspace.package]` block) | exact |
| `deny.toml` (modify) | config | batch | itself (`[bans]` section) | exact |
| `.github/workflows/quality.yml` (modify) | config | batch | itself (`rust` job steps) | exact |
| `docs/architecture.md` (modify) | utility | transform | itself ("Error model" section) | exact |
| `docs/development.md` (modify - only if commands change) | utility | transform | itself ("Workspace commands" section) | exact |
| `Cargo.lock` (regenerated) | config | batch | cargo-generated - never hand-edit | generated |

## Pattern Assignments

### `crates/sqlx-admin-core/src/lib.rs` (provider, transform)

**Analog:** itself - the only Rust source file in the core crate today.

**Existing content, crate-doc pattern** (lines 1-6):

```rust
//! Placeholder for `sqlx-admin-core`.
//!
//! The framework-agnostic engine - PostgreSQL schema introspection, the safe
//! dynamic query builder, Askama templates, embedded assets, CSRF, masking and
//! transactional audit logging - lands with v0.1.0. It never depends on Axum
//! or Actix-web. See <https://github.com/dzmitrys-dev/sqlx-admin>.
```

**What to keep:** module-level `//!` docs (required by `missing_docs` + `-D warnings`), the "never depends on Axum or Actix-web" sentence (CORE-03), and the repository link. Replace the "Placeholder" wording with real crate docs.

**Wiring pattern to add** (structure from `01-RESEARCH.md` § Recommended Project Structure, line 197-204):

```rust
//! `sqlx-admin-core` - the framework-agnostic engine behind `sqlx-admin`.
//!
//! ...

pub mod config;
pub mod error;
pub mod panel;
pub mod request;
pub mod response;
pub mod route;

pub use config::AdminConfig;
pub use error::AdminError;
pub use panel::AdminPanel;
pub use request::{AdminActor, AdminRequest};
pub use response::{AdminResponse, ResponseBody};
pub use route::{ParseError, ParsedPath, Route};
```

Note: `pub mod` + `pub use` exposes every item twice; a private `mod` + `pub use` is the alternative if `unreachable_pub` ever complains. Neither shape is fixed by CONTEXT.md - the planner decides.

---

### `crates/sqlx-admin-core/Cargo.toml` (config, batch)

**Analog:** itself - every manifest in the workspace already uses full metadata inheritance (lines 1-17):

```toml
[package]
name = "sqlx-admin-core"
description = "Framework-agnostic engine for sqlx-admin: PostgreSQL introspection, dynamic queries, Askama UI and audit logging."
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
repository.workspace = true
homepage.workspace = true
documentation.workspace = true
readme = "README.md"
authors.workspace = true
keywords = ["admin", "postgres", "sqlx", "web", "database"]
categories = ["web-programming", "database"]

[lints]
workspace = true
```

**Add dependency table** (`01-RESEARCH.md` § Standard Stack, lines 105-119):

```toml
[dependencies]
http.workspace = true
percent-encoding.workspace = true
serde_json.workspace = true
sqlx.workspace = true
thiserror.workspace = true
```

**Add docs.rs metadata** (RESEARCH § Assumptions A10; `SETUP-02` requires docs.rs config):

```toml
[package.metadata.docs.rs]
all-features = true
```

**Rules for this file:**
- Keep `[lints] workspace = true` - AGENTS.md and root `Cargo.toml` lines 19-27 require it in every crate.
- taplo re-sorts keys inside dependency tables (`.taplo.toml` lines 22-28), so write them alphabetically (`http`, `percent-encoding`, `serde_json`, `sqlx`, `thiserror`).
- No `axum`/`actix-web` entries - not even dev-dependencies (CORE-03).

---

### `crates/sqlx-admin{,-axum,-actix,-macros}/Cargo.toml` (config, batch - docs.rs metadata)

**Analog:** `crates/sqlx-admin-core/Cargo.toml` lines 1-17 - all five manifests share the same `[package]` inheritance shape (verified identical structure in `crates/sqlx-admin-axum/Cargo.toml`, `crates/sqlx-admin-actix/Cargo.toml`, `crates/sqlx-admin/Cargo.toml`, `crates/sqlx-admin-macros/Cargo.toml`).

**Pattern to add** to each of the five manifests:

```toml
[package.metadata.docs.rs]
all-features = true
```

**Publishing-path pattern for later phases** (`01-RESEARCH.md` Pitfall 13): when the adapters/umbrella start depending on core, the entry must be `sqlx-admin-core = { path = "../sqlx-admin-core", version = "0.0.1" }` - a bare path dependency breaks `cargo publish`. Phase 1 keeps them independent (RESEARCH Open Question 3), so no change now beyond docs.rs metadata.

---

### `Cargo.toml` - workspace root (config, batch)

**Analog:** itself, `[workspace.package]` block (lines 9-17):

```toml
[workspace.package]
version = "0.0.1"
edition = "2024"
rust-version = "1.94"
license = "MIT OR Apache-2.0"
repository = "https://github.com/dzmitrys-dev/sqlx-admin"
homepage = "https://dzmitrys-dev.github.io/sqlx-admin/"
documentation = "https://docs.rs/sqlx-admin"
authors = ["Dzmitry Sukhau <https://www.linkedin.com/in/dzmitrys/>"]
```

`members = ["crates/*"]` already registers all five crates (line 7) - nothing to add there.

**Pattern to add** directly below `[workspace.package]` (RESEARCH lines 107-114):

```toml
[workspace.dependencies]
http = "1"
percent-encoding = "2"
serde_json = "1"
sqlx = { version = "0.9", default-features = false }
thiserror = "2"
```

Keep the existing `[workspace.lints]` untouched (lines 28-77). `sqlx` stays `default-features = false` in Phase 1 (RESEARCH Assumption A7; driver features arrive with Phase 3 SQL).

---

### `deny.toml` (config, batch)

**Analog:** itself, `[bans]` section (lines 21-30):

```toml
[bans]
multiple-versions = "deny"
wildcards = "deny"
deny = [
    { crate = "openssl", use-instead = "rustls" },
    { crate = "openssl-sys", use-instead = "rustls" },
    { crate = "native-tls", use-instead = "rustls" },
]
skip = []
skip-tree = []
```

**Change** `skip = []` to (RESEARCH Pitfall 2, verified with cargo-deny 0.22.3):

```toml
skip = [
    # sqlx 0.9.1 uses hashbrown 0.16 (hashlink) and 0.17 (indexmap) internally.
    { crate = "hashbrown" },
]
```

Never relax `multiple-versions` itself - targeted skip with a comment is the established policy. Phase 2 will need a second `{ crate = "http" }` skip for actix-http's `http 0.2` (RESEARCH Pitfall 3) - do not add it now.

---

### `.github/workflows/quality.yml` (config, batch)

**Analog:** itself, `rust` job (lines 41-61) - note the established "crates exist" guard and step style:

```yaml
      - name: Detect workspace crates
        id: crates
        run: |
          if compgen -G 'crates/*/Cargo.toml' > /dev/null; then
            echo "found=true" >> "$GITHUB_OUTPUT"
          else
            echo "found=false" >> "$GITHUB_OUTPUT"
          fi
      # ...
      - name: Clippy
        if: steps.crates.outputs.found == 'true'
        run: cargo clippy --all-targets --all-features -- -D warnings
      - name: Tests
        if: steps.crates.outputs.found == 'true'
        run: cargo test --all-features
```

**Pattern to add** - a framework-separation step in the `rust` job (CORE-03; command validated in the probe, see 01-VALIDATION.md line 47):

```yaml
      - name: Framework separation (core must not depend on axum or actix-web)
        if: steps.crates.outputs.found == 'true'
        run: |
          ! cargo tree -p sqlx-admin-core -e normal,dev --prefix none \
            | grep -Eq '^(axum|actix-web)( |$)'
```

The `-e normal,dev` edge kinds are essential - the check must catch a dev-dependency too (CORE-03 says "including dev-dependencies"). Keep the PostgreSQL service container (RESEARCH Open Question 6 recommends leaving it).

---

### `docs/architecture.md` (utility, transform)

**Analog:** itself, "Error model" section (lines 77-82):

```markdown
## Error model

`sqlx-admin-core` exposes one `AdminError` enum (`thiserror`). Adapters implement
`IntoResponse` (Axum) and `ResponseError` (Actix-web) for it, so both frameworks
render identical status codes and identical HTML/JSON bodies. Library code never
panics on request data.
```

**This text is now wrong per D-14** - the mapping lives in core (`AdminError::status_code()`, `AdminError::into_response()`), and adapters only convert `AdminResponse`. Rewrite to:

```markdown
## Error model

`sqlx-admin-core` exposes one `AdminError` enum (`thiserror`) that owns the HTTP
mapping: `status_code()` and `into_response()` render the status, headers and body
in core, so both frameworks receive an identical `AdminResponse`. Adapters only
convert that `AdminResponse` into their native type. Library code never panics on
request data.
```

Do **not** edit `SPEC.md` - AGENTS.md forbids it without maintainer approval (RESEARCH Open Question 8 recommends listing the SPEC/ROADMAP discrepancies in the PR description instead).

---

### `docs/development.md` (utility, transform - conditional)

**Analog:** itself, "Workspace commands" section (lines 63-75):

```shell
cargo build --workspace --all-features
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
cargo deny check
cargo audit
```

Only touch this file if the phase adds or changes a developer command (e.g. documenting the framework-separation check). The documentation contract in AGENTS.md requires docs in the same PR as the change.

---

## No Analog Found

No Rust implementation code exists in the repository yet (only five placeholder `lib.rs` doc headers and zero tests), so these files have no codebase analog. The planner must pattern them from `01-RESEARCH.md`, whose probe code was compiled under the exact workspace lint policy with 21 tests passing.

| File | Role | Data Flow | Reason | Pattern Source in `01-RESEARCH.md` |
|------|------|-----------|--------|-----------------------------------|
| `crates/sqlx-admin-core/src/route.rs` | route | transform | First parser code in the repo; no `Route`-like type exists | § Pattern 1 (lines 212-251), § Code Examples "Route enum, parse errors and canonicalization" (lines 426-507), Pitfalls 1/6/8/9, test matrix (lines 595-614) |
| `crates/sqlx-admin-core/src/error.rs` | utility | request-response | First error enum in the repo | § Pattern 2 (lines 253-287), Pitfall 5, § Security Domain (lines 747-773) |
| `crates/sqlx-admin-core/src/response.rs` | model | transform | First response type in the repo | § Code Examples "Response constructors" (lines 509-552); D-11/D-15 in `01-CONTEXT.md` |
| `crates/sqlx-admin-core/src/request.rs` | model | request-response | First DTO in the repo | § Pattern 3 (lines 289-305); field list fixed by `SPEC.md` §4.1 |
| `crates/sqlx-admin-core/src/config.rs` | config | transform | First config type; only `base_path` normalization is specified | § Recommended Project Structure (line 199), D-10; no validated excerpt - design from D-10 (`/admin` style base path, no trailing slash) |
| `crates/sqlx-admin-core/src/panel.rs` | controller | request-response | First dispatcher in the repo | § Code Examples "Dispatcher" (lines 554-593), test matrix (lines 611-614), D-03/D-08 |
| `crates/sqlx-admin-core/tests/contract.rs` | test | request-response | No `tests/` directory exists in any crate | § Validation Architecture (lines 707-746); integration test through the public API only (DTO construction → `handle` → response) |

**Inline unit tests** (`#[cfg(test)] mod tests` in every module) also have no analog, but `01-VALIDATION.md` and AGENTS.md fix the convention: unit tests next to the module, integration tests in `tests/`.

## Shared Patterns

### Workspace lint inheritance
**Source:** `crates/sqlx-admin-core/Cargo.toml` lines 16-17 (identical in all five crates)
**Apply to:** Every crate manifest touched by this phase
```toml
[lints]
workspace = true
```

### Zero-panic, lint-safe Rust style
**Source:** root `Cargo.toml` lines 48-77 (`[workspace.lints.clippy]`) + `clippy.toml`
**Apply to:** All new Rust code in `crates/sqlx-admin-core/src/**`
Denied workspace-wide: `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `arithmetic_side_effects`, `indexing_slicing`, `string_slice`, `as_conversions`, `default_numeric_fallback`. Write slice patterns (`[first, rest @ ..]`), iterators, `get()`, checked arithmetic and `?` propagation from the first line (RESEARCH Pitfall 4).

### Tests may unwrap/expect
**Source:** `clippy.toml` lines 8-11
**Apply to:** `#[cfg(test)] mod tests` blocks and `tests/contract.rs`
```toml
allow-unwrap-in-tests = true
allow-expect-in-tests = true
```

### Module docs and `missing_docs`
**Source:** `crates/sqlx-admin-core/src/lib.rs` lines 1-6 (the only existing Rust doc pattern)
**Apply to:** Every new module and public item
Every module starts with `//!` docs; every public struct, field, enum variant, method and constant needs a `///` doc - `missing_docs = "warn"` is promoted to an error by `-D warnings` (RESEARCH Pitfall 10).

### Formatting
**Source:** `rustfmt.toml` lines 1-12
**Apply to:** All Rust files - `cargo fmt --all --check` runs in CI
`max_width = 100`, 4 spaces, Unix newlines, field-init and try shorthand, import/module reordering, trailing comma in match blocks.

### TOML ordering for dependency tables
**Source:** `.taplo.toml` lines 22-28
**Apply to:** Root `Cargo.toml` `[workspace.dependencies]` and core `[dependencies]`
taplo enforces sorted keys in `dependencies`/`workspace.dependencies` - write them alphabetically or `taplo fmt --check` fails CI.

### Documentation contract
**Source:** `AGENTS.md` (§ Documentation maintenance contract)
**Apply to:** `docs/architecture.md`, `docs/development.md`
Update docs in the same PR as the code. Check both `llms.txt` files only if pages/entry points change (they do not in this phase). Never edit `SPEC.md` without maintainer approval.

## Metadata

**Analog search scope:** entire tracked tree - `crates/**` (5 manifests + 5 placeholder `lib.rs`), root `Cargo.toml`, `deny.toml`, `clippy.toml`, `rustfmt.toml`, `.taplo.toml`, `rust-toolchain.toml`, `.github/workflows/quality.yml`, `scripts/lint.sh`, `docs/architecture.md`, `docs/development.md`
**Files scanned:** 15 tracked files read in full; `git ls-files '*.rs'` confirms only the 5 placeholder `lib.rs` files exist and `rg 'cfg\(test\)|mod tests|#\[test\]'` finds zero tests
**Tracked-source gate:** every analog path above verified with `git ls-files -- <path>` (all TRACKED; no mirror/gitignored paths)
**Pattern extraction date:** 2026-12-20
