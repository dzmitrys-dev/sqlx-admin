//! Panel-wide configuration shared by both framework adapters.

use uuid::Uuid;

/// Configuration for one [`AdminPanel`](crate::AdminPanel).
///
/// The panel is usually mounted under a base path (for example `/admin`).
/// Adapters strip that prefix from the request path before dispatching
/// (D-10), and core renders it back into links and redirects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminConfig {
    base_path: String,
    allowed_schemas: Vec<String>,
    search_columns: Vec<String>,
    csrf_secret: Vec<u8>,
    read_only: bool,
    masked_columns: Vec<(String, String)>,
    include_tables: Vec<String>,
    exclude_tables: Vec<String>,
}

impl Default for AdminConfig {
    fn default() -> Self {
        Self {
            base_path: String::new(),
            allowed_schemas: vec!["public".to_owned()],
            search_columns: Vec::new(),
            csrf_secret: default_csrf_secret(),
            read_only: false,
            masked_columns: Vec::new(),
            include_tables: Vec::new(),
            exclude_tables: Vec::new(),
        }
    }
}

/// Per-process randomness: two `UUIDv4` drawings, no new dependency.
fn default_csrf_secret() -> Vec<u8> {
    let mut secret = Vec::with_capacity(32);
    secret.extend_from_slice(Uuid::new_v4().as_bytes());
    secret.extend_from_slice(Uuid::new_v4().as_bytes());
    secret
}

impl AdminConfig {
    /// Creates an empty configuration: no base path, framework defaults.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Restricts introspection to these PostgreSQL schemas.
    ///
    /// The default is `["public"]`; internal relations are excluded
    /// independently of this list. An empty list introspects nothing.
    #[must_use]
    pub fn allowed_schemas(mut self, schemas: impl Into<Vec<String>>) -> Self {
        self.allowed_schemas = schemas.into();
        self
    }

    /// The schemas introspection is allowed to read.
    #[must_use]
    pub fn allowed_schemas_value(&self) -> &[String] {
        &self.allowed_schemas
    }

    /// Restricts free-text search to these column names (D-08).
    ///
    /// The default is empty: search then spans every string-typed column of
    /// the table. A configured name the table does not have is skipped.
    #[must_use]
    pub fn search_columns(mut self, columns: impl Into<Vec<String>>) -> Self {
        self.search_columns = columns.into();
        self
    }

    /// The configured search columns, empty when search is unrestricted.
    #[must_use]
    pub fn search_columns_value(&self) -> &[String] {
        &self.search_columns
    }

    /// Sets the CSRF signing secret.
    ///
    /// The default is random per process, so issued tokens do not survive a
    /// restart; a stable secret keeps a browser's cookie valid across them.
    #[must_use]
    pub fn csrf_secret(mut self, secret: impl Into<Vec<u8>>) -> Self {
        self.csrf_secret = secret.into();
        self
    }

    /// The CSRF signing secret.
    #[must_use]
    pub fn csrf_secret_value(&self) -> &[u8] {
        &self.csrf_secret
    }

    /// Makes the panel read-only: every mutation is rejected in core with
    /// `403`, not merely hidden in the UI.
    #[must_use]
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Whether mutations are rejected.
    #[must_use]
    pub fn read_only_value(&self) -> bool {
        self.read_only
    }

    /// Marks `(table, column)` pairs whose values may never be written.
    ///
    /// Phase 4 rejects writes to them with `403`; display masking is a later
    /// security control.
    #[must_use]
    pub fn mask_columns(mut self, columns: impl Into<Vec<(String, String)>>) -> Self {
        self.masked_columns = columns.into();
        self
    }

    /// The masked `(table, column)` pairs.
    #[must_use]
    pub fn masked_columns_value(&self) -> &[(String, String)] {
        &self.masked_columns
    }

    /// Restricts introspection to these relation names.
    ///
    /// Empty (the default) means every relation in the allowed schemas. When
    /// set, only the listed relations enter the schema graph - and therefore
    /// the navigation, every URL and every query.
    #[must_use]
    pub fn include_tables(mut self, tables: impl Into<Vec<String>>) -> Self {
        self.include_tables = tables.into();
        self
    }

    /// Hides these relation names from introspection.
    ///
    /// Applied after the include list and on top of the always-hidden
    /// internal relations.
    #[must_use]
    pub fn exclude_tables(mut self, tables: impl Into<Vec<String>>) -> Self {
        self.exclude_tables = tables.into();
        self
    }

    /// The configured include list.
    #[must_use]
    pub fn included_tables_value(&self) -> &[String] {
        &self.include_tables
    }

    /// The configured exclude list.
    #[must_use]
    pub fn excluded_tables_value(&self) -> &[String] {
        &self.exclude_tables
    }

    /// Sets the mount base path, for example `/admin`.
    ///
    /// The value is normalized: it is split on `/`, empty segments are
    /// dropped and the remainder is re-joined behind a single leading slash.
    /// `"/admin/"`, `"admin"` and `"//admin"` all become `"/admin"`; `"/"`,
    /// `""` and a path of only slashes all become `""` - the panel is mounted
    /// at the root. The base path is never a routing input: adapters strip the
    /// mount prefix before dispatching (D-10), core only renders it into links.
    #[must_use]
    pub fn base_path(mut self, path: impl Into<String>) -> Self {
        let path = path.into();
        let segments: Vec<&str> = path
            .split('/')
            .filter(|segment| !segment.is_empty())
            .collect();
        self.base_path = if segments.is_empty() {
            String::new()
        } else {
            format!("/{}", segments.join("/"))
        };
        self
    }

    /// Returns the configured base path, empty when mounted at the root.
    #[must_use]
    pub fn base_path_value(&self) -> &str {
        &self.base_path
    }

    /// Strips the mount prefix from a full request path.
    ///
    /// Segment-boundary safe: the mount prefix only matches whole leading
    /// segments, so `/administrator` is not under `/admin`. Returns the path
    /// relative to the mount (`/` for the mount root itself, with or without a
    /// trailing slash), or `None` when the path is not under the mount. An
    /// empty base path mounts at the root and returns the path unchanged.
    #[must_use]
    pub fn strip_mount<'a>(&self, full_path: &'a str) -> Option<&'a str> {
        if self.base_path.is_empty() {
            return Some(full_path);
        }
        match full_path.strip_prefix(self.base_path.as_str()) {
            Some("") => Some("/"),
            Some(rest) if rest.starts_with('/') => Some(rest),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AdminConfig;

    /// The base path of a config built from `path`.
    fn normalized(path: &str) -> String {
        AdminConfig::new()
            .base_path(path)
            .base_path_value()
            .to_owned()
    }

    #[test]
    fn default_base_path_is_empty() {
        assert_eq!(AdminConfig::default().base_path_value(), "");
    }

    #[test]
    fn an_already_canonical_path_is_unchanged() {
        assert_eq!(normalized("/admin"), "/admin");
    }

    #[test]
    fn a_trailing_slash_is_removed() {
        assert_eq!(normalized("/admin/"), "/admin");
    }

    #[test]
    fn a_missing_leading_slash_is_added() {
        assert_eq!(normalized("admin"), "/admin");
    }

    #[test]
    fn the_root_collapses_to_empty() {
        assert_eq!(normalized("/"), "");
    }

    #[test]
    fn an_empty_path_stays_empty() {
        assert_eq!(normalized(""), "");
    }

    #[test]
    fn empty_segments_are_collapsed() {
        assert_eq!(normalized("//admin//panel//"), "/admin/panel");
    }

    #[test]
    fn strip_mount_at_the_root_returns_the_path_unchanged() {
        let config = AdminConfig::new();
        assert_eq!(config.strip_mount("/users"), Some("/users"));
        assert_eq!(config.strip_mount("//users"), Some("//users"));
    }

    #[test]
    fn strip_mount_removes_an_exact_prefix() {
        let config = AdminConfig::new().base_path("/admin");
        assert_eq!(config.strip_mount("/admin/users"), Some("/users"));
        assert_eq!(config.strip_mount("/admin/users/42"), Some("/users/42"));
    }

    #[test]
    fn strip_mount_maps_the_mount_root_to_slash() {
        let config = AdminConfig::new().base_path("/admin");
        assert_eq!(config.strip_mount("/admin"), Some("/"));
        assert_eq!(config.strip_mount("/admin/"), Some("/"));
    }

    #[test]
    fn strip_mount_keeps_a_double_slash_after_the_mount() {
        let config = AdminConfig::new().base_path("/admin");
        assert_eq!(config.strip_mount("/admin//users"), Some("//users"));
    }

    #[test]
    fn strip_mount_rejects_partial_segment_matches() {
        let config = AdminConfig::new().base_path("/admin");
        assert_eq!(config.strip_mount("/administrator"), None);
        assert_eq!(config.strip_mount("/adminx/users"), None);
        assert_eq!(config.strip_mount("/users"), None);
    }
}
