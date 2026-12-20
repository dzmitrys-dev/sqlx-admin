//! Panel-wide configuration shared by both framework adapters.

/// Configuration for one [`AdminPanel`](crate::AdminPanel).
///
/// The panel is usually mounted under a base path (for example `/admin`).
/// Adapters strip that prefix from the request path before dispatching
/// (D-10), and core renders it back into links and redirects.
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
