//! Owned request DTO: the single input type of the core dispatcher.

use http::{HeaderMap, Method, header::COOKIE};

/// The largest request body an adapter reads into
/// [`AdminRequest::body_bytes`], in bytes (256 KiB).
///
/// This is the single limit both adapters use: Axum passes it to
/// `axum::body::to_bytes`, Actix configures its payload extractor with it. A
/// larger body is refused by the framework reader, and the adapter forwards an
/// empty body instead of failing the request. Response parity for over-limit
/// bodies is deferred to Phase 4, where bodies are actually used.
pub const MAX_BODY_BYTES: usize = 262_144;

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

impl AdminRequest {
    /// Builds a request from its parts, deriving cookie pairs from `headers`.
    ///
    /// Six arguments sit exactly at the clippy `too_many_arguments` threshold
    /// (`clippy.toml`): the seven DTO fields minus `cookies`, which are parsed
    /// here so every adapter derives them the same way (D-09).
    #[must_use]
    pub fn new(
        method: Method,
        path: impl Into<String>,
        query_string: Option<String>,
        headers: HeaderMap,
        body_bytes: Vec<u8>,
        actor: Option<AdminActor>,
    ) -> Self {
        let cookies = parse_cookie_pairs(&headers);
        Self {
            method,
            path: path.into(),
            query_string,
            headers,
            cookies,
            body_bytes,
            actor,
        }
    }
}

/// Parses every `Cookie` header into name/value pairs.
///
/// Each header is split on `;` and every fragment on its first `=`; both sides
/// are trimmed. Fragments without `=` or with an empty name are skipped, so a
/// malformed cookie never panics and never discards its neighbours.
#[must_use]
pub fn parse_cookie_pairs(headers: &HeaderMap) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for header in headers.get_all(COOKIE) {
        let Ok(text) = header.to_str() else {
            continue;
        };
        for fragment in text.split(';') {
            let Some((name, value)) = fragment.split_once('=') else {
                continue;
            };
            let name = name.trim();
            if name.is_empty() {
                continue;
            }
            pairs.push((name.to_owned(), value.trim().to_owned()));
        }
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::{AdminActor, AdminRequest, parse_cookie_pairs};
    use http::{HeaderMap, HeaderValue, Method, header::COOKIE};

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

    #[test]
    fn new_derives_cookie_pairs_from_headers() {
        let mut headers = HeaderMap::new();
        headers.insert(COOKIE, HeaderValue::from_static("session=abc; theme=dark"));
        let request = AdminRequest::new(Method::GET, "/users", None, headers, Vec::new(), None);
        assert_eq!(request.method, Method::GET);
        assert_eq!(request.path, "/users");
        assert_eq!(request.query_string, None);
        assert_eq!(
            request.cookies,
            vec![
                ("session".to_owned(), "abc".to_owned()),
                ("theme".to_owned(), "dark".to_owned()),
            ]
        );
        assert_eq!(request.body_bytes, [0_u8; 0]);
        assert_eq!(request.actor, None);
    }

    #[test]
    fn every_cookie_header_is_parsed_in_order() {
        let mut headers = HeaderMap::new();
        headers.append(COOKIE, HeaderValue::from_static("a=1"));
        headers.append(COOKIE, HeaderValue::from_static("b=2"));
        assert_eq!(
            parse_cookie_pairs(&headers),
            vec![
                ("a".to_owned(), "1".to_owned()),
                ("b".to_owned(), "2".to_owned()),
            ]
        );
    }

    #[test]
    fn malformed_cookie_fragments_are_skipped() {
        let mut headers = HeaderMap::new();
        headers.insert(
            COOKIE,
            HeaderValue::from_static(" a = 1 ; junk ; =nameless; b = 2 ;"),
        );
        assert_eq!(
            parse_cookie_pairs(&headers),
            vec![
                ("a".to_owned(), "1".to_owned()),
                ("b".to_owned(), "2".to_owned()),
            ]
        );
    }

    #[test]
    fn empty_headers_yield_no_cookies() {
        assert_eq!(
            parse_cookie_pairs(&HeaderMap::new()),
            Vec::<(String, String)>::new()
        );
    }
}
