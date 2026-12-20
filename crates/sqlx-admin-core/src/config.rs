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
