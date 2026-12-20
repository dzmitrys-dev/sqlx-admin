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
