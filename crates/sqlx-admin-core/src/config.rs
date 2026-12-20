//! Panel-wide configuration shared by both framework adapters.

/// Configuration for one [`AdminPanel`](crate::AdminPanel).
///
/// The panel is usually mounted under a base path (for example `/admin`).
/// Adapters strip that prefix from the request path before dispatching, and
/// core renders it back into links and redirects.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdminConfig {
    base_path: String,
}

impl AdminConfig {
    /// Creates an empty configuration: no base path, framework defaults.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the mount base path, for example `/admin`.
    ///
    /// The value is stored exactly as given; normalization lands with the
    /// adapter work.
    #[must_use]
    pub fn base_path(mut self, path: impl Into<String>) -> Self {
        self.base_path = path.into();
        self
    }

    /// Returns the configured base path, empty when mounted at the root.
    #[must_use]
    pub fn base_path_value(&self) -> &str {
        &self.base_path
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
}
