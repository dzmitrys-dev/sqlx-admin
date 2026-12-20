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

#[cfg(test)]
mod tests {
    use super::{AdminActor, AdminRequest};
    use http::{HeaderMap, Method};

    #[test]
    fn actor_exposes_its_id() {
        let actor = AdminActor::new("admin@acme.com");
        assert_eq!(actor.id(), "admin@acme.com");
    }

    #[test]
    fn request_carries_all_seven_fields() {
        let request = AdminRequest {
            method: Method::POST,
            path: "/users/42".to_owned(),
            query_string: Some("page=2".to_owned()),
            headers: HeaderMap::new(),
            cookies: vec![("session".to_owned(), "abc".to_owned())],
            body_bytes: b"name=ada".to_vec(),
            actor: Some(AdminActor::new("admin@acme.com")),
        };
        let clone = request.clone();
        assert_eq!(clone.method, Method::POST);
        assert_eq!(clone.path, "/users/42");
        assert_eq!(clone.query_string.as_deref(), Some("page=2"));
        assert_eq!(
            clone.cookies,
            vec![("session".to_owned(), "abc".to_owned())]
        );
        assert_eq!(clone.body_bytes, b"name=ada".to_vec());
        assert_eq!(
            clone.actor.as_ref().map(AdminActor::id),
            Some("admin@acme.com")
        );
        assert!(format!("{request:?}").contains("AdminRequest"));
    }
}
