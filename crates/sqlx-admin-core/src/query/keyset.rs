//! Keyset pagination for deep pages: one OFFSET anchor probe, then a NULL-safe
//! predicate over (sort column, primary key).
//!
//! Row-comparison keyset (`(sort, pk) > ($1, $2)`) silently drops rows whose
//! sort column is NULL, so the predicate is split by the anchor's NULL-ness and
//! the order states `NULLS LAST` explicitly (RESEARCH Pitfall 8).

use sqlx::{PgPool, postgres::PgRow};

use crate::{
    error::AdminError,
    introspect::{ColumnInfo, TableInfo},
    query::{
        Bind, Cell, SelectQuery, SortDir, builder::sort_column, decode_row, params::ListParams,
        parse_value,
    },
};

use super::list::DEEP_PAGE_THRESHOLD;

/// How a list page is positioned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageMode {
    /// Plain OFFSET pagination.
    Offset,
    /// A deep page reached once by OFFSET; the next hop may key.
    OffsetDeep,
    /// Keyset navigation from a cursor.
    Keyset,
}

/// Decides the page mode (D-11): beyond the threshold a page is reached by one
/// OFFSET anchor probe, and subsequent hops follow a cursor.
#[must_use]
pub fn page_mode(page: u64, per_page: u32, has_cursor: bool, has_primary_key: bool) -> PageMode {
    if page.saturating_mul(u64::from(per_page)) <= DEEP_PAGE_THRESHOLD {
        PageMode::Offset
    } else if has_cursor && has_primary_key {
        PageMode::Keyset
    } else {
        PageMode::OffsetDeep
    }
}

/// The position a keyset page continues from: the sort value and the primary
/// key of the last row before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchor {
    sort: Option<String>,
    keys: Vec<String>,
}

impl Anchor {
    /// Creates an anchor from a sort value (text form, `None` for NULL) and the
    /// primary-key values in key order.
    #[must_use]
    pub fn new(sort: Option<String>, keys: Vec<String>) -> Self {
        Self { sort, keys }
    }

    /// Encodes the anchor as a URL-safe cursor.
    #[must_use]
    pub fn encode(&self) -> String {
        let mut parts = Vec::with_capacity(self.keys.len().saturating_add(1));
        match &self.sort {
            Some(value) => {
                let mut head = String::from("v");
                head.push_str(&encode_part(value));
                parts.push(head);
            },
            None => parts.push("n".to_owned()),
        }
        parts.extend(self.keys.iter().map(|key| encode_part(key)));
        parts.join("~")
    }

    /// Decodes a cursor produced by [`Anchor::encode`].
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::BadRequest`] when the cursor is malformed or does
    /// not carry exactly `key_count` key values.
    pub fn decode(raw: &str, key_count: usize) -> Result<Self, AdminError> {
        let invalid = || AdminError::BadRequest {
            message: "malformed page cursor".to_owned(),
        };
        let mut parts = raw.split('~');
        let head = parts.next().unwrap_or_default();
        let sort = if head == "n" {
            None
        } else if let Some(value) = head.strip_prefix('v') {
            Some(decode_part(value).ok_or_else(invalid)?)
        } else {
            return Err(invalid());
        };
        let mut keys = Vec::new();
        for part in parts {
            keys.push(decode_part(part).ok_or_else(invalid)?);
        }
        if keys.len() != key_count {
            return Err(invalid());
        }
        Ok(Self { sort, keys })
    }
}

/// Percent-encodes one cursor value.
fn encode_part(value: &str) -> String {
    percent_encoding::utf8_percent_encode(value, percent_encoding::NON_ALPHANUMERIC).to_string()
}

/// Percent-decodes one cursor value; `None` is invalid UTF-8.
fn decode_part(part: &str) -> Option<String> {
    percent_encoding::percent_decode_str(part)
        .decode_utf8()
        .ok()
        .map(std::borrow::Cow::into_owned)
}

/// Runs a deep page: one OFFSET anchor probe when there is no cursor, then the
/// keyset scan.
///
/// Returns `None` when the sort column's type cannot round-trip through the
/// cursor, so the caller can fall back to OFFSET without a count.
///
/// # Errors
///
/// Returns [`AdminError::BadRequest`] for an unsupported sort column or a
/// malformed cursor, and [`AdminError::Database`] when a query fails.
pub(crate) async fn deep_page(
    pool: &PgPool,
    table: &TableInfo,
    params: &ListParams,
    search_columns: &[String],
) -> Result<Option<Vec<PgRow>>, AdminError> {
    let sort = sort_column(table, params)?;
    let anchor = match params.after() {
        Some(raw) => Anchor::decode(raw, table.primary_key().len())?,
        None => match probe(pool, table, params, search_columns, sort).await? {
            Some(anchor) => anchor,
            None => return Ok(Some(Vec::new())),
        },
    };
    if !anchor_supported(table, sort, &anchor) {
        return Ok(None);
    }
    keyset_rows(pool, table, params, search_columns, sort, &anchor)
        .await
        .map(Some)
}

/// One `OFFSET ... LIMIT 1` probe at the page boundary.
async fn probe(
    pool: &PgPool,
    table: &TableInfo,
    params: &ListParams,
    search_columns: &[String],
    sort: &ColumnInfo,
) -> Result<Option<Anchor>, AdminError> {
    // The anchor is the LAST row of the previous page: the keyset predicate is
    // strictly-after, so probing the page boundary itself would drop its first row.
    let boundary = params
        .page()
        .get()
        .saturating_sub(1)
        .saturating_mul(u64::from(params.per_page().get()));
    let offset: i64 =
        boundary
            .saturating_sub(1)
            .try_into()
            .map_err(|_| AdminError::BadRequest {
                message: "page is too large".to_owned(),
            })?;
    let mut query = SelectQuery::new(table);
    query.with_search_columns(search_columns);
    query.push_predicates(params)?;
    push_order(&mut query, table, sort, params.dir());
    query.push_keyword(" LIMIT ");
    query.push_value(Bind::I64(1));
    query.push_keyword(" OFFSET ");
    query.push_value(Bind::I64(offset));
    let rows = query.fetch_all(pool).await?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let cells = decode_row(row)?;
    Ok(anchor_from_cells(table, sort, &cells))
}

/// Whether the anchor's values can be bound back to their columns.
fn anchor_supported(table: &TableInfo, sort: &ColumnInfo, anchor: &Anchor) -> bool {
    let sort_ok = anchor
        .sort
        .as_ref()
        .is_none_or(|value| parse_value(sort, value).is_ok());
    let keys_ok = table
        .primary_key()
        .iter()
        .zip(&anchor.keys)
        .all(|(key, value)| {
            table
                .column(key)
                .is_some_and(|column| parse_value(column, value).is_ok())
        });
    sort_ok && keys_ok
}

/// The keyset page after `anchor`: the same search/filters, the NULL-safe
/// predicate, the keyset order and `LIMIT per_page`.
async fn keyset_rows(
    pool: &PgPool,
    table: &TableInfo,
    params: &ListParams,
    search_columns: &[String],
    sort: &ColumnInfo,
    anchor: &Anchor,
) -> Result<Vec<PgRow>, AdminError> {
    let mut query = SelectQuery::new(table);
    query.with_search_columns(search_columns);
    let has_where = query.push_predicates(params)?;
    query.push_keyword(if has_where { " AND (" } else { " WHERE (" });
    push_predicate(&mut query, table, sort, params.dir(), anchor)?;
    query.push_keyword(")");
    push_order(&mut query, table, sort, params.dir());
    query.push_keyword(" LIMIT ");
    query.push_value(Bind::I64(i64::from(params.per_page().get())));
    query.fetch_all(pool).await
}

/// The `ORDER BY` shared by the probe and the keyset page.
fn push_order(query: &mut SelectQuery<'_>, table: &TableInfo, sort: &ColumnInfo, dir: SortDir) {
    query.push_keyword(" ORDER BY ");
    query.push_column(sort);
    query.push_keyword(match dir {
        SortDir::Asc => " ASC NULLS LAST",
        SortDir::Desc => " DESC NULLS LAST",
    });
    for key in table.primary_key() {
        if let Some(column) = table.column(key) {
            query.push_keyword(", ");
            query.push_column(column);
            query.push_keyword(" ASC");
        }
    }
}

/// The NULL-safe predicate: rows strictly after `anchor` in the keyset order.
fn push_predicate(
    query: &mut SelectQuery<'_>,
    table: &TableInfo,
    sort: &ColumnInfo,
    dir: SortDir,
    anchor: &Anchor,
) -> Result<(), AdminError> {
    if let Some(value) = &anchor.sort {
        query.push_column(sort);
        query.push_keyword(match dir {
            SortDir::Asc => " > ",
            SortDir::Desc => " < ",
        });
        query.push_value(parse_value(sort, value)?);
        query.push_keyword(" OR (");
        query.push_column(sort);
        query.push_keyword(" = ");
        query.push_value(parse_value(sort, value)?);
        query.push_keyword(" AND ");
        push_key_comparison(query, table, &anchor.keys)?;
        query.push_keyword(") OR ");
        query.push_column(sort);
        query.push_keyword(" IS NULL");
        return Ok(());
    }
    query.push_column(sort);
    query.push_keyword(" IS NULL AND ");
    push_key_comparison(query, table, &anchor.keys)
}

/// `(pk1, pk2) > ($n, $m)` with one bind per key column, in key order.
fn push_key_comparison(
    query: &mut SelectQuery<'_>,
    table: &TableInfo,
    anchor_keys: &[String],
) -> Result<(), AdminError> {
    let key_columns: Vec<&ColumnInfo> = table
        .primary_key()
        .iter()
        .filter_map(|key| table.column(key))
        .collect();
    if key_columns.is_empty() || key_columns.len() != anchor_keys.len() {
        return Err(AdminError::Internal {
            message: "the keyset cursor does not match the primary key".to_owned(),
        });
    }
    let binds = key_columns
        .iter()
        .zip(anchor_keys)
        .map(|(column, raw)| parse_value(column, raw))
        .collect::<Result<Vec<_>, _>>()?;
    query.push_keyword("(");
    for (index, column) in key_columns.iter().enumerate() {
        if index > 0 {
            query.push_keyword(", ");
        }
        query.push_column(column);
    }
    query.push_keyword(") > (");
    for (index, bind) in binds.into_iter().enumerate() {
        if index > 0 {
            query.push_keyword(", ");
        }
        query.push_value(bind);
    }
    query.push_keyword(")");
    Ok(())
}

/// Extracts the anchor (sort value and keys) from one decoded row.
fn anchor_from_cells(table: &TableInfo, sort: &ColumnInfo, cells: &[Cell]) -> Option<Anchor> {
    let value = |name: &str| -> Option<Option<String>> {
        let index = table
            .columns()
            .iter()
            .position(|column| column.name() == name)?;
        let cell = cells.get(index)?;
        Some(match cell {
            Cell::Null => None,
            other => Some(other.to_string()),
        })
    };
    let sort_value = value(sort.name())?;
    let mut keys = Vec::with_capacity(table.primary_key().len());
    for key in table.primary_key() {
        keys.push(value(key)??);
    }
    Some(Anchor::new(sort_value, keys))
}
