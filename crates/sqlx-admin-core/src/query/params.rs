//! The typed list query: paging, sorting, search and filters.
//!
//! `serde_urlencoded` keeps bracketed keys flat (`filter[status]` arrives as
//! one key), so parsing is a single pass over `(String, String)` pairs. Every
//! value leaves this module inside a bounded newtype or a closed enum; the SQL
//! builder downstream treats them as data, never as identifiers.

use crate::error::AdminError;

/// Rows per page when the request does not ask for a specific size.
pub const DEFAULT_PER_PAGE: u32 = 25;
/// Hard upper bound on rows per page; larger requests are clamped to it.
pub const MAX_PER_PAGE: u32 = 100;

/// A 1-based page number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page(u64);

impl Page {
    /// Creates a page number; zero is rejected.
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::BadRequest`] when `value` is zero.
    pub fn new(value: u64) -> Result<Self, AdminError> {
        if value == 0 {
            return Err(AdminError::BadRequest {
                message: "page must be at least 1".to_owned(),
            });
        }
        Ok(Self(value))
    }

    /// The 1-based page number.
    #[must_use]
    pub fn get(self) -> u64 {
        self.0
    }
}

/// A page size, clamped to `1..=MAX_PER_PAGE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerPage(u32);

impl PerPage {
    /// Creates a page size: zero is rejected, larger values are clamped.
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::BadRequest`] when `value` is zero.
    pub fn new(value: u32) -> Result<Self, AdminError> {
        if value == 0 {
            return Err(AdminError::BadRequest {
                message: "per_page must be at least 1".to_owned(),
            });
        }
        Ok(Self(value.min(MAX_PER_PAGE)))
    }

    /// The effective page size.
    #[must_use]
    pub fn get(self) -> u32 {
        self.0
    }
}

/// Sort direction of a list query.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SortDir {
    /// Ascending, the default.
    #[default]
    Asc,
    /// Descending.
    Desc,
}

impl SortDir {
    /// Parses `asc` or `desc`.
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::BadRequest`] for any other value.
    pub fn parse(raw: &str) -> Result<Self, AdminError> {
        match raw {
            "asc" => Ok(Self::Asc),
            "desc" => Ok(Self::Desc),
            other => Err(AdminError::BadRequest {
                message: format!("dir must be asc or desc, got {other:?}"),
            }),
        }
    }

    /// The SQL keyword, padded so it can be concatenated into a clause.
    #[must_use]
    pub fn sql(self) -> &'static str {
        match self {
            Self::Asc => " ASC ",
            Self::Desc => " DESC ",
        }
    }
}

/// The comparison a filter applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterOp {
    /// Equality, the default for `filter[column]=value`.
    Eq,
    /// Case-insensitive substring match.
    Contains,
    /// Greater than.
    Gt,
    /// Less than.
    Lt,
    /// `IS NULL`; the submitted value is ignored.
    IsNull,
}

impl FilterOp {
    /// Parses the bracketed operator names.
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::BadRequest`] for any other value.
    pub fn parse(raw: &str) -> Result<Self, AdminError> {
        match raw {
            "contains" => Ok(Self::Contains),
            "gt" => Ok(Self::Gt),
            "lt" => Ok(Self::Lt),
            "isnull" => Ok(Self::IsNull),
            other => Err(AdminError::BadRequest {
                message: format!("unknown filter operator {other:?}"),
            }),
        }
    }
}

/// One requested filter: a column, an operator and the submitted value.
///
/// The column is still only a candidate: the SQL builder allowlists it
/// against the schema graph before it can become an identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    column: String,
    op: FilterOp,
    value: Option<String>,
}

impl Filter {
    /// Creates a filter request.
    #[must_use]
    pub fn new(column: impl Into<String>, op: FilterOp, value: Option<String>) -> Self {
        Self {
            column: column.into(),
            op,
            value,
        }
    }

    /// The requested column name, not yet allowlisted.
    #[must_use]
    pub fn column(&self) -> &str {
        &self.column
    }

    /// The comparison to apply.
    #[must_use]
    pub fn op(&self) -> FilterOp {
        self.op
    }

    /// The submitted value; `None` for [`FilterOp::IsNull`].
    #[must_use]
    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }
}

/// The parsed list query of one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListParams {
    page: Page,
    per_page: PerPage,
    sort: Option<String>,
    dir: SortDir,
    search: Option<String>,
    filters: Vec<Filter>,
    after: Option<String>,
}

impl Default for ListParams {
    fn default() -> Self {
        Self {
            page: Page(1),
            per_page: PerPage(DEFAULT_PER_PAGE),
            sort: None,
            dir: SortDir::Asc,
            search: None,
            filters: Vec::new(),
            after: None,
        }
    }
}

impl ListParams {
    /// Parses a raw query string; `None` and `""` yield the defaults.
    ///
    /// Unknown bare parameters are ignored. `sort` and `q` are carried
    /// verbatim - allowlisting the sort column happens against the schema
    /// graph later.
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::BadRequest`] for a malformed query string, an
    /// out-of-range `page`/`per_page`, an unknown `dir`, or a malformed filter
    /// key or operator.
    pub fn parse(raw: Option<&str>) -> Result<Self, AdminError> {
        let pairs: Vec<(String, String)> = serde_urlencoded::from_str(raw.unwrap_or_default())
            .map_err(|error| AdminError::BadRequest {
                message: format!("malformed query string: {error}"),
            })?;
        let mut params = Self::default();
        for (key, value) in pairs {
            match key.as_str() {
                "page" => params.page = Page::new(parse_u64("page", &value)?)?,
                "per_page" => {
                    params.per_page = PerPage::new(parse_u32("per_page", &value)?)?;
                },
                "sort" => params.sort = Some(value),
                "dir" => params.dir = SortDir::parse(&value)?,
                "q" => params.search = Some(value),
                "after" => params.after = Some(value),
                filter if filter.starts_with("filter[") => {
                    params.filters.push(parse_filter(filter, value)?);
                },
                // Unknown bare parameters are ignored on purpose.
                _ => {},
            }
        }
        Ok(params)
    }

    /// The requested page.
    #[must_use]
    pub fn page(&self) -> Page {
        self.page
    }

    /// The requested page size.
    #[must_use]
    pub fn per_page(&self) -> PerPage {
        self.per_page
    }

    /// The requested sort column, still un-allowlisted.
    #[must_use]
    pub fn sort(&self) -> Option<&str> {
        self.sort.as_deref()
    }

    /// The requested sort direction.
    #[must_use]
    pub fn dir(&self) -> SortDir {
        self.dir
    }

    /// The search term, carried verbatim (an empty term stays `Some("")`).
    #[must_use]
    pub fn search(&self) -> Option<&str> {
        self.search.as_deref()
    }

    /// The requested filters, in submission order.
    #[must_use]
    pub fn filters(&self) -> &[Filter] {
        &self.filters
    }

    /// The opaque keyset cursor, when the URL carries one.
    #[must_use]
    pub fn after(&self) -> Option<&str> {
        self.after.as_deref()
    }
}

/// Parses an unsigned 64-bit parameter, naming it in the error.
fn parse_u64(name: &str, value: &str) -> Result<u64, AdminError> {
    value.parse::<u64>().map_err(|_| AdminError::BadRequest {
        message: format!("{name} must be an unsigned integer, got {value:?}"),
    })
}

/// Parses an unsigned 32-bit parameter, naming it in the error.
fn parse_u32(name: &str, value: &str) -> Result<u32, AdminError> {
    value.parse::<u32>().map_err(|_| AdminError::BadRequest {
        message: format!("{name} must be an unsigned integer, got {value:?}"),
    })
}

/// Parses one `filter[column]` or `filter[column][op]` pair.
fn parse_filter(key: &str, value: String) -> Result<Filter, AdminError> {
    let malformed = || AdminError::BadRequest {
        message: format!("malformed filter parameter {key:?}"),
    };
    let inner = key
        .strip_prefix("filter[")
        .and_then(|inner| inner.strip_suffix(']'))
        .ok_or_else(malformed)?;
    let mut parts = inner.split("][");
    let column = parts
        .next()
        .filter(|column| !column.is_empty())
        .ok_or_else(malformed)?;
    let op = match parts.next() {
        Some(operator) => FilterOp::parse(operator)?,
        None => FilterOp::Eq,
    };
    if parts.next().is_some() {
        return Err(malformed());
    }
    let value = (op != FilterOp::IsNull).then_some(value);
    Ok(Filter::new(column, op, value))
}

#[cfg(test)]
mod tests {
    use super::{Filter, FilterOp, ListParams, MAX_PER_PAGE, SortDir};
    use crate::error::AdminError;

    fn parse(raw: &str) -> ListParams {
        ListParams::parse(Some(raw)).expect("the query must parse")
    }

    fn reject(raw: &str) -> AdminError {
        ListParams::parse(Some(raw)).expect_err("the query must be rejected")
    }

    #[test]
    fn absent_or_empty_query_yields_defaults() {
        for params in [
            ListParams::parse(None).expect("no query is valid"),
            parse(""),
        ] {
            assert_eq!(params.page().get(), 1);
            assert_eq!(params.per_page().get(), 25);
            assert_eq!(params.sort(), None);
            assert_eq!(params.dir(), SortDir::Asc);
            assert_eq!(params.search(), None);
            assert!(params.filters().is_empty());
        }
    }

    #[test]
    fn page_is_parsed_as_u64() {
        assert_eq!(parse("page=1").page().get(), 1);
        assert_eq!(parse("page=42").page().get(), 42);
    }

    #[test]
    fn page_zero_is_rejected() {
        assert!(matches!(reject("page=0"), AdminError::BadRequest { .. }));
    }

    #[test]
    fn page_garbage_and_overflow_are_rejected() {
        for raw in ["page=abc", "page=99999999999999999999999"] {
            assert!(
                matches!(reject(raw), AdminError::BadRequest { .. }),
                "{raw} must be a typed 400"
            );
        }
    }

    #[test]
    fn per_page_parses_and_defaults() {
        assert_eq!(parse("").per_page().get(), 25);
        assert_eq!(parse("per_page=10").per_page().get(), 10);
    }

    #[test]
    fn per_page_clamps_to_the_cap() {
        assert_eq!(parse("per_page=1000").per_page().get(), MAX_PER_PAGE);
    }

    #[test]
    fn per_page_zero_and_garbage_are_rejected() {
        for raw in ["per_page=0", "per_page=abc"] {
            assert!(
                matches!(reject(raw), AdminError::BadRequest { .. }),
                "{raw} must be a typed 400"
            );
        }
    }

    #[test]
    fn dir_defaults_to_asc_and_parses_both_values() {
        assert_eq!(parse("").dir(), SortDir::Asc);
        assert_eq!(parse("dir=asc").dir(), SortDir::Asc);
        assert_eq!(parse("dir=desc").dir(), SortDir::Desc);
    }

    #[test]
    fn dir_rejects_unknown_values() {
        assert!(matches!(
            reject("dir=sideways"),
            AdminError::BadRequest { .. }
        ));
    }

    #[test]
    fn dir_renders_its_sql_keyword() {
        assert_eq!(SortDir::Asc.sql(), " ASC ");
        assert_eq!(SortDir::Desc.sql(), " DESC ");
    }

    #[test]
    fn sort_is_carried_verbatim() {
        assert_eq!(parse("sort=email").sort(), Some("email"));
        assert_eq!(parse("").sort(), None);
    }

    #[test]
    fn search_is_carried_verbatim() {
        assert_eq!(parse("q=ada").search(), Some("ada"));
        assert_eq!(parse("q=").search(), Some(""));
        assert_eq!(parse("").search(), None);
    }

    #[test]
    fn filter_is_eq_by_default() {
        assert_eq!(
            parse("filter[status]=active").filters().to_vec(),
            [Filter::new(
                "status",
                FilterOp::Eq,
                Some("active".to_owned())
            )]
        );
    }

    #[test]
    fn filter_selects_the_contains_operator() {
        assert_eq!(
            parse("filter[email][contains]=acme").filters().to_vec(),
            [Filter::new(
                "email",
                FilterOp::Contains,
                Some("acme".to_owned())
            )]
        );
    }

    #[test]
    fn filter_selects_the_comparison_operators() {
        assert_eq!(
            parse("filter[age][gt]=18").filters().to_vec(),
            [Filter::new("age", FilterOp::Gt, Some("18".to_owned()))]
        );
        assert_eq!(
            parse("filter[age][lt]=65").filters().to_vec(),
            [Filter::new("age", FilterOp::Lt, Some("65".to_owned()))]
        );
    }

    #[test]
    fn filter_isnull_ignores_the_submitted_value() {
        assert_eq!(
            parse("filter[deleted_at][isnull]=1").filters().to_vec(),
            [Filter::new("deleted_at", FilterOp::IsNull, None)]
        );
    }

    #[test]
    fn filter_rejects_an_unknown_operator() {
        assert!(matches!(
            reject("filter[x][sideways]=1"),
            AdminError::BadRequest { .. }
        ));
    }

    #[test]
    fn filter_rejects_an_unterminated_key() {
        assert!(matches!(
            reject("filter[status"),
            AdminError::BadRequest { .. }
        ));
    }

    #[test]
    fn repeated_filters_keep_their_order() {
        assert_eq!(
            parse("filter[status]=a&filter[status]=b")
                .filters()
                .to_vec(),
            [
                Filter::new("status", FilterOp::Eq, Some("a".to_owned())),
                Filter::new("status", FilterOp::Eq, Some("b".to_owned())),
            ]
        );
    }

    #[test]
    fn unknown_bare_parameters_are_ignored() {
        let params = parse("utm=1&page=2");
        assert_eq!(params.page().get(), 2);
        assert!(params.filters().is_empty());
    }

    #[test]
    fn percent_encoded_values_are_decoded() {
        assert_eq!(parse("q=100%25").search(), Some("100%"));
    }
}
