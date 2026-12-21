//! The foreign-key lookup endpoint: graph-gated JSON choices for comboboxes.

use http::StatusCode;
use sqlx::PgPool;

use crate::{
    config::AdminConfig,
    error::AdminError,
    introspect::SchemaGraph,
    query::{ListParams, SelectQuery, decode_row, primary_key::row_primary_key},
    response::AdminResponse,
};

/// Rows returned by one lookup.
const LOOKUP_LIMIT: u32 = 20;

/// Answers `/api/fk-lookup/{table}?q=term` with `[{ "id", "label" }]`.
///
/// `id` is the encoded primary key of the parent row (the value a form stores),
/// `label` is its display column. Only the display column is searched, with the
/// shared escaped ILIKE path.
///
/// # Errors
///
/// Returns [`AdminError::NotFound`] for a table the graph does not own,
/// [`AdminError::BadRequest`] when the relation has no columns, and
/// [`AdminError::Database`] when the query fails.
pub async fn lookup(
    pool: &PgPool,
    config: &AdminConfig,
    graph: &SchemaGraph,
    table_name: &str,
    term: Option<&str>,
) -> Result<AdminResponse, AdminError> {
    let table = graph
        .table(table_name)
        .ok_or_else(|| AdminError::NotFound {
            path: format!("/api/fk-lookup/{table_name}"),
        })?;
    let display = table
        .display_column()
        .ok_or_else(|| AdminError::BadRequest {
            message: "the relation has no columns to display".to_owned(),
        })?;
    let encoded = percent_encoding::utf8_percent_encode(
        term.unwrap_or_default(),
        percent_encoding::NON_ALPHANUMERIC,
    );
    let params = ListParams::parse(Some(&format!("q={encoded}&per_page={LOOKUP_LIMIT}")))?;
    let mut query = SelectQuery::new(table);
    query.with_search_columns(&[display.name().to_owned()]);
    query.with_params(&params)?;
    let rows = query.fetch_all(pool).await?;

    let mut items = Vec::with_capacity(rows.len());
    for row in &rows {
        let mut cells = decode_row(row)?;
        crate::mask::mask_cells(table, &mut cells, config.masked_columns_value());
        let label = table
            .columns()
            .iter()
            .position(|column| column.name() == display.name())
            .and_then(|index| cells.get(index))
            .map(ToString::to_string)
            .unwrap_or_default();
        let id = row_primary_key(table, &cells).map_or_else(|| label.clone(), |key| key.encode());
        items.push(serde_json::json!({ "id": id, "label": label }));
    }
    Ok(AdminResponse::json(
        StatusCode::OK,
        serde_json::Value::Array(items),
    ))
}
