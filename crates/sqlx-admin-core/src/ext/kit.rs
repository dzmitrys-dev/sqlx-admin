//! Escaping-safe HTML builders for extension authors.
//!
//! [`Html`] is escaped by construction: [`Html::text`] runs every interpolated
//! value through Askama's own HTML escaper (the one the panel's templates use),
//! and [`Html::raw`] is the only, explicitly documented door for trusted
//! markup. No helper here returns a bare `String` of HTML.

use std::fmt;

use crate::{error::AdminError, introspect::SchemaGraph};

/// A fragment of HTML, escaped by construction.
///
/// Build text with [`Html::text`], which escapes, and opt into trusted markup
/// with [`Html::raw`]. Pass the value to
/// [`ViewContext::page_html`](crate::ext::ViewContext::page_html) to render it
/// inside the admin shell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Html(String);

impl Html {
    /// Escapes `value` with Askama's HTML escaper.
    ///
    /// This is the default constructor: any value - a table cell, a badge
    /// label, a section title - is safe to interpolate.
    #[must_use]
    pub fn text(value: impl fmt::Display) -> Self {
        let text = value.to_string();
        match askama::filters::escape(&text, askama::filters::Html) {
            Ok(safe) => Self(safe.to_string()),
            // The HTML escaper is infallible: its error type is `Infallible`.
            Err(never) => match never {},
        }
    }

    /// Marks `value` as trusted markup, inserted without escaping.
    ///
    /// This is the only door for raw HTML in the kit; every other helper
    /// escapes. Never pass request-derived or user-controlled data here -
    /// build it with [`Html::text`] instead.
    #[must_use]
    pub fn raw(value: impl Into<String>) -> Self {
        Self(value.into())
    }
}

impl fmt::Display for Html {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// How prominent a badge renders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BadgeTone {
    /// The neutral badge.
    #[default]
    Neutral,
    /// The danger badge (the missing/attention color).
    Danger,
}

/// A titled card wrapping `body`.
#[must_use]
pub fn card(_title: impl fmt::Display, _body: Html) -> Html {
    Html::raw("")
}

/// A badge with `label` in the color of `tone`.
#[must_use]
pub fn badge(_label: impl fmt::Display, _tone: BadgeTone) -> Html {
    Html::raw("")
}

/// A toolbar row around `items`.
#[must_use]
pub fn toolbar(_items: Vec<Html>) -> Html {
    Html::raw("")
}

/// A section composer: titled sections plus bare fragments, in order.
#[derive(Default)]
pub struct Page {
    sections: Vec<(String, Html)>,
}

impl Page {
    /// Creates an empty page.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends one titled section.
    #[must_use]
    pub fn section(self, _title: impl fmt::Display, _body: Html) -> Self {
        self
    }

    /// Appends one untitled fragment.
    #[must_use]
    pub fn push(self, _body: Html) -> Self {
        self
    }

    /// Renders every section in registration order.
    #[must_use]
    pub fn render(&self) -> Html {
        let mut rendered = String::new();
        for (_, body) in &self.sections {
            rendered.push_str(&body.to_string());
        }
        Html::raw(rendered)
    }
}

/// Renders one schema relation as a table.
///
/// # Errors
///
/// Returns [`AdminError::NotFound`] when the graph does not own `table`.
pub fn schema_table(_graph: &SchemaGraph, _table: &str) -> Result<Html, AdminError> {
    Ok(Html::raw(""))
}

#[cfg(test)]
mod tests {
    use super::{BadgeTone, Html, Page, badge, card, schema_table, toolbar};
    use crate::error::AdminError;
    use crate::introspect::{ColumnInfo, RelationKind, SchemaGraph, TableId, TableInfo};

    fn text(html: &Html) -> String {
        html.to_string()
    }

    fn users_graph() -> SchemaGraph {
        let mut graph = SchemaGraph::new();
        graph.insert_table(TableInfo::new(
            TableId::new("public", "users"),
            RelationKind::Table,
            vec![
                ColumnInfo::new("id", "bigint", "int8", false, None, true, None),
                ColumnInfo::new(
                    "email",
                    "character varying(255)",
                    "varchar",
                    true,
                    None,
                    false,
                    Some(255_i32),
                ),
                ColumnInfo::new("weird <col>", "<b>", "text", true, None, false, None),
            ],
            vec!["id".to_owned()],
            Vec::new(),
            None,
        ));
        graph
    }

    #[test]
    fn text_is_escaped_exactly_once() {
        let html = Html::text("<script>alert(1)</script>");
        assert_eq!(text(&html), "&#60;script&#62;alert(1)&#60;/script&#62;");
        assert!(!text(&html).contains("<script>"));
    }

    #[test]
    fn quotes_and_ampersands_are_escaped() {
        let rendered = text(&Html::text("a \"b\" 'c' & d"));
        assert!(!rendered.contains('"'), "{rendered}");
        assert!(!rendered.contains('\''), "{rendered}");
        assert!(rendered.contains("&#38;"), "{rendered}");
    }

    #[test]
    fn raw_markup_is_an_explicit_opt_in() {
        assert_eq!(text(&Html::raw("<b>ok</b>")), "<b>ok</b>");
    }

    #[test]
    fn sections_compose_in_registration_order() {
        let rendered = text(
            &Page::new()
                .section("One", Html::raw("a"))
                .section("Two", Html::raw("b"))
                .render(),
        );
        let one = rendered.find("One").expect("section one renders");
        let two = rendered.find("Two").expect("section two renders");
        assert!(one < two, "{rendered}");
        assert!(
            rendered.contains(r#"<section class="card"><h2>One</h2>a</section>"#),
            "{rendered}"
        );
        assert!(
            rendered.contains(r#"<section class="card"><h2>Two</h2>b</section>"#),
            "{rendered}"
        );
    }

    #[test]
    fn a_pushed_fragment_renders_bare_between_sections() {
        let rendered = text(
            &Page::new()
                .section("One", Html::raw("a"))
                .push(Html::raw("<hr>"))
                .render(),
        );
        assert!(
            rendered.contains("<h2>One</h2>a</section><hr>"),
            "{rendered}"
        );
    }

    #[test]
    fn card_wraps_a_title_and_body() {
        let rendered = text(&card("Metrics", Html::raw("<p>42</p>")));
        assert!(
            rendered.contains(r#"<section class="card"><h2>Metrics</h2><p>42</p></section>"#),
            "{rendered}"
        );
    }

    #[test]
    fn badges_map_to_the_existing_classes_and_escape_their_label() {
        assert!(text(&badge("view", BadgeTone::Neutral)).contains(r#"class="badge""#));
        assert!(
            text(&badge("missing", BadgeTone::Danger)).contains(r#"class="badge badge-missing""#)
        );
        let escaped = text(&badge("<script>", BadgeTone::Neutral));
        assert!(!escaped.contains("<script>"), "{escaped}");
        assert!(escaped.contains("&#60;script&#62;"), "{escaped}");
    }

    #[test]
    fn toolbar_wraps_its_items_in_order() {
        let rendered = text(&toolbar(vec![
            Html::raw("<a>one</a>"),
            Html::raw("<a>two</a>"),
        ]));
        assert!(
            rendered.starts_with(r#"<div class="toolbar">"#),
            "{rendered}"
        );
        assert!(rendered.contains("<a>one</a><a>two</a>"), "{rendered}");
        assert!(rendered.ends_with("</div>"), "{rendered}");
    }

    #[test]
    fn schema_table_renders_one_row_per_column() {
        let graph = users_graph();
        let rendered = text(&schema_table(&graph, "users").expect("the table is known"));
        assert!(rendered.contains("<caption>users</caption>"), "{rendered}");
        assert_eq!(
            rendered.matches(r#"<th scope="row">"#).count(),
            3,
            "{rendered}"
        );
        assert!(rendered.contains("id"), "{rendered}");
        assert!(rendered.contains("character varying(255)"), "{rendered}");
        assert!(rendered.contains("not null"), "{rendered}");
        assert!(rendered.contains("pk"), "{rendered}");
        // Column names and types are escaped exactly like any other text.
        assert!(rendered.contains("weird &#60;col&#62;"), "{rendered}");
        assert!(!rendered.contains("weird <col>"), "{rendered}");
    }

    #[test]
    fn schema_table_rejects_an_unknown_table() {
        assert!(matches!(
            schema_table(&users_graph(), "missing"),
            Err(AdminError::NotFound { .. })
        ));
    }
}
