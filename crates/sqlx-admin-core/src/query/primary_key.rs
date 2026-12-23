//! The primary-key path codec (Phase 3 stopgap, D-10).
//!
//! A detail URL carries the primary key as one path segment: the components
//! joined by `~`, with `%` and `~` escaped in-band so the value round-trips
//! through the already-decoded segment. Phase 4 replaces this stopgap with the
//! property-tested codec.

use crate::{error::AdminError, introspect::TableInfo, query::Cell};

/// The path-segment character set: unreserved characters stay literal, so the
/// codec keeps `~` as the separator while `%` is re-escaped for the URL layer.
const PATH_SEGMENT: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// Percent-encodes one path segment with the set shared by keys and action
/// names, so any registered name is safe in a URL.
#[must_use]
pub(crate) fn encode_segment(value: &str) -> String {
    percent_encoding::utf8_percent_encode(value, PATH_SEGMENT).to_string()
}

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
        self.0
            .iter()
            .map(|part| part.replace('%', "%25").replace('~', "%7E"))
            .collect::<Vec<_>>()
            .join("~")
    }

    /// Decodes a path segment produced by [`PrimaryKey::encode`].
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::BadRequest`] when a component carries an escape
    /// the codec never produces.
    pub fn decode(raw: &str) -> Result<Self, AdminError> {
        Ok(Self(
            raw.split('~')
                .map(decode_part)
                .collect::<Result<Vec<_>, _>>()?,
        ))
    }

    /// The detail URL of this key: the only place a detail URL is built.
    ///
    /// The codec output is percent-encoded once more for the URL, so the
    /// router's single decode hands the codec back its exact text.
    #[must_use]
    pub fn href(&self, base_path: &str, table: &str) -> String {
        let segment = encode_segment(&self.encode());
        format!("{base_path}/{table}/{segment}")
    }

    /// The URL of one row action on this record.
    ///
    /// The action name is one path segment and is percent-encoded like the
    /// key, so a registered name may contain any character.
    #[must_use]
    pub fn action_href(&self, base_path: &str, table: &str, action: &str) -> String {
        let segment = encode_segment(action);
        format!("{}/actions/{segment}", self.href(base_path, table))
    }
}

/// The primary key of one decoded row, when every key column is present and
/// non-NULL.
pub(crate) fn row_primary_key(table: &TableInfo, cells: &[Cell]) -> Option<PrimaryKey> {
    let mut parts = Vec::with_capacity(table.primary_key().len());
    for key in table.primary_key() {
        let index = table
            .columns()
            .iter()
            .position(|column| column.name() == key)?;
        let cell = cells.get(index)?;
        if matches!(cell, Cell::Null) {
            return None;
        }
        parts.push(cell.to_string());
    }
    Some(PrimaryKey::new(parts))
}

/// Decodes one component in a single left-to-right pass.
fn decode_part(part: &str) -> Result<String, AdminError> {
    let mut decoded = String::with_capacity(part.len());
    let mut characters = part.chars();
    while let Some(character) = characters.next() {
        if character != '%' {
            decoded.push(character);
            continue;
        }
        let escape: String = characters.by_ref().take(2).collect();
        match escape.as_str() {
            "25" => decoded.push('%'),
            "7E" => decoded.push('~'),
            _ => {
                return Err(AdminError::BadRequest {
                    message: "malformed primary key escape".to_owned(),
                });
            },
        }
    }
    Ok(decoded)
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

    #[test]
    fn the_codec_round_trips_for_every_generated_value() {
        // No proptest dependency: a deterministic LCG over the alphabet that
        // matters (% ~ _ alphanumerics and a multi-byte char) proves the same
        // property with zero new packages.
        const ALPHABET: [char; 6] = ['%', '~', 'a', '7', '_', 'я'];
        let mut seed: u64 = 0x5eed_1234;
        let mut next = || {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            seed
        };
        for _ in 0..256_usize {
            let component_count = usize::try_from(next().checked_rem(4).unwrap_or(0))
                .unwrap_or(0)
                .saturating_add(1);
            let mut parts = Vec::with_capacity(component_count);
            for _ in 0..component_count {
                let length = usize::try_from(next().checked_rem(9).unwrap_or(0)).unwrap_or(0);
                let mut part = String::new();
                for _ in 0..length {
                    let index = usize::try_from(next().checked_rem(6).unwrap_or(0)).unwrap_or(0);
                    if let Some(character) = ALPHABET.get(index) {
                        part.push(*character);
                    }
                }
                parts.push(part);
            }
            let key = PrimaryKey::new(parts);
            let encoded = key.encode();
            let decoded = PrimaryKey::decode(&encoded).expect("the codec accepts its own output");
            assert_eq!(decoded, key, "encoded {encoded:?}");
            assert_eq!(decoded.len(), key.len());
        }
    }
}
