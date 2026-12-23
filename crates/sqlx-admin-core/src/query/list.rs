//! List page orchestration: parameters -> SQL -> rows -> view model.

use sqlx::{PgPool, postgres::PgRow};

use crate::{
    config::AdminConfig,
    error::AdminError,
    introspect::{ColumnInfo, SchemaGraph, TableInfo},
    query::{
        SelectQuery,
        builder::sort_column,
        decode_row,
        keyset::{self, PageMode},
        params::{DEFAULT_PER_PAGE, ListParams, SortDir},
        primary_key::PrimaryKey,
    },
    response::AdminResponse,
    ui::templates::{
        ActionView, BulkActionView, CellLink, CellView, ColumnHeader, ListPage, Pagination,
        RowView, nav_items, render,
    },
};

/// The empty-state body when filters or a search narrow the page.
const EMPTY_FILTERED: &str = "No rows match your search or filters. Clear them to see every row.";
/// The empty-state body for a table with no rows at all.
const EMPTY_TABLE: &str = "This table is empty.";
/// Above this planner estimate the exact `COUNT(*)` is skipped.
const APPROXIMATE_COUNT_THRESHOLD: u64 = 100_000;
/// Beyond this many rows into the result a page switches to keyset (D-11).
pub(crate) const DEEP_PAGE_THRESHOLD: u64 = 10_000;

/// The request-derived inputs of a list page.
#[derive(Clone, Copy)]
pub struct ListRequest<'a> {
    /// The raw query string, preserved verbatim for page links.
    pub raw_query: Option<&'a str>,
    /// The signed CSRF token of this request.
    pub csrf_token: &'a str,
}

/// How trustworthy the row total is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    /// An exact `COUNT(*)` of the filtered set.
    Exact(u64),
    /// The planner estimate, rendered with `~`.
    Approximate(u64),
    /// No total at all (the keyset mode).
    Unknown,
}

/// Renders one list page of `table`.
///
/// Every identifier comes from the graph-owned `table`; the parameters are
/// already typed and bounded, and all values are bound by [`SelectQuery`].
/// `raw_query` is the request's query string, used verbatim to navigate pages
/// (values stay percent-encoded instead of being re-serialized).
///
/// # Errors
///
/// Returns [`AdminError::BadRequest`] for a parameter the graph or a column
/// type rejects, and [`AdminError::Database`] when a query fails.
pub async fn list_page(
    config: &AdminConfig,
    graph: &SchemaGraph,
    pool: &PgPool,
    table: &TableInfo,
    params: &ListParams,
    request: ListRequest<'_>,
) -> Result<AdminResponse, AdminError> {
    let ListRequest {
        raw_query,
        csrf_token,
    } = request;
    let mode = keyset::page_mode(
        params.page().get(),
        params.per_page().get(),
        params.after().is_some(),
        !table.primary_key().is_empty(),
    );
    let (rows, count) = match mode {
        PageMode::Offset => {
            let rows = offset_rows(pool, table, params, config).await?;
            let count = row_count(table, config, pool, params).await?;
            (rows, count)
        },
        PageMode::OffsetDeep | PageMode::Keyset => {
            let rows = match keyset::deep_page(pool, table, params, config.search_columns_value())
                .await?
            {
                Some(rows) => rows,
                None => offset_rows(pool, table, params, config).await?,
            };
            let count = table
                .estimated_rows()
                .map_or(Count::Unknown, Count::Approximate);
            (rows, count)
        },
    };

    let mut decoded = Vec::with_capacity(rows.len());
    for row in &rows {
        let mut values = decode_row(row)?;
        crate::mask::mask_cells(table, &mut values, config.masked_columns_value());
        // The renderer lookup runs after masking, so it never sees a masked
        // column's real value.
        let mut cells = values
            .into_iter()
            .zip(table.columns())
            .map(|(cell, column)| CellView::for_cell(config, table, column.name(), cell))
            .collect::<Vec<_>>();
        let key = row_primary_key(table, &cells);
        attach_pk_link(config, table, &mut cells);
        let key_text = key.as_ref().map(PrimaryKey::encode);
        let actions = key.map_or_else(Vec::new, |key| ActionView::for_row(config, table, &key));
        decoded.push(RowView {
            key: key_text,
            cells,
            actions,
        });
    }
    let has_actions = !table.primary_key().is_empty()
        && config
            .visible_row_actions_for(table.id().name())
            .next()
            .is_some();
    let filtered =
        params.search().is_some_and(|term| !term.is_empty()) || !params.filters().is_empty();
    let sort = sort_column(table, params)?;
    let cursor = if mode == PageMode::Offset {
        None
    } else {
        decoded
            .last()
            .and_then(|row| anchor_cursor(table, sort, &row.cells))
    };
    let paging = Paging::new(
        PageRequest {
            params,
            config,
            table,
            raw_query,
        },
        count,
        decoded.len(),
        cursor,
    );
    let empty_body = decoded.is_empty().then(|| {
        if paging.past_last_page {
            format!("Page {} is past the last page.", params.page().get())
        } else if filtered {
            EMPTY_FILTERED.to_owned()
        } else {
            EMPTY_TABLE.to_owned()
        }
    });

    let bulk_actions = BulkActionView::for_table(config, table);
    render(ListPage {
        base_path: config.base_path_value().to_owned(),
        csrf_token: csrf_token.to_owned(),
        nav_items: nav_items(config, graph, Some(table.id().name()), None),
        nav_is_empty: graph.is_empty(),
        table_name: table.id().name().to_owned(),
        headers: headers(table, Some(sort.name()), params.dir()),
        columns: table
            .columns()
            .iter()
            .map(|column| column.name().to_owned())
            .collect(),
        rows: decoded,
        has_actions,
        has_bulk: !bulk_actions.is_empty(),
        bulk_actions,
        empty_body,
        count_line: count_line(count, mode),
        search_value: search_is_useful(config, table)
            .then(|| params.search().unwrap_or_default().to_owned()),
        sort_value: params.sort().unwrap_or_default().to_owned(),
        dir_value: match params.dir() {
            SortDir::Asc => "asc",
            SortDir::Desc => "desc",
        },
        per_page: params.per_page().get(),
        clear_href: (!params.filters().is_empty())
            .then(|| format!("{}/{}", config.base_path_value(), table.id().name())),
        error: None,
        writable: !config.read_only_value(),
        pagination: paging.pagination(params.page().get(), count, mode),
        back_href: paging.back_href,
    })
}

/// Whether the search box can do anything for this table: a string column to
/// match, or configured search columns that exist in the table.
fn search_is_useful(config: &AdminConfig, table: &TableInfo) -> bool {
    let configured = config.search_columns_value();
    if configured.is_empty() {
        table
            .columns()
            .iter()
            .any(|column| crate::query::is_string_type(column.udt_name()))
    } else {
        configured.iter().any(|name| table.column(name).is_some())
    }
}

/// Column headers with the active sort's `aria-sort` state.
fn headers(table: &TableInfo, active: Option<&str>, dir: SortDir) -> Vec<ColumnHeader> {
    table
        .columns()
        .iter()
        .map(|column| ColumnHeader {
            name: column.name().to_owned(),
            aria_sort: if active == Some(column.name()) {
                match dir {
                    SortDir::Asc => "ascending",
                    SortDir::Desc => "descending",
                }
            } else {
                "none"
            },
        })
        .collect()
}

/// Re-renders the list page for a query string that did not parse: the 400
/// banner plus the submitted values in the toolbar.
///
/// # Errors
///
/// Returns [`AdminError::Internal`] when the template cannot render.
pub fn list_error_page(
    config: &AdminConfig,
    graph: &SchemaGraph,
    table: &TableInfo,
    request: ListRequest<'_>,
    error: &AdminError,
) -> Result<AdminResponse, AdminError> {
    let ListRequest {
        raw_query,
        csrf_token,
    } = request;
    let submitted = Submitted::parse(raw_query);
    let dir_value = match submitted.dir {
        SortDir::Asc => "asc",
        SortDir::Desc => "desc",
    };
    let mut response = render(ListPage {
        base_path: config.base_path_value().to_owned(),
        csrf_token: csrf_token.to_owned(),
        nav_items: nav_items(config, graph, Some(table.id().name()), None),
        nav_is_empty: graph.is_empty(),
        table_name: table.id().name().to_owned(),
        headers: headers(
            table,
            (!submitted.sort.is_empty()).then_some(submitted.sort.as_str()),
            submitted.dir,
        ),
        columns: table
            .columns()
            .iter()
            .map(|column| column.name().to_owned())
            .collect(),
        rows: Vec::new(),
        has_actions: false,
        bulk_actions: Vec::new(),
        has_bulk: false,
        empty_body: None,
        count_line: String::new(),
        search_value: search_is_useful(config, table).then_some(submitted.search),
        sort_value: submitted.sort,
        dir_value,
        per_page: submitted.per_page,
        clear_href: raw_query
            .unwrap_or_default()
            .contains("filter[")
            .then(|| format!("{}/{}", config.base_path_value(), table.id().name())),
        error: Some(error.public_message()),
        writable: !config.read_only_value(),
        back_href: None,
        pagination: None,
    })?;
    response.status = error.status_code();
    Ok(response)
}

/// The values a rejected query string still echoes into the toolbar.
struct Submitted {
    search: String,
    sort: String,
    dir: SortDir,
    per_page: u32,
}

impl Submitted {
    fn parse(raw: Option<&str>) -> Self {
        let mut submitted = Self {
            search: String::new(),
            sort: String::new(),
            dir: SortDir::Asc,
            per_page: DEFAULT_PER_PAGE,
        };
        let Ok(pairs) =
            serde_urlencoded::from_str::<Vec<(String, String)>>(raw.unwrap_or_default())
        else {
            return submitted;
        };
        for (key, value) in pairs {
            match key.as_str() {
                "q" => submitted.search = value,
                "sort" => submitted.sort = value,
                "dir" => {
                    if let Ok(dir) = SortDir::parse(&value) {
                        submitted.dir = dir;
                    }
                },
                "per_page" => {
                    if let Ok(size) = value.parse() {
                        submitted.per_page = size;
                    }
                },
                _ => {},
            }
        }
        submitted
    }
}

/// Runs the plain OFFSET page query.
async fn offset_rows(
    pool: &PgPool,
    table: &TableInfo,
    params: &ListParams,
    config: &AdminConfig,
) -> Result<Vec<PgRow>, AdminError> {
    let mut query = SelectQuery::new(table);
    query.with_search_columns(config.search_columns_value());
    query.with_params(params)?;
    query.fetch_all(pool).await
}

/// The row total: the estimate for big relations, an exact COUNT otherwise.
async fn row_count(
    table: &TableInfo,
    config: &AdminConfig,
    pool: &PgPool,
    params: &ListParams,
) -> Result<Count, AdminError> {
    match table.estimated_rows() {
        Some(estimate) if estimate > APPROXIMATE_COUNT_THRESHOLD => {
            Ok(Count::Approximate(estimate))
        },
        _ => {
            let mut counter = SelectQuery::count(table);
            counter.with_search_columns(config.search_columns_value());
            counter.with_params(params)?;
            Ok(Count::Exact(counter.fetch_count(pool).await?))
        },
    }
}

/// The count line above the grid.
fn count_line(count: Count, mode: PageMode) -> String {
    let base = match count {
        Count::Exact(1) => "1 row".to_owned(),
        Count::Exact(total) => format!("{total} rows"),
        Count::Approximate(estimate) => format!("~{estimate} rows"),
        Count::Unknown => String::new(),
    };
    match mode {
        PageMode::Offset => base,
        PageMode::OffsetDeep | PageMode::Keyset => {
            if base.is_empty() {
                "keyset mode".to_owned()
            } else {
                format!("{base} · keyset mode")
            }
        },
    }
}

/// The `Page {n}` / `Page {n} of ~{m}` label.
fn page_label(page: u64, count: Count, total_pages: u64, mode: PageMode) -> String {
    match (count, mode) {
        (Count::Approximate(_), PageMode::Offset) => format!("Page {page} of ~{total_pages}"),
        (Count::Exact(_) | Count::Approximate(_) | Count::Unknown, _) => format!("Page {page}"),
    }
}

/// The navigation state of one list page.
struct Paging {
    prev_href: Option<String>,
    next_href: Option<String>,
    back_href: Option<String>,
    past_last_page: bool,
    total_pages: u64,
}

/// The request state page navigation is derived from.
#[derive(Clone, Copy)]
struct PageRequest<'a> {
    params: &'a ListParams,
    config: &'a AdminConfig,
    table: &'a TableInfo,
    raw_query: Option<&'a str>,
}

impl Paging {
    fn new(
        request: PageRequest<'_>,
        count: Count,
        page_rows: usize,
        cursor: Option<String>,
    ) -> Self {
        let PageRequest {
            params,
            config,
            table,
            raw_query,
        } = request;
        let page = params.page().get();
        let per_page = u64::from(params.per_page().get());
        let offset = page.saturating_sub(1).saturating_mul(per_page);
        let page_is_full = u64::try_from(page_rows).is_ok_and(|rows| rows == per_page);
        let total_pages = match count {
            Count::Exact(total) | Count::Approximate(total) => total.div_ceil(per_page),
            Count::Unknown => page,
        };
        let past_last_page = match count {
            Count::Exact(total) | Count::Approximate(total) => page > 1 && offset >= total,
            Count::Unknown => page > 1 && page_rows == 0,
        };
        let prev_href =
            (page > 1).then(|| page_href(config, table, raw_query, page.saturating_sub(1)));
        let next_href = match cursor {
            Some(cursor) => Some(cursor_href(config, table, raw_query, &cursor)),
            None => match count {
                Count::Unknown => (!past_last_page && page_is_full)
                    .then(|| page_href(config, table, raw_query, page.saturating_add(1))),
                Count::Exact(_) | Count::Approximate(_) => (page < total_pages)
                    .then(|| page_href(config, table, raw_query, page.saturating_add(1))),
            },
        };
        let back_href = past_last_page.then(|| page_href(config, table, raw_query, 1));
        Self {
            prev_href,
            next_href,
            back_href,
            past_last_page,
            total_pages,
        }
    }

    fn pagination(&self, page: u64, count: Count, mode: PageMode) -> Option<Pagination> {
        let has_pagination = self.prev_href.is_some() || self.next_href.is_some();
        has_pagination.then(|| Pagination {
            page_label: page_label(page, count, self.total_pages, mode),
            prev_href: self.prev_href.clone(),
            next_href: self.next_href.clone(),
        })
    }
}

/// The list URL for another page, keeping every other query pair verbatim.
fn page_href(
    config: &AdminConfig,
    table: &TableInfo,
    raw_query: Option<&str>,
    page: u64,
) -> String {
    let mut parts: Vec<String> = raw_query
        .unwrap_or_default()
        .split('&')
        .filter(|part| {
            !part.is_empty() && !part.starts_with("page=") && !part.starts_with("after=")
        })
        .map(str::to_owned)
        .collect();
    parts.push(format!("page={page}"));
    format!(
        "{}/{}?{}",
        config.base_path_value(),
        table.id().name(),
        parts.join("&")
    )
}

/// The list URL continuing from `cursor`.
fn cursor_href(
    config: &AdminConfig,
    table: &TableInfo,
    raw_query: Option<&str>,
    cursor: &str,
) -> String {
    let mut parts: Vec<String> = raw_query
        .unwrap_or_default()
        .split('&')
        .filter(|part| {
            !part.is_empty() && !part.starts_with("page=") && !part.starts_with("after=")
        })
        .map(str::to_owned)
        .collect();
    parts.push(format!("after={cursor}"));
    format!(
        "{}/{}?{}",
        config.base_path_value(),
        table.id().name(),
        parts.join("&")
    )
}

/// The encoded cursor of one decoded row, when every key value is present.
fn anchor_cursor(table: &TableInfo, sort: &ColumnInfo, row: &[CellView]) -> Option<String> {
    let value = |name: &str| -> Option<Option<String>> {
        let index = table
            .columns()
            .iter()
            .position(|column| column.name() == name)?;
        let cell = row.get(index)?;
        Some(if cell.is_null {
            None
        } else {
            Some(cell.text.clone())
        })
    };
    let sort_value = value(sort.name())?;
    let mut keys = Vec::with_capacity(table.primary_key().len());
    for key in table.primary_key() {
        keys.push(value(key)??);
    }
    Some(keyset::Anchor::new(sort_value, keys).encode())
}

/// The primary key of one decoded row, when every key column is present and
/// not NULL.
fn row_primary_key(table: &TableInfo, cells: &[CellView]) -> Option<PrimaryKey> {
    let mut parts = Vec::with_capacity(table.primary_key().len());
    for key in table.primary_key() {
        let index = table
            .columns()
            .iter()
            .position(|column| column.name() == key)?;
        let cell = cells.get(index)?;
        if cell.is_null {
            return None;
        }
        parts.push(cell.text.clone());
    }
    Some(PrimaryKey::new(parts))
}

/// Links the first primary-key cell of one row to its detail page (D-10).
///
/// The href comes from the codec, never from template concatenation; a row
/// with a NULL key column stays unlinked.
fn attach_pk_link(config: &AdminConfig, table: &TableInfo, cells: &mut [CellView]) {
    let Some(key) = row_primary_key(table, cells) else {
        return;
    };
    let Some(first_key) = table.primary_key().first() else {
        return;
    };
    let Some(index) = table
        .columns()
        .iter()
        .position(|column| column.name() == first_key)
    else {
        return;
    };
    let label = format!("Open {} record {}", table.id().name(), key.encode());
    if let Some(cell) = cells.get_mut(index) {
        cell.link = Some(CellLink {
            href: key.href(config.base_path_value(), table.id().name()),
            label,
        });
    }
}
