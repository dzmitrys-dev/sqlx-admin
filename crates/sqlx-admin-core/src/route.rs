//! The typed admin route grammar: a path-only enum plus its parser.

use http::Method;

/// One admin route - it describes the path only, never the HTTP method.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Route {
    /// `/` - the dashboard.
    Dashboard,
    /// `/{table}` - one table's list page.
    List {
        /// The table name taken from the path.
        table: String,
    },
    /// `/{table}/new` - the create form.
    New {
        /// The table name taken from the path.
        table: String,
    },
    /// `/{table}/{pk}` - one record.
    Row {
        /// The table name taken from the path.
        table: String,
        /// The primary-key segment, still plain percent-decoded text.
        pk: String,
    },
    /// `/api/fk-lookup/{table}` - the foreign-key search endpoint.
    FkLookup {
        /// The table whose display column is searched.
        table: String,
    },
    /// `/audit-logs` - the audit viewer.
    AuditLogs,
    /// `/schema/refresh` - re-introspect the database schema.
    SchemaRefresh,
    /// `/assets/{...path}` - one embedded asset.
    Asset {
        /// Decoded path segments below `/assets/`.
        path: Vec<String>,
    },
}

impl Route {
    /// The HTTP methods this route accepts.
    #[must_use]
    pub fn allowed_methods(&self) -> &'static [Method] {
        match self {
            Self::SchemaRefresh => &[Method::GET, Method::POST],
            _ => &[Method::GET],
        }
    }

    /// Whether `method` is allowed for this route.
    #[must_use]
    pub fn allows(&self, method: &Method) -> bool {
        self.allowed_methods().contains(method)
    }
}

/// The outcome of parsing a request path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedPath {
    /// A matched route.
    Route(Route),
    /// A non-canonical path; answer `301` to this canonical location.
    Redirect(String),
}

/// Why a path could not be parsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    /// The path does not start with `/`.
    #[error("path must be absolute")]
    NotAbsolute,
    /// A `%` escape is malformed (`%ZZ`, truncated `%2`).
    #[error("malformed percent-encoding")]
    BadPercent,
    /// A percent-decoded segment is not valid UTF-8.
    #[error("percent-decoded segment is not UTF-8")]
    BadUtf8,
    /// A decoded segment is empty where it matters or holds a forbidden
    /// character (control characters, `.`, `..`).
    #[error("segment contains a forbidden character")]
    BadSegment,
    /// No route matches the path.
    #[error("no route matches")]
    NotFound,
}

/// Parses a request path into a route or a canonicalizing redirect.
///
/// The full grammar arrives in a later plan; this slice recognizes only `/`
/// and answers [`ParseError::NotFound`] for every other path.
pub fn parse_path(path: &str) -> Result<ParsedPath, ParseError> {
    if path == "/" {
        Ok(ParsedPath::Route(Route::Dashboard))
    } else {
        Err(ParseError::NotFound)
    }
}

#[cfg(test)]
mod tests {
    use super::{ParseError, ParsedPath, Route, parse_path};
    use http::Method;

    /// Parses `path`, unwrapping the result (allowed in tests by clippy.toml).
    fn parsed(path: &str) -> ParsedPath {
        parse_path(path).unwrap()
    }

    /// Parses `path` and returns the route, or `None` when it redirected.
    fn route(path: &str) -> Option<Route> {
        match parsed(path) {
            ParsedPath::Route(route) => Some(route),
            ParsedPath::Redirect(_) => None,
        }
    }

    /// Parses `path` and returns the redirect target, or `None` for a route.
    fn redirect(path: &str) -> Option<String> {
        match parsed(path) {
            ParsedPath::Redirect(target) => Some(target),
            ParsedPath::Route(_) => None,
        }
    }

    /// Parses `path` and unwraps the expected error.
    fn parse_error(path: &str) -> ParseError {
        parse_path(path).unwrap_err()
    }

    #[test]
    fn dashboard_root_parses() {
        assert_eq!(route("/"), Some(Route::Dashboard));
    }

    #[test]
    fn nested_asset_path_parses() {
        assert_eq!(
            route("/assets/css/app.css"),
            Some(Route::Asset {
                path: vec!["css".to_owned(), "app.css".to_owned()],
            })
        );
    }

    #[test]
    fn assets_without_a_file_is_not_found() {
        assert_eq!(parse_error("/assets"), ParseError::NotFound);
    }

    #[test]
    fn table_routes_parse() {
        assert_eq!(
            route("/users"),
            Some(Route::List {
                table: "users".to_owned(),
            })
        );
        assert_eq!(
            route("/users/new"),
            Some(Route::New {
                table: "users".to_owned(),
            })
        );
        assert_eq!(
            route("/users/42"),
            Some(Route::Row {
                table: "users".to_owned(),
                pk: "42".to_owned(),
            })
        );
    }

    #[test]
    fn fk_lookup_parses() {
        assert_eq!(
            route("/api/fk-lookup/users"),
            Some(Route::FkLookup {
                table: "users".to_owned(),
            })
        );
    }

    #[test]
    fn audit_logs_parses() {
        assert_eq!(route("/audit-logs"), Some(Route::AuditLogs));
    }

    #[test]
    fn schema_refresh_parses() {
        assert_eq!(route("/schema/refresh"), Some(Route::SchemaRefresh));
    }

    #[test]
    fn non_canonical_paths_redirect_to_the_canonical_form() {
        assert_eq!(redirect("//users").as_deref(), Some("/users"));
        assert_eq!(redirect("/users/").as_deref(), Some("/users"));
        assert_eq!(
            redirect("/assets//css/app.css").as_deref(),
            Some("/assets/css/app.css")
        );
    }

    #[test]
    fn redirects_preserve_the_query_string() {
        assert_eq!(redirect("/users/?page=2").as_deref(), Some("/users?page=2"));
    }

    #[test]
    fn redirect_targets_reparse_to_routes() {
        for path in [
            "//users",
            "/users/",
            "/assets//css/app.css",
            "/users/?page=2",
        ] {
            let target = redirect(path).unwrap();
            let head = target
                .split_once('?')
                .map_or(target.as_str(), |(head, _)| head);
            assert!(
                matches!(parse_path(head), Ok(ParsedPath::Route(_))),
                "{path:?} redirected to {target:?}, which does not re-parse to a route"
            );
        }
    }

    #[test]
    fn malformed_percent_escapes_are_typed_errors() {
        assert_eq!(parse_error("/users/%ZZ"), ParseError::BadPercent);
        assert_eq!(parse_error("/users/%2"), ParseError::BadPercent);
        assert_eq!(parse_error("/users/%"), ParseError::BadPercent);
    }

    #[test]
    fn invalid_utf8_is_a_typed_error() {
        assert_eq!(parse_error("/users/%FF"), ParseError::BadUtf8);
    }

    #[test]
    fn static_routes_win_over_table_names() {
        assert_eq!(parse_error("/audit-logs/foo"), ParseError::NotFound);
        assert_eq!(parse_error("/api/foo"), ParseError::NotFound);
        assert_eq!(parse_error("/schema/foo"), ParseError::NotFound);
    }

    #[test]
    fn new_is_only_reserved_as_a_second_segment() {
        assert_eq!(
            route("/new"),
            Some(Route::List {
                table: "new".to_owned(),
            })
        );
        assert_eq!(
            route("/new/new"),
            Some(Route::New {
                table: "new".to_owned(),
            })
        );
        assert_eq!(
            route("/new/42"),
            Some(Route::Row {
                table: "new".to_owned(),
                pk: "42".to_owned(),
            })
        );
    }

    #[test]
    fn encoded_slash_stays_inside_one_segment() {
        assert_eq!(
            route("/users/a%2Fb"),
            Some(Route::Row {
                table: "users".to_owned(),
                pk: "a/b".to_owned(),
            })
        );
    }

    #[test]
    fn traversal_segments_are_rejected() {
        assert_eq!(parse_error("/assets/../secret"), ParseError::BadSegment);
        assert_eq!(parse_error("/users/%2e%2e"), ParseError::BadSegment);
    }

    #[test]
    fn encoded_separator_is_rejected_inside_asset_paths() {
        assert_eq!(parse_error("/assets/css%2Fapp.css"), ParseError::BadSegment);
    }

    #[test]
    fn control_characters_are_rejected() {
        assert_eq!(parse_error("/users/%00"), ParseError::BadSegment);
    }

    #[test]
    fn over_long_paths_are_not_found() {
        assert_eq!(parse_error("/users/1/2"), ParseError::NotFound);
    }

    #[test]
    fn relative_and_empty_paths_are_not_absolute() {
        assert_eq!(parse_error(""), ParseError::NotAbsolute);
        assert_eq!(parse_error("users"), ParseError::NotAbsolute);
    }

    #[test]
    fn query_is_stripped_defensively() {
        assert_eq!(
            route("/users?page=2"),
            Some(Route::List {
                table: "users".to_owned(),
            })
        );
    }

    #[test]
    fn schema_refresh_accepts_get_and_post_while_others_accept_get_only() {
        assert!(Route::SchemaRefresh.allows(&Method::GET));
        assert!(Route::SchemaRefresh.allows(&Method::POST));
        assert!(Route::Dashboard.allows(&Method::GET));
        assert!(!Route::Dashboard.allows(&Method::POST));
    }
}
