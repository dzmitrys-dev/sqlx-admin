//! The framework-agnostic dispatcher every adapter calls into.

use crate::{
    config::AdminConfig,
    error::AdminError,
    request::AdminRequest,
    response::AdminResponse,
    route::{ParseError, ParsedPath, parse_path},
};

/// The admin panel: configuration plus the single dispatch entry point.
///
/// Adapters own exactly one instance and forward every request to
/// [`AdminPanel::handle`]; routing, rendering and error mapping all happen
/// here, so both frameworks observe identical behavior.
#[derive(Debug, Clone)]
pub struct AdminPanel {
    config: AdminConfig,
}

impl AdminPanel {
    /// Builds a panel from its configuration.
    #[must_use]
    pub fn new(config: AdminConfig) -> Self {
        Self { config }
    }

    /// Borrows the panel configuration.
    #[must_use]
    pub fn config(&self) -> &AdminConfig {
        &self.config
    }

    /// Dispatches one owned request to its handler.
    ///
    /// Returns the rendered response on success, or a typed [`AdminError`]
    /// that adapters turn into a response with [`AdminError::into_response`].
    pub fn handle(&self, request: AdminRequest) -> Result<AdminResponse, AdminError> {
        let AdminRequest { method, path, .. } = request;
        match parse_path(&path) {
            Ok(ParsedPath::Redirect(to)) => Ok(AdminResponse::redirect(&format!(
                "{}{to}",
                self.config.base_path_value()
            ))),
            Ok(ParsedPath::Route(route)) => {
                if !route.allows(&method) {
                    return Err(AdminError::MethodNotAllowed {
                        allowed: route.allowed_methods().to_vec(),
                    });
                }
                Err(AdminError::NotImplemented { route })
            },
            Err(ParseError::NotFound) => Err(AdminError::NotFound { path }),
            Err(other) => Err(AdminError::BadRequest {
                message: other.to_string(),
            }),
        }
    }
}
