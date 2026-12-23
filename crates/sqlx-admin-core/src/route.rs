//! The typed admin route grammar: a path-only enum plus its parser.
//!
//! # Reserved names
//!
//! Matching is static-first: the first segment `assets`, `api`, `audit-logs`,
//! `schema` or `views` always selects its static route, so those names can
//! never be table names. `new` is reserved as the second segment
//! (`/{table}/new`), so a record whose primary key is `new` is unreachable -
//! list the table instead. `actions` is reserved as the second segment
//! (`/{table}/actions/{name}`, the bulk action path) and as the third segment
//! (`/{table}/{pk}/actions/{name}`, the row action path): a record whose
//! primary key is the literal `actions` is unreachable on its edit, delete and
//! row-action routes - list the table instead. Every other non-empty decoded
//! segment is a table name; the `SchemaGraph` allowlist validates it.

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
    /// `/{table}/{pk}/edit` - the edit form of one record.
    Edit {
        /// The table name taken from the path.
        table: String,
        /// The primary-key segment, still plain percent-decoded text.
        pk: String,
    },
    /// `/{table}/{pk}/delete` - deletes one record.
    Delete {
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
    /// `/views/{name}` - one registered custom view.
    CustomView {
        /// The registered view name.
        name: String,
    },
    /// `/{table}/{pk}/actions/{action}` - one registered row action.
    RowAction {
        /// The table the row belongs to.
        table: String,
        /// The primary-key segment, still plain percent-decoded text.
        pk: String,
        /// The registered action name.
        action: String,
    },
    /// `/{table}/actions/{action}` - one registered bulk action over the
    /// selected rows of a table.
    BulkAction {
        /// The table the selected rows belong to.
        table: String,
        /// The registered action name.
        action: String,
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
            Self::SchemaRefresh | Self::New { .. } | Self::Row { .. } | Self::RowAction { .. } => {
                &[Method::GET, Method::POST]
            },
            Self::Delete { .. } | Self::BulkAction { .. } => &[Method::POST],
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
/// The path is split on `/` before any segment is percent-decoded, so an
/// encoded slash (`%2F`) stays inside a single segment. A non-canonical path
/// (empty segments, a trailing slash) answers [`ParsedPath::Redirect`] with
/// the canonical path; a query string is preserved on the redirect target.
///
/// # Errors
///
/// [`ParseError::NotAbsolute`] when the path does not start with `/`,
/// [`ParseError::BadPercent`] for a malformed `%` escape,
/// [`ParseError::BadUtf8`] when a decoded segment is not valid UTF-8,
/// [`ParseError::BadSegment`] for a dot segment, a control character or a
/// decoded separator inside an asset path, and [`ParseError::NotFound`] when
/// no route matches.
pub fn parse_path(path: &str) -> Result<ParsedPath, ParseError> {
    let (path, query) = path
        .split_once('?')
        .map_or((path, None), |(head, query)| (head, Some(query)));
    let Some(rest) = path.strip_prefix('/') else {
        return Err(ParseError::NotAbsolute);
    };
    let raw_segments: Vec<&str> = rest
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();
    let canonical = format!("/{}", raw_segments.join("/"));
    if canonical != path {
        return Ok(ParsedPath::Redirect(match query {
            Some(query) if !query.is_empty() => format!("{canonical}?{query}"),
            _ => canonical,
        }));
    }
    let segments = raw_segments
        .iter()
        .map(|raw| decode_segment(raw))
        .collect::<Result<Vec<_>, _>>()?;
    if segments.iter().any(|segment| is_forbidden(segment)) {
        return Err(ParseError::BadSegment);
    }
    let route = match segments.as_slice() {
        [] => Route::Dashboard,
        [first, rest @ ..] => match first.as_str() {
            "assets" => {
                if rest.is_empty() {
                    return Err(ParseError::NotFound);
                }
                if rest
                    .iter()
                    .any(|segment| segment.contains('/') || segment.contains('\\'))
                {
                    return Err(ParseError::BadSegment);
                }
                Route::Asset {
                    path: rest.to_vec(),
                }
            },
            "api" => match rest {
                [fk, table] if fk == "fk-lookup" => Route::FkLookup {
                    table: table.clone(),
                },
                _ => return Err(ParseError::NotFound),
            },
            "audit-logs" => match rest {
                [] => Route::AuditLogs,
                _ => return Err(ParseError::NotFound),
            },
            "schema" => match rest {
                [refresh] if refresh == "refresh" => Route::SchemaRefresh,
                _ => return Err(ParseError::NotFound),
            },
            "views" => match rest {
                [name] => Route::CustomView { name: name.clone() },
                _ => return Err(ParseError::NotFound),
            },
            table => match rest {
                [] => Route::List {
                    table: table.to_owned(),
                },
                [new] if new == "new" => Route::New {
                    table: table.to_owned(),
                },
                [pk] => Route::Row {
                    table: table.to_owned(),
                    pk: pk.clone(),
                },
                // The `actions` reservation as a SECOND segment wins over the
                // edit/delete literals: a record whose key is `actions` is
                // unreachable on those routes (see the module doc).
                [actions, action] if actions == "actions" => Route::BulkAction {
                    table: table.to_owned(),
                    action: action.clone(),
                },
                [pk, edit] if edit == "edit" => Route::Edit {
                    table: table.to_owned(),
                    pk: pk.clone(),
                },
                [pk, delete] if delete == "delete" => Route::Delete {
                    table: table.to_owned(),
                    pk: pk.clone(),
                },
                [pk, actions, action] if actions == "actions" => Route::RowAction {
                    table: table.to_owned(),
                    pk: pk.clone(),
                    action: action.clone(),
                },
                _ => return Err(ParseError::NotFound),
            },
        },
    };
    Ok(ParsedPath::Route(route))
}

/// Percent-decodes one raw path segment after validating every `%` escape.
///
/// `percent-encoding` passes malformed escapes through literally, so each `%`
/// is first checked to be followed by two ASCII hex digits
/// ([`ParseError::BadPercent`]); decoded bytes that are not UTF-8 are
/// [`ParseError::BadUtf8`].
fn decode_segment(raw: &str) -> Result<String, ParseError> {
    let mut bytes = raw.as_bytes().iter();
    while let Some(byte) = bytes.next() {
        if *byte == b'%' {
            let high = bytes.next().ok_or(ParseError::BadPercent)?;
            let low = bytes.next().ok_or(ParseError::BadPercent)?;
            if !high.is_ascii_hexdigit() || !low.is_ascii_hexdigit() {
                return Err(ParseError::BadPercent);
            }
        }
    }
    percent_encoding::percent_decode_str(raw)
        .decode_utf8()
        .map(std::borrow::Cow::into_owned)
        .map_err(|_| ParseError::BadUtf8)
}

/// Whether a decoded segment is unsafe: empty, a dot segment or containing a
/// control character (NUL, CR/LF, ...) - the traversal and header-injection
/// guard.
fn is_forbidden(segment: &str) -> bool {
    segment.is_empty() || segment == "." || segment == ".." || segment.chars().any(char::is_control)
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
    fn edit_route_parses() {
        assert_eq!(
            route("/users/42/edit"),
            Some(Route::Edit {
                table: "users".to_owned(),
                pk: "42".to_owned(),
            })
        );
    }

    #[test]
    fn custom_view_route_parses() {
        assert_eq!(
            route("/views/reports"),
            Some(Route::CustomView {
                name: "reports".to_owned(),
            })
        );
        assert_eq!(
            route("/views/my%20report"),
            Some(Route::CustomView {
                name: "my report".to_owned(),
            })
        );
        assert_eq!(parse_error("/views"), ParseError::NotFound);
        assert_eq!(parse_error("/views/a/b"), ParseError::NotFound);
    }

    #[test]
    fn row_action_route_parses() {
        assert_eq!(
            route("/users/42/actions/refund"),
            Some(Route::RowAction {
                table: "users".to_owned(),
                pk: "42".to_owned(),
                action: "refund".to_owned(),
            })
        );
        assert_eq!(
            route("/users/1~2/actions/send%20mail"),
            Some(Route::RowAction {
                table: "users".to_owned(),
                pk: "1~2".to_owned(),
                action: "send mail".to_owned(),
            })
        );
        assert_eq!(parse_error("/users/42/actions"), ParseError::NotFound);
        assert_eq!(parse_error("/users/42/actions/a/b"), ParseError::NotFound);
    }

    #[test]
    fn bulk_action_route_parses() {
        assert_eq!(
            route("/users/actions/archive"),
            Some(Route::BulkAction {
                table: "users".to_owned(),
                action: "archive".to_owned(),
            })
        );
    }

    #[test]
    fn the_actions_segment_is_reserved_before_edit_and_delete() {
        // `/users/actions/edit` is the bulk action `edit`, not the edit form of
        // the record whose primary key is the literal `actions`.
        assert_eq!(
            route("/users/actions/edit"),
            Some(Route::BulkAction {
                table: "users".to_owned(),
                action: "edit".to_owned(),
            })
        );
        assert_eq!(
            route("/users/42/edit"),
            Some(Route::Edit {
                table: "users".to_owned(),
                pk: "42".to_owned(),
            })
        );
        assert_eq!(
            route("/users/actions"),
            Some(Route::Row {
                table: "users".to_owned(),
                pk: "actions".to_owned(),
            })
        );
    }

    #[test]
    fn bulk_action_is_post_only() {
        let bulk = Route::BulkAction {
            table: "users".to_owned(),
            action: "archive".to_owned(),
        };
        assert!(bulk.allows(&Method::POST));
        assert!(!bulk.allows(&Method::GET));
    }

    #[test]
    fn a_trailing_slash_on_the_bulk_path_redirects() {
        assert_eq!(
            redirect("/users/actions/archive/").as_deref(),
            Some("/users/actions/archive")
        );
    }

    #[test]
    fn delete_route_parses() {
        assert_eq!(
            route("/users/42/delete"),
            Some(Route::Delete {
                table: "users".to_owned(),
                pk: "42".to_owned(),
            })
        );
    }

    #[test]
    fn write_routes_accept_post() {
        let new = Route::New {
            table: "users".to_owned(),
        };
        let row = Route::Row {
            table: "users".to_owned(),
            pk: "1".to_owned(),
        };
        let delete = Route::Delete {
            table: "users".to_owned(),
            pk: "1".to_owned(),
        };
        assert!(new.allows(&Method::POST));
        assert!(row.allows(&Method::POST));
        assert!(delete.allows(&Method::POST));
        assert!(!delete.allows(&Method::GET));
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
        assert!(!Route::AuditLogs.allows(&Method::POST));
    }
}
