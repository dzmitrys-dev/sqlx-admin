//! Staged SQL assembly: the only place SQL text is built.
//!
//! Identifiers are pushed exclusively from graph-owned [`TableInfo`] and
//! [`ColumnInfo`] values, quoted by [`quote_ident`](crate::introspect::quote_ident);
//! every value goes through a bind. No request string is ever pushed as SQL.

use std::fmt;

use sqlx::{PgPool, Postgres, QueryBuilder, postgres::PgRow};

use crate::{
    error::AdminError,
    introspect::{ColumnInfo, TableInfo},
    query::{
        bind::{Bind, is_string_type, parse_value},
        decode::is_decodable,
        params::{Filter, FilterOp, ListParams},
    },
};

/// One SELECT under construction over one graph-owned relation.
pub struct SelectQuery<'a> {
    table: &'a TableInfo,
    builder: QueryBuilder<Postgres>,
    binds: Vec<Bind>,
    search_columns: Vec<String>,
}

impl<'a> SelectQuery<'a> {
    /// Starts a SELECT listing every column of `table`.
    ///
    /// Columns outside the decode matrix are selected as `"col"::text AS "col"`,
    /// so enums, arrays, ranges and unknown types always decode as text.
    #[must_use]
    pub fn new(table: &'a TableInfo) -> Self {
        let mut builder = QueryBuilder::<Postgres>::new("SELECT ");
        {
            let mut separated = builder.separated(", ");
            for column in table.columns() {
                separated.push(select_expression(column));
            }
        }
        builder.push(" FROM ").push(table.id().quoted());
        Self {
            table,
            builder,
            binds: Vec::new(),
            search_columns: Vec::new(),
        }
    }

    /// Sets the configured search columns (D-08): an empty list searches every
    /// string-typed column.
    pub fn with_search_columns(&mut self, columns: &[String]) -> &mut Self {
        self.search_columns = columns.to_vec();
        self
    }

    /// Applies search, filters, ordering and paging from `params`.
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::BadRequest`] for a filter or sort column the graph
    /// does not own, or a value that does not parse as its column's type.
    pub fn with_params(&mut self, params: &ListParams) -> Result<&mut Self, AdminError> {
        self.push_where(params)?;
        self.push_order(params)?;
        self.push_limit(params)?;
        Ok(self)
    }

    /// The recorded binds, in placeholder order.
    #[must_use]
    pub fn binds(&self) -> &[Bind] {
        &self.binds
    }

    /// Finishes the query: the SQL text with `$1..$n` placeholders and its binds.
    #[must_use]
    pub fn build(self) -> (String, Vec<Bind>) {
        (self.builder.into_string(), self.binds)
    }

    /// Runs the SELECT on `pool`.
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::Database`] when the query fails.
    pub async fn fetch_all(self, pool: &PgPool) -> Result<Vec<PgRow>, AdminError> {
        let mut builder = self.builder;
        Ok(builder.build().fetch_all(pool).await?)
    }

    /// Pushes `bind` into the builder and records it.
    fn push_bind(&mut self, bind: Bind) {
        match &bind {
            Bind::Bool(value) => {
                self.builder.push_bind(*value);
            },
            Bind::I16(value) => {
                self.builder.push_bind(*value);
            },
            Bind::I32(value) => {
                self.builder.push_bind(*value);
            },
            Bind::I64(value) => {
                self.builder.push_bind(*value);
            },
            Bind::F32(value) => {
                self.builder.push_bind(*value);
            },
            Bind::F64(value) => {
                self.builder.push_bind(*value);
            },
            Bind::Numeric(value) => {
                self.builder.push_bind(*value);
            },
            Bind::Uuid(value) => {
                self.builder.push_bind(*value);
            },
            Bind::Text(value) => {
                self.builder.push_bind(value.clone());
            },
            Bind::Date(value) => {
                self.builder.push_bind(*value);
            },
            Bind::Time(value) => {
                self.builder.push_bind(*value);
            },
            Bind::Timestamp(value) => {
                self.builder.push_bind(*value);
            },
            Bind::TimestampTz(value) => {
                self.builder.push_bind(*value);
            },
            Bind::Json(value) => {
                self.builder.push_bind(value.clone());
            },
        }
        self.binds.push(bind);
    }

    /// Pushes ` AND ` before every predicate but the first.
    fn separate(&mut self, first: &mut bool) {
        if *first {
            *first = false;
        } else {
            self.builder.push(" AND ");
        }
    }

    /// Columns search may touch: the configured ones the table has, or every
    /// string-typed column when nothing is configured (D-08).
    fn searchable_columns(&self) -> Vec<&'a ColumnInfo> {
        let table = self.table;
        if self.search_columns.is_empty() {
            return table
                .columns()
                .iter()
                .filter(|column| is_string_type(column.udt_name()))
                .collect();
        }
        self.search_columns
            .iter()
            .filter_map(|name| table.column(name))
            .collect()
    }

    /// Pushes the WHERE clause for search and filters, when any apply.
    fn push_where(&mut self, params: &ListParams) -> Result<(), AdminError> {
        let search = params.search().filter(|term| !term.is_empty());
        let has_search = search.is_some_and(|_| !self.searchable_columns().is_empty());
        if !has_search && params.filters().is_empty() {
            return Ok(());
        }
        self.builder.push(" WHERE ");
        let mut first = true;
        if let Some(term) = search {
            let columns = self.searchable_columns();
            if !columns.is_empty() {
                self.push_search(term, &columns);
                first = false;
            }
        }
        for filter in params.filters() {
            self.push_filter(filter, &mut first)?;
        }
        Ok(())
    }

    /// Pushes one parenthesized ILIKE disjunction; the wildcard escape is in
    /// the bound pattern and the SQL states the escape character explicitly.
    fn push_search(&mut self, term: &str, columns: &[&ColumnInfo]) {
        let pattern = format!("%{}%", escape_like(term));
        self.builder.push("(");
        for (index, column) in columns.iter().enumerate() {
            if index > 0 {
                self.builder.push(" OR ");
            }
            self.builder
                .push(column.quoted_name())
                .push("::text ILIKE ");
            self.push_bind(Bind::Text(pattern.clone()));
            self.builder.push(r" ESCAPE '\'");
        }
        self.builder.push(")");
    }

    /// Pushes one filter predicate, resolving the column through the graph.
    fn push_filter(&mut self, filter: &Filter, first: &mut bool) -> Result<(), AdminError> {
        let table = self.table;
        let column = table
            .column(filter.column())
            .ok_or_else(|| AdminError::BadRequest {
                message: format!("unknown filter column {:?}", filter.column()),
            })?;
        let (fragment, bind) = predicate(column, filter.op(), filter.value())?;
        self.separate(first);
        self.builder.push(column.quoted_name()).push(fragment);
        if let Some(bind) = bind {
            self.push_bind(bind);
            if filter.op() == FilterOp::Contains {
                self.builder.push(r" ESCAPE '\'");
            }
        }
        Ok(())
    }

    /// Pushes ORDER BY: the requested or default column, then the remaining
    /// primary-key columns as tiebreakers (D-07).
    fn push_order(&mut self, params: &ListParams) -> Result<(), AdminError> {
        let table = self.table;
        let primary = match params.sort() {
            Some(name) => table.column(name).ok_or_else(|| AdminError::BadRequest {
                message: format!("unknown sort column {name:?}"),
            })?,
            None => table
                .primary_key()
                .iter()
                .find_map(|key| table.column(key))
                .or_else(|| table.columns().first())
                .ok_or_else(|| AdminError::Internal {
                    message: "the relation has no columns to order by".to_owned(),
                })?,
        };
        self.builder
            .push(" ORDER BY ")
            .push(primary.quoted_name())
            .push(params.dir().sql());
        let mut ordered = vec![primary.name()];
        for key in table.primary_key() {
            if ordered.contains(&key.as_str()) {
                continue;
            }
            if let Some(column) = table.column(key) {
                self.builder
                    .push(", ")
                    .push(column.quoted_name())
                    .push(" ASC ");
                ordered.push(column.name());
            }
        }
        Ok(())
    }

    /// Pushes LIMIT/OFFSET as binds from the capped page size and the checked
    /// page offset.
    fn push_limit(&mut self, params: &ListParams) -> Result<(), AdminError> {
        let per_page = params.per_page().get();
        let limit = i64::from(per_page);
        let offset: i64 = params
            .page()
            .get()
            .saturating_sub(1)
            .saturating_mul(u64::from(per_page))
            .try_into()
            .map_err(|_| AdminError::BadRequest {
                message: "page is too large".to_owned(),
            })?;
        self.builder.push(" LIMIT ");
        self.push_bind(Bind::I64(limit));
        self.builder.push(" OFFSET ");
        self.push_bind(Bind::I64(offset));
        Ok(())
    }
}

/// Escapes the LIKE metacharacters so the term matches literally.
fn escape_like(term: &str) -> String {
    let mut escaped = String::with_capacity(term.len());
    for character in term.chars() {
        if matches!(character, '\\' | '%' | '_') {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

/// Renders one SELECT-list expression without ever concatenating raw SQL.
struct SelectExpression<'a> {
    column: &'a ColumnInfo,
}

impl fmt::Display for SelectExpression<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.column.quoted_name())?;
        if !is_decodable(self.column.udt_name()) {
            formatter.write_str("::text AS ")?;
            formatter.write_str(&self.column.quoted_name())?;
        }
        Ok(())
    }
}

/// The SELECT-list expression of one column: `"col"`, or `"col"::text AS "col"`
/// for every type outside the decode matrix.
fn select_expression(column: &ColumnInfo) -> SelectExpression<'_> {
    SelectExpression { column }
}

/// The SQL fragment and optional bind of one filter operator.
fn predicate(
    column: &ColumnInfo,
    op: FilterOp,
    raw: Option<&str>,
) -> Result<(&'static str, Option<Bind>), AdminError> {
    let raw_value = || {
        raw.ok_or_else(|| AdminError::BadRequest {
            message: format!("filter on {:?} needs a value", column.name()),
        })
    };
    match op {
        FilterOp::IsNull => Ok((" IS NULL", None)),
        FilterOp::Contains => Ok((
            "::text ILIKE ",
            Some(Bind::Text(format!("%{}%", escape_like(raw_value()?)))),
        )),
        FilterOp::Eq => {
            let bind = parse_value(column, raw_value()?)?;
            let fragment = if is_string_type(column.udt_name()) || !bind.is_text_fallback() {
                " = "
            } else {
                "::text = "
            };
            Ok((fragment, Some(bind)))
        },
        FilterOp::Gt | FilterOp::Lt => {
            let bind = parse_value(column, raw_value()?)?;
            if bind.is_text_fallback() && !is_string_type(column.udt_name()) {
                return Err(AdminError::BadRequest {
                    message: format!(
                        "comparison filters are not supported on type {:?}",
                        column.udt_name()
                    ),
                });
            }
            Ok((if op == FilterOp::Gt { " > " } else { " < " }, Some(bind)))
        },
    }
}
