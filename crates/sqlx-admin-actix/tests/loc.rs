//! Enforces the Actix-web adapter budget (ADAPT-02) and the logic-free rule (D-02).
//!
//! The adapter is a thin translation layer: its non-test source stays under
//! 500 lines, and it contains no HTML, no SQL, no template engine, no routing
//! policy and no cross-framework dependency. Markup and queries live in
//! `sqlx-admin-core`; every request dispatches through the single fallback.

// axum/tower use http 1.x while actix-web/actix-http still use http 0.2; both
// majors are inside the workspace graph and are a documented skip in deny.toml.
#![allow(clippy::multiple_crate_versions)]

/// The adapter source, measured as shipped.
const SOURCE: &str = include_str!("../src/lib.rs");

/// The adapter manifest, checked for forbidden dependencies.
const MANIFEST: &str = include_str!("../Cargo.toml");

/// Markers that must never appear in adapter source (D-02).
const FORBIDDEN_SOURCE_MARKERS: [&str; 16] = [
    // HTML: markup belongs to core templates.
    "<html",
    "<!doctype",
    "<div",
    "<table",
    "<form",
    "<script",
    "<style",
    // SQL: queries belong to core.
    "select * from",
    "insert into",
    "delete from",
    "create table",
    "drop table",
    "sqlx::query",
    // Routing policy: one fallback dispatches to core.
    ".route(",
    "web::resource",
    "web::route",
];

/// Whether `haystack` contains `needle` as one whole token.
///
/// Token boundaries keep `"tera"` from matching `"literal"` in a comment.
fn mentions_token(haystack: &str, needle: &str) -> bool {
    haystack
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .any(|token| token == needle)
}

#[test]
fn actix_adapter_stays_under_500_loc() {
    let lines = SOURCE.lines().count();
    assert!(
        lines < 500,
        "Actix-web adapter grew to {lines} lines; the budget is strictly under 500 (ADAPT-02)"
    );
}

#[test]
fn actix_adapter_stays_logic_free() {
    let source = SOURCE.to_lowercase();
    for marker in FORBIDDEN_SOURCE_MARKERS {
        assert!(
            !source.contains(marker),
            "Actix-web adapter source leaked {marker:?}; markup, SQL and routing policy belong to core (D-02)"
        );
    }
    let manifest = MANIFEST.to_lowercase();
    for engine in ["askama", "maud", "tera", "handlebars"] {
        assert!(
            !mentions_token(&manifest, engine),
            "Actix-web adapter manifest depends on the template engine {engine:?} (D-02)"
        );
    }
    for line in manifest.lines() {
        let line = line.trim();
        assert!(
            !line.starts_with("sqlx") || line.starts_with("sqlx-admin-core"),
            "Actix-web adapter manifest depends on {line:?}; only sqlx-admin-core is allowed (D-02)"
        );
        assert!(
            !mentions_token(line, "axum"),
            "Actix-web adapter manifest mentions Axum: {line:?} (D-02)"
        );
    }
}
