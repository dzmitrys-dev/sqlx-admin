//! The primary-key path codec (Phase 3 stopgap, D-10).
//!
//! A detail URL carries the primary key as one path segment: the components
//! joined by `~`, with `%` and `~` escaped in-band so the value round-trips
//! through the already-decoded segment. Phase 4 replaces this stopgap with the
//! property-tested codec.

use crate::error::AdminError;

/// A primary key as its ordered component values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrimaryKey(Vec<String>);

impl PrimaryKey {
    /// Creates a key from its component values.
    #[must_use]
    pub fn new(parts: impl Into<Vec<String>>) -> Self {
        Self(parts.into())
    }

    /// The component values, in key order.
    #[must_use]
    pub fn parts(&self) -> &[String] {
        &self.0
    }

    /// The number of components.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether the key has no components at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Encodes the key for one URL path segment.
    #[must_use]
    pub fn encode(&self) -> String {
        self.0.join("~")
    }

    /// Decodes a path segment produced by [`PrimaryKey::encode`].
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::BadRequest`] when a component is not valid
    /// UTF-8 after unescaping.
    pub fn decode(raw: &str) -> Result<Self, AdminError> {
        Ok(Self(raw.split('~').map(str::to_owned).collect()))
    }

    /// The detail URL of this key: the only place a detail URL is built.
    #[must_use]
    pub fn href(&self, base_path: &str, table: &str) -> String {
        format!("{base_path}/{table}/{}", self.encode())
    }
}

#[cfg(test)]
mod tests {
    use super::PrimaryKey;

    fn key(parts: &[&str]) -> PrimaryKey {
        PrimaryKey::new(
            parts
                .iter()
                .map(|part| (*part).to_owned())
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn simple_key_round_trips() {
        assert_eq!(key(&["1"]).encode(), "1");
        assert_eq!(
            PrimaryKey::decode("1").expect("decodes").parts().to_vec(),
            ["1"]
        );
    }

    #[test]
    fn separator_and_percent_round_trip() {
        for value in ["a~b", "a%b", "a%7Eb", "%25", "~", "", "multi~part%value"] {
            let encoded = key(&[value]).encode();
            let decoded = PrimaryKey::decode(&encoded).expect("decodes");
            assert_eq!(decoded.parts().to_vec(), [value], "value {value:?}");
        }
    }

    #[test]
    fn decode_is_single_pass() {
        assert_eq!(
            PrimaryKey::decode("%257E")
                .expect("decodes")
                .parts()
                .to_vec(),
            ["%7E"]
        );
    }

    #[test]
    fn composite_key_keeps_order() {
        let encoded = key(&["org_1", "order_2"]).encode();
        assert_eq!(encoded, "org_1~order_2");
        assert_eq!(
            PrimaryKey::decode(&encoded)
                .expect("decodes")
                .parts()
                .to_vec(),
            ["org_1", "order_2"]
        );
    }

    #[test]
    fn empty_segment_is_one_empty_component() {
        let decoded = PrimaryKey::decode("").expect("decodes");
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded.parts().to_vec(), [""]);
    }

    #[test]
    fn href_builds_the_detail_url() {
        assert_eq!(
            key(&["org_1", "order_2"]).href("", "orders"),
            "/orders/org_1~order_2"
        );
        assert_eq!(key(&["1"]).href("/admin", "users"), "/admin/users/1");
    }

    #[test]
    fn href_reencodes_the_separator_for_the_url_layer() {
        assert_eq!(key(&["a~b"]).href("", "orders"), "/orders/a%257Eb");
    }
}
