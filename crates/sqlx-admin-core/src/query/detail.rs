//! Detail page orchestration: one record by primary key.

use sqlx::PgPool;

use crate::{
    config::AdminConfig,
    error::AdminError,
    introspect::{RelationKind, SchemaGraph, TableInfo},
    query::{SelectQuery, decode_row, parse_value, primary_key::PrimaryKey},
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

    let fields = table
        .columns()
        .iter()
        .zip(cells)
        .map(|(column, cell)| {
            let is_null = matches!(cell, crate::query::Cell::Null);
            DetailField {
                name: column.name().to_owned(),
                text: cell.to_string(),
                is_null,
                json: None,
                href: None,
                missing_parent: false,
            }
        })
        .collect();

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
