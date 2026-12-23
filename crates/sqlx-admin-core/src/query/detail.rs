//! Detail page orchestration: one record by primary key.

use sqlx::PgPool;

use crate::{
    config::AdminConfig,
    error::AdminError,
    introspect::{ColumnInfo, ForeignKey, SchemaGraph, TableInfo},
    query::{Cell, SelectQuery, decode_row, parse_value, primary_key::PrimaryKey},
    response::AdminResponse,
    ui::templates::{ActionView, DetailField, DetailPage, nav_items, render},
};

/// The request-derived inputs of one detail page.
#[derive(Clone, Copy)]
pub struct DetailRequest<'a> {
    /// The PK path segment.
    pub pk_segment: &'a str,
    /// The signed CSRF token.
    pub csrf_token: &'a str,
    /// A banner message (for example a failed delete).
    pub error: Option<&'a str>,
}

/// Renders one record of `table`, addressed by the PK path segment.
///
/// The PK predicate and `LIMIT 1` are unconditional: a detail URL can never
/// read more than one record, and a relation without a primary key is rejected
/// before any SQL.
///
/// # Errors
///
/// Returns [`AdminError::BadRequest`] for a PK-less relation, a wrong component
/// count or an undecodable key value, [`AdminError::NotFound`] when no record
/// matches, and [`AdminError::Database`] when the query fails.
pub async fn detail_page(
    config: &AdminConfig,
    graph: &SchemaGraph,
    pool: &PgPool,
    table: &TableInfo,
    request: DetailRequest<'_>,
) -> Result<AdminResponse, AdminError> {
    let DetailRequest {
        pk_segment,
        csrf_token,
        error,
    } = request;
    if table.primary_key().is_empty() {
        return Err(AdminError::BadRequest {
            message: "the relation has no primary key".to_owned(),
        });
    }
    let key = PrimaryKey::decode(pk_segment)?;
    let Some(mut cells) = fetch_record(pool, table, &key).await? else {
        return Err(AdminError::NotFound {
            path: format!("{}/{}", table.id().name(), pk_segment),
        });
    };
    crate::mask::mask_cells(table, &mut cells, config.masked_columns_value());

    let mut fields: Vec<DetailField> = table
        .columns()
        .iter()
        .zip(&cells)
        .map(|(column, cell)| detail_field(config, table, column, cell))
        .collect();

    for foreign_key in table.foreign_keys() {
        resolve_foreign_key(config, graph, pool, table, foreign_key, &cells, &mut fields).await?;
    }

    render(DetailPage {
        base_path: config.base_path_value().to_owned(),
        csrf_token: csrf_token.to_owned(),
        error: error.map(str::to_owned),
        writable: !config.read_only_value(),
        edit_href: (!config.read_only_value()).then(|| {
            format!(
                "{}/{}/{}/edit",
                config.base_path_value(),
                table.id().name(),
                key.encode()
            )
        }),
        delete_action: (!config.read_only_value()).then(|| {
            format!(
                "{}/{}/{}/delete",
                config.base_path_value(),
                table.id().name(),
                key.encode()
            )
        }),
        nav_items: nav_items(config, graph, Some(table.id().name()), None),
        nav_is_empty: graph.is_empty(),
        table_name: table.id().name().to_owned(),
        relation_kind: table.kind().label(),
        primary_key: key.encode(),
        fields,
        actions: ActionView::for_row(config, table, &key),
        back_href: format!("{}/{}", config.base_path_value(), table.id().name()),
    })
}

/// Builds one detail field from its already-masked cell.
///
/// The renderer lookup runs on the masked cell, so a renderer never sees a
/// masked column's real value; `text`, `is_null` and `json` keep the default
/// rendering for every field without a renderer.
fn detail_field(
    config: &AdminConfig,
    table: &TableInfo,
    column: &ColumnInfo,
    cell: &Cell,
) -> DetailField {
    let json = match cell {
        Cell::Json(_) => serde_json::from_str::<serde_json::Value>(&cell.to_string())
            .ok()
            .and_then(|value| serde_json::to_string_pretty(&value).ok()),
        _ => None,
    };
    DetailField {
        name: column.name().to_owned(),
        text: cell.to_string(),
        is_null: matches!(cell, Cell::Null),
        json,
        href: None,
        missing_parent: false,
        html: config
            .field_renderer_for(table.id().name(), column.name())
            .map(|renderer| renderer.run(cell, table).to_string()),
    }
}

/// Fetches one record by primary key: the bound PK predicate and `LIMIT 1`
/// are unconditional, so this can never read more than one row.
///
/// # Errors
///
/// Returns [`AdminError::BadRequest`] when the key arity does not match the
/// relation's primary key, and [`AdminError::Database`] when the query fails.
pub(crate) async fn fetch_record(
    pool: &PgPool,
    table: &TableInfo,
    key: &PrimaryKey,
) -> Result<Option<Vec<Cell>>, AdminError> {
    if key.len() != table.primary_key().len() {
        return Err(AdminError::BadRequest {
            message: format!(
                "the primary key has {} components, expected {}",
                key.len(),
                table.primary_key().len()
            ),
        });
    }
    let mut query = SelectQuery::new(table);
    query.push_keyword(" WHERE ");
    for (index, (key_column, raw)) in table.primary_key().iter().zip(key.parts()).enumerate() {
        if index > 0 {
            query.push_keyword(" AND ");
        }
        let column = table
            .column(key_column)
            .ok_or_else(|| AdminError::Internal {
                message: format!("the primary-key column {key_column:?} is not in the graph"),
            })?;
        query.push_column(column);
        query.push_keyword(" = ");
        query.push_value(parse_value(column, raw)?);
    }
    query.push_keyword(" LIMIT 1");
    let rows = query.fetch_all(pool).await?;
    match rows.first() {
        Some(row) => Ok(Some(decode_row(row)?)),
        None => Ok(None),
    }
}

/// Resolves one foreign key of the shown record to a parent link or a missing
/// badge, attaching both to the first child-key field.
#[allow(clippy::too_many_arguments)]
async fn resolve_foreign_key(
    config: &AdminConfig,
    graph: &SchemaGraph,
    pool: &PgPool,
    table: &TableInfo,
    foreign_key: &ForeignKey,
    cells: &[Cell],
    fields: &mut [DetailField],
) -> Result<(), AdminError> {
    let Some(first_child_column) = foreign_key.columns().first() else {
        return Ok(());
    };
    let Some(field_index) = table
        .columns()
        .iter()
        .position(|column| column.name() == first_child_column)
    else {
        return Ok(());
    };
    let mut values = Vec::with_capacity(foreign_key.columns().len());
    for column_name in foreign_key.columns() {
        let Some(index) = table
            .columns()
            .iter()
            .position(|column| column.name() == column_name)
        else {
            return Ok(());
        };
        match cells.get(index) {
            Some(Cell::Null) | None => return Ok(()),
            Some(cell) => values.push(cell.to_string()),
        }
    }
    let Some(parent) = graph.table(foreign_key.parent().name()) else {
        return Ok(());
    };
    match resolve_parent(
        pool,
        parent,
        foreign_key,
        &values,
        config.masked_columns_value(),
    )
    .await?
    {
        Some((display, parent_key)) => {
            if let Some(field) = fields.get_mut(field_index) {
                field.text = display;
                field.href = Some(parent_key.href(config.base_path_value(), parent.id().name()));
            }
        },
        None => {
            if let Some(field) = fields.get_mut(field_index) {
                field.missing_parent = true;
            }
        },
    }
    Ok(())
}

/// Looks the parent row up by the referenced columns; returns its display text
/// and its primary key.
async fn resolve_parent(
    pool: &PgPool,
    parent: &TableInfo,
    foreign_key: &ForeignKey,
    values: &[String],
    masked: &[(String, String)],
) -> Result<Option<(String, PrimaryKey)>, AdminError> {
    let mut query = SelectQuery::new(parent);
    query.push_keyword(" WHERE ");
    for (index, (column_name, raw)) in foreign_key.parent_columns().iter().zip(values).enumerate() {
        if index > 0 {
            query.push_keyword(" AND ");
        }
        let Some(column) = parent.column(column_name) else {
            return Ok(None);
        };
        query.push_column(column);
        query.push_keyword(" = ");
        query.push_value(parse_value(column, raw)?);
    }
    query.push_keyword(" LIMIT 1");
    let rows = query.fetch_all(pool).await?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let mut cells = decode_row(row)?;
    crate::mask::mask_cells(parent, &mut cells, masked);

    let display = parent
        .display_column()
        .and_then(|column| {
            parent
                .columns()
                .iter()
                .position(|candidate| candidate.name() == column.name())
        })
        .and_then(|index| cells.get(index))
        .map(ToString::to_string)
        .unwrap_or_default();

    let mut key_parts = Vec::with_capacity(parent.primary_key().len());
    for key in parent.primary_key() {
        let Some(index) = parent
            .columns()
            .iter()
            .position(|column| column.name() == key)
        else {
            return Ok(None);
        };
        let Some(cell) = cells.get(index) else {
            return Ok(None);
        };
        if matches!(cell, Cell::Null) {
            return Ok(None);
        }
        key_parts.push(cell.to_string());
    }
    let text = if display.is_empty() {
        PrimaryKey::new(key_parts.clone()).encode()
    } else {
        display
    };
    Ok(Some((text, PrimaryKey::new(key_parts))))
}

#[cfg(test)]
mod tests {
    use super::detail_field;
    use crate::{
        config::AdminConfig,
        ext::{FieldRenderer, Html},
        introspect::{ColumnInfo, RelationKind, TableId, TableInfo},
        query::Cell,
    };

    /// One relation with a key and a maskable text column.
    fn table() -> TableInfo {
        TableInfo::new(
            TableId::new("public", "users"),
            RelationKind::Table,
            vec![
                ColumnInfo::new("id", "bigint", "int8", false, None, true, None),
                ColumnInfo::new("secret", "text", "text", true, None, false, None),
            ],
            vec!["id".to_owned()],
            Vec::new(),
            None,
        )
    }

    #[test]
    fn field_renderer_builds_the_detail_html_from_the_masked_cell() {
        let config = AdminConfig::new()
            .mask_columns(vec![("users".to_owned(), "secret".to_owned())])
            .field_renderer(FieldRenderer::new("users", "secret", |cell, _table| {
                Html::text(format!("seen {cell}"))
            }));
        let table = table();
        let column = table.column("secret").expect("the column is in the graph");
        let mut masked = vec![Cell::Int(1), Cell::Text("sentinel".to_owned())];
        crate::mask::mask_cells(&table, &mut masked, config.masked_columns_value());
        let cell = masked.get(1).expect("the masked cell exists");
        let field = detail_field(&config, &table, column, cell);
        let html = field.html.expect("the renderer applies");
        assert!(html.contains(crate::mask::MASK), "{html}");
        assert!(!html.contains("sentinel"), "{html}");
    }

    #[test]
    fn field_renderer_leaves_unregistered_detail_fields_unrendered() {
        let config = AdminConfig::new();
        let table = table();
        let column = table.column("secret").expect("the column is in the graph");
        let field = detail_field(&config, &table, column, &Cell::Text("ada".to_owned()));
        assert_eq!(field.html, None);
        assert_eq!(field.text, "ada");
    }
}
