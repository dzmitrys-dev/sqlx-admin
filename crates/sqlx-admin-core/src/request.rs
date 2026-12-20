//! Owned request DTO: the single input type of the core dispatcher.

use http::{HeaderMap, Method};

/// The authenticated principal behind a request.
///
/// The embedding application owns authentication; an adapter middleware
/// injects the actor into the request before the panel sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminActor {
    id: String,
}

impl AdminActor {
    /// Creates an actor from any string-like identifier.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }

    /// Returns the actor identifier.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }
}

/// One HTTP request translated into framework-agnostic, fully owned data.
///
/// Adapters build it from their native request; core never holds a borrow into
/// the request, so nothing framework-specific crosses the boundary.
#[derive(Debug, Clone)]
pub struct AdminRequest {
    /// The HTTP method, for example `GET`.
    pub method: Method,
    /// The path relative to the panel mount point, starting with `/`.
    pub path: String,
    /// The raw query string, without the leading `?`.
    pub query_string: Option<String>,
    /// All request headers.
    pub headers: HeaderMap,
    /// Cookie name/value pairs.
    pub cookies: Vec<(String, String)>,
    /// The raw request body.
    pub body_bytes: Vec<u8>,
    /// The authenticated principal, when the embedding app provides one.
    pub actor: Option<AdminActor>,
}
