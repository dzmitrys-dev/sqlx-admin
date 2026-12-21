//! Detail page orchestration: one record by primary key.

use sqlx::PgPool;

use crate::{
    config::AdminConfig,
    error::AdminError,
    introspect::{ForeignKey, RelationKind, SchemaGraph, TableInfo},
    query::{Cell, SelectQuery, decode_row, parse_value, primary_key::PrimaryKey},
    response::AdminResponse,
    ui::templates::{DetailField, DetailPage, NavItem, render},
};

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
    pk_segment: &str,
) -> Result<AdminResponse, AdminError> {
    if table.primary_key().is_empty() {
        return Err(AdminError::BadRequest {
            message: "the relation has no primary key".to_owned(),
        });
    }
    let key = PrimaryKey::decode(pk_segment)?;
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
    let Some(row) = rows.first() else {
        return Err(AdminError::NotFound {
            path: format!("{}/{}", table.id().name(), pk_segment),
        });
    };
    let cells = decode_row(row)?;

    let mut fields: Vec<DetailField> = table
        .columns()
        .iter()
        .zip(&cells)
        .map(|(column, cell)| {
            let is_null = matches!(cell, Cell::Null);
            let json = match cell {
                Cell::Json(_) => serde_json::from_str::<serde_json::Value>(&cell.to_string())
                    .ok()
                    .and_then(|value| serde_json::to_string_pretty(&value).ok()),
                _ => None,
            };
            DetailField {
                name: column.name().to_owned(),
                text: cell.to_string(),
                is_null,
                json,
                href: None,
                missing_parent: false,
            }
        })
        .collect();

    for foreign_key in table.foreign_keys() {
        resolve_foreign_key(config, graph, pool, table, foreign_key, &cells, &mut fields).await?;
    }

    render(DetailPage {
        base_path: config.base_path_value().to_owned(),
        nav_items: nav_items(config, graph, table.id().name()),
        nav_is_empty: graph.is_empty(),
        table_name: table.id().name().to_owned(),
        relation_kind: relation_kind(table.kind()),
        primary_key: key.encode(),
        fields,
        back_href: format!("{}/{}", config.base_path_value(), table.id().name()),
    })
}

/// The badge text for a relation kind.
fn relation_kind(kind: RelationKind) -> &'static str {
    match kind {
        RelationKind::Table => "table",
        RelationKind::View => "view",
        RelationKind::MaterializedView => "materialized view",
        RelationKind::ForeignTable => "foreign table",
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
    match resolve_parent(pool, parent, foreign_key, &values).await? {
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
    let cells = decode_row(row)?;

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

/// The sidebar entries for `graph`, marking `active` as the current relation.
fn nav_items(config: &AdminConfig, graph: &SchemaGraph, active: &str) -> Vec<NavItem> {
    graph
        .tables()
        .map(|table| NavItem {
            name: table.id().name().to_owned(),
            href: format!("{}/{}", config.base_path_value(), table.id().name()),
            is_view: matches!(
                table.kind(),
                RelationKind::View | RelationKind::MaterializedView
            ),
            is_active: table.id().name() == active,
        })
        .collect()
}
