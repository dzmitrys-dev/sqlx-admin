//! List page orchestration: parameters -> SQL -> rows -> view model.

use sqlx::PgPool;

use crate::{
    config::AdminConfig,
    error::AdminError,
    introspect::{RelationKind, SchemaGraph, TableInfo},
    query::{SelectQuery, decode_row, params::ListParams},
    response::AdminResponse,
    ui::templates::{CellView, ListPage, NavItem, render},
};

/// The empty-state body when filters or a search narrow the page.
const EMPTY_FILTERED: &str = "No rows match your search or filters. Clear them to see every row.";
/// The empty-state body for a table with no rows at all.
const EMPTY_TABLE: &str = "This table is empty.";

/// Renders one list page of `table`.
///
/// Every identifier comes from the graph-owned `table`; the parameters are
/// already typed and bounded, and all values are bound by [`SelectQuery`].
///
/// # Errors
///
/// Returns [`AdminError::BadRequest`] for a parameter the graph or a column
/// type rejects, and [`AdminError::Database`] when the query fails.
pub async fn list_page(
    config: &AdminConfig,
    graph: &SchemaGraph,
    pool: &PgPool,
    table: &TableInfo,
    params: &ListParams,
) -> Result<AdminResponse, AdminError> {
    let mut query = SelectQuery::new(table);
    query.with_search_columns(config.search_columns_value());
    query.with_params(params)?;
    let rows = query.fetch_all(pool).await?;

    let mut decoded = Vec::with_capacity(rows.len());
    for row in &rows {
        decoded.push(
            decode_row(row)?
                .into_iter()
                .map(CellView::from)
                .collect::<Vec<_>>(),
        );
    }
    let has_rows = !decoded.is_empty();
    let filtered =
        params.search().is_some_and(|term| !term.is_empty()) || !params.filters().is_empty();
    let count_line = format!("{} rows", rows.len());

    render(ListPage {
        base_path: config.base_path_value().to_owned(),
        nav_items: nav_items(config, graph, table.id().name()),
        nav_is_empty: graph.is_empty(),
        table_name: table.id().name().to_owned(),
        columns: table
            .columns()
            .iter()
            .map(|column| column.name().to_owned())
            .collect(),
        rows: decoded,
        has_rows,
        empty_body: if filtered {
            EMPTY_FILTERED
        } else {
            EMPTY_TABLE
        },
        count_line,
        page: params.page().get(),
        prev_href: None,
        next_href: None,
        has_pagination: false,
    })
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
