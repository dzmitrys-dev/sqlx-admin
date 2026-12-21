//! Askama view models and the render-to-response bridge.
//!
//! Templates own all markup; the structs here only hand them precomputed,
//! already-escaped-by-Askama values. No database value is ever marked as
//! trusted HTML.

use askama::Template;
use http::StatusCode;

use crate::{error::AdminError, response::AdminResponse};

/// One sidebar navigation entry.
pub(crate) struct NavItem {
    /// Relation name as the catalog reports it.
    pub(crate) name: String,
    /// URL relative to the mount, base path included.
    pub(crate) href: String,
    /// Whether the relation is a view (or materialized view).
    pub(crate) is_view: bool,
    /// Whether this entry is the page's own relation.
    pub(crate) is_active: bool,
}

/// One rendered table cell.
pub(crate) struct CellView {
    /// The cell text exactly as decoded.
    pub(crate) text: String,
    /// Whether the value is SQL NULL (rendered muted with a title).
    pub(crate) is_null: bool,
    /// A link attached to this cell (the primary-key cell opens the record).
    pub(crate) link: Option<CellLink>,
}

/// A link rendered around one cell's text.
pub(crate) struct CellLink {
    /// The target URL, built by the primary-key codec.
    pub(crate) href: String,
    /// The accessible link label.
    pub(crate) label: String,
}

impl From<crate::query::Cell> for CellView {
    fn from(cell: crate::query::Cell) -> Self {
        let is_null = matches!(cell, crate::query::Cell::Null);
        Self {
            text: cell.to_string(),
            is_null,
            link: None,
        }
    }
}

/// The page shell: head, sidebar and main content block.
#[derive(Template)]
#[template(path = "layout.html")]
pub(crate) struct LayoutPage {
    /// The mount prefix every URL is built from.
    pub(crate) base_path: String,
    /// Sidebar entries in graph order.
    pub(crate) nav_items: Vec<NavItem>,
    /// Whether the sidebar has no entries at all.
    pub(crate) nav_is_empty: bool,
}

/// One sortable column header.
pub(crate) struct ColumnHeader {
    /// The column name.
    pub(crate) name: String,
    /// The `aria-sort` state of this header.
    pub(crate) aria_sort: &'static str,
}

/// The list page: one relation's rows as a grid.
#[derive(Template)]
#[template(path = "list.html")]
pub(crate) struct ListPage {
    /// The mount prefix every URL is built from.
    pub(crate) base_path: String,
    /// Sidebar entries in graph order.
    pub(crate) nav_items: Vec<NavItem>,
    /// Whether the sidebar has no entries at all.
    pub(crate) nav_is_empty: bool,
    /// The relation being listed.
    pub(crate) table_name: String,
    /// Column headers in catalog order, with their sort state.
    pub(crate) headers: Vec<ColumnHeader>,
    /// Column names for the filter picker.
    pub(crate) columns: Vec<String>,
    /// Decoded rows in query order.
    pub(crate) rows: Vec<Vec<CellView>>,
    /// The empty-state sentence, present only when the page returned no row.
    pub(crate) empty_body: Option<String>,
    /// The count line above the grid.
    pub(crate) count_line: String,
    /// The submitted search term, echoed into the form.
    pub(crate) search_value: String,
    /// The active sort column, echoed into the form.
    pub(crate) sort_value: String,
    /// The active sort direction (`asc` or `desc`).
    pub(crate) dir_value: &'static str,
    /// The effective page size.
    pub(crate) per_page: u32,
    /// Whether the request carried filters (drives `Clear filters`).
    pub(crate) has_filters: bool,
    /// Link to the unfiltered list.
    pub(crate) clear_href: String,
    /// Link back to the first page when the requested page is past the end.
    pub(crate) back_href: Option<String>,
    /// The pagination widget, present only when navigation is possible.
    pub(crate) pagination: Option<Pagination>,
}

/// The pagination widget of a list page.
pub(crate) struct Pagination {
    /// The `Page {n}` label, with the estimate when the count is approximate.
    pub(crate) page_label: String,
    /// Link to the previous page, when one exists.
    pub(crate) prev_href: Option<String>,
    /// Link to the next page, when one exists.
    pub(crate) next_href: Option<String>,
}

/// One field of the detail definition list.
pub(crate) struct DetailField {
    /// The column name.
    pub(crate) name: String,
    /// The rendered value text.
    pub(crate) text: String,
    /// Whether the value is SQL NULL.
    pub(crate) is_null: bool,
    /// Pretty-printed JSON when the value is JSON.
    pub(crate) json: Option<String>,
    /// Link to the FK parent record, when it resolved.
    pub(crate) href: Option<String>,
    /// Whether an FK parent was expected but not found.
    pub(crate) missing_parent: bool,
}

/// The detail page: one record as a definition list.
#[derive(Template)]
#[template(path = "detail.html")]
pub(crate) struct DetailPage {
    /// The mount prefix every URL is built from.
    pub(crate) base_path: String,
    /// Sidebar entries in graph order.
    pub(crate) nav_items: Vec<NavItem>,
    /// Whether the sidebar has no entries at all.
    pub(crate) nav_is_empty: bool,
    /// The relation being shown.
    pub(crate) table_name: String,
    /// The relation badge text.
    pub(crate) relation_kind: &'static str,
    /// The primary key, in its canonical text form.
    pub(crate) primary_key: String,
    /// The record's fields in catalog order.
    pub(crate) fields: Vec<DetailField>,
    /// Link back to the relation's list page.
    pub(crate) back_href: String,
}

/// Renders any Askama template into an HTML response.
///
/// # Errors
///
/// Returns [`AdminError::Internal`] when the template cannot render; the
/// diagnostic stays in the message for logging, never in the response body.
pub(crate) fn render(template: impl Template) -> Result<AdminResponse, AdminError> {
    let html = template.render().map_err(|error| AdminError::Internal {
        message: format!("template rendering failed: {error}"),
    })?;
    Ok(AdminResponse::html(StatusCode::OK, html))
}

#[cfg(test)]
mod tests {
    use super::{LayoutPage, ListPage, NavItem, render};

    fn cell(text: &str) -> super::CellView {
        super::CellView {
            text: text.to_owned(),
            is_null: false,
            link: None,
        }
    }

    fn nav(name: &str, is_view: bool) -> NavItem {
        NavItem {
            name: name.to_owned(),
            href: format!("/{name}"),
            is_view,
            is_active: false,
        }
    }

    fn layout_html(items: Vec<NavItem>) -> String {
        let page = LayoutPage {
            base_path: String::new(),
            nav_is_empty: items.is_empty(),
            nav_items: items,
        };
        let response = render(page).expect("the layout renders");
        body_text(response.body)
    }

    fn list_page(rows: Vec<Vec<super::CellView>>) -> ListPage {
        ListPage {
            base_path: String::new(),
            nav_items: Vec::new(),
            nav_is_empty: true,
            table_name: "users".to_owned(),
            headers: Vec::new(),
            columns: Vec::new(),
            rows,
            empty_body: None,
            count_line: "1 row".to_owned(),
            search_value: String::new(),
            sort_value: String::new(),
            dir_value: "asc",
            per_page: 25,
            has_filters: false,
            clear_href: "/users".to_owned(),
            back_href: None,
            pagination: None,
        }
    }

    /// Extracts the HTML body of a rendered response.
    fn body_text(body: crate::response::ResponseBody) -> String {
        match body {
            crate::response::ResponseBody::Html(text) => text,
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn sidebar_marks_relations() {
        let table_html = layout_html(vec![nav("users", false)]);
        assert!(table_html.contains("icon-table"));
        assert!(!table_html.contains("icon-eye"));
        assert!(!table_html.contains("badge"));

        let view_html = layout_html(vec![nav("active_users", true)]);
        assert!(view_html.contains("icon-eye"));
        assert!(!view_html.contains("icon-table"));
        assert!(view_html.contains("badge"));
    }

    #[test]
    fn empty_sidebar_keeps_the_refresh_link() {
        let html = layout_html(Vec::new());
        assert!(html.contains("No tables in the allowed schemas."));
        assert!(html.contains("Refresh schema"));
    }

    #[test]
    fn list_page_renders_rows_and_the_active_entry() {
        let active = NavItem {
            name: "users".to_owned(),
            href: "/users".to_owned(),
            is_view: false,
            is_active: true,
        };
        let page = ListPage {
            nav_items: vec![active],
            nav_is_empty: false,
            columns: vec!["id".to_owned(), "name".to_owned()],
            ..list_page(vec![vec![cell("1"), cell("ada")]])
        };
        let html = body_text(render(page).expect("the list renders").body);
        assert!(html.contains("users"));
        assert!(html.contains("ada"));
        assert!(html.contains("aria-current=\"page\""));
    }

    #[test]
    fn hostile_values_are_escaped() {
        let page = ListPage {
            columns: vec!["name".to_owned()],
            rows: vec![vec![cell("<script>alert(1)</script>")]],
            ..list_page(Vec::new())
        };
        let html = body_text(render(page).expect("the list renders").body);
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&#60;script&#62;"), "{html}");
    }
}
