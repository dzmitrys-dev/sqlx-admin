//! Askama view models and the render-to-response bridge.
//!
//! Templates own all markup; the structs here only hand them precomputed,
//! already-escaped-by-Askama values. No database value is ever marked as
//! trusted HTML.

use askama::Template;
use http::StatusCode;

use crate::{
    config::AdminConfig,
    error::AdminError,
    ext::widget::{WidgetOutput, WidgetSlot},
    form::{FieldMessage, FieldValue, FormField, Widget},
    introspect::{RelationKind, SchemaGraph, TableInfo},
    response::AdminResponse,
};

/// One sidebar navigation entry.
#[derive(Clone)]
pub(crate) struct NavItem {
    /// Entry name as the catalog reports it (or the view title).
    pub(crate) name: String,
    /// URL relative to the mount, base path included.
    pub(crate) href: String,
    /// Whether the relation is a view (or materialized view).
    pub(crate) is_view: bool,
    /// Whether this entry is a registered custom view.
    pub(crate) is_custom: bool,
    /// Whether this entry is the page's own relation or view.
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
    /// Custom renderer output for this cell, when one is registered.
    pub(crate) html: Option<String>,
}

/// A link rendered around one cell's text.
pub(crate) struct CellLink {
    /// The target URL, built by the primary-key codec.
    pub(crate) href: String,
    /// The accessible link label.
    pub(crate) label: String,
}

/// One custom row-action button.
pub(crate) struct ActionView {
    /// The button label.
    pub(crate) label: String,
    /// `get` renders a link, `post` a CSRF-checked form.
    pub(crate) method: &'static str,
    /// The action URL.
    pub(crate) url: String,
    /// An optional browser confirmation message.
    pub(crate) confirm: Option<String>,
    /// Whether the button renders in the danger color.
    pub(crate) danger: bool,
    /// A stable id for this rendered button, shared with the arm store.
    pub(crate) id: String,
    /// The label shown while the button is armed.
    pub(crate) armed_label: String,
    /// Whether the button takes part in the two-tap arm.
    pub(crate) arm: bool,
}

impl ActionView {
    /// The action buttons of one row, from the table's registered actions.
    pub(crate) fn for_row(
        config: &AdminConfig,
        table: &TableInfo,
        key: &crate::query::PrimaryKey,
    ) -> Vec<Self> {
        config
            .row_actions_for(table.id().name())
            .map(|action| Self {
                label: action.label().to_owned(),
                method: action.method().as_lower(),
                url: key.action_href(config.base_path_value(), table.id().name(), action.name()),
                confirm: action.confirm_message().map(str::to_owned),
                danger: action.style() == crate::ext::ActionStyle::Danger,
                id: format!("{}-{}-{}", table.id().name(), key.encode(), action.name()),
                armed_label: action
                    .confirm_message()
                    .map_or_else(|| format!("Confirm {}", action.label()), str::to_owned),
                arm: action.style() == crate::ext::ActionStyle::Danger,
            })
            .collect()
    }
}

/// One bulk action button of a list page.
pub(crate) struct BulkActionView {
    /// The URL segment the action is registered under.
    pub(crate) name: String,
    /// The button label.
    pub(crate) label: String,
    /// The URL the button submits to.
    pub(crate) url: String,
    /// Whether the button renders in the danger color.
    pub(crate) danger: bool,
    /// An optional browser confirmation message.
    pub(crate) confirm: Option<String>,
}

impl BulkActionView {
    /// The visible bulk actions of `table`, in registration order.
    ///
    /// Read-only mode hides every bulk action: each one is a `POST` mutation.
    pub(crate) fn for_table(config: &AdminConfig, table: &TableInfo) -> Vec<Self> {
        config
            .visible_bulk_actions_for(table.id().name())
            .map(|action| Self {
                name: action.name().to_owned(),
                label: action.label().to_owned(),
                url: format!(
                    "{}/{}/actions/{}",
                    config.base_path_value(),
                    table.id().name(),
                    action.name()
                ),
                danger: action.style() == crate::ext::ActionStyle::Danger,
                confirm: action.confirm_message().map(str::to_owned),
            })
            .collect()
    }
}

/// One list row: its cells and its action buttons.
pub(crate) struct RowView {
    /// The encoded primary key, `None` when the row has no primary key.
    pub(crate) key: Option<String>,
    /// The decoded cells in catalog order.
    pub(crate) cells: Vec<CellView>,
    /// The action buttons registered for this row (empty without a key).
    pub(crate) actions: Vec<ActionView>,
}

impl From<crate::query::Cell> for CellView {
    fn from(cell: crate::query::Cell) -> Self {
        let is_null = matches!(cell, crate::query::Cell::Null);
        Self {
            text: cell.to_string(),
            is_null,
            link: None,
            html: None,
        }
    }
}

impl CellView {
    /// One cell converted with the renderer registered for its column.
    ///
    /// The default conversion stays the base: only a matching
    /// `(table, column)` registration replaces the cell's rendering, and the
    /// renderer receives the cell as given - call this after masking.
    pub(crate) fn for_cell(
        config: &AdminConfig,
        table: &TableInfo,
        column: &str,
        cell: crate::query::Cell,
    ) -> Self {
        let html = config
            .field_renderer_for(table.id().name(), column)
            .map(|renderer| renderer.run(&cell, table).to_string());
        let mut view = Self::from(cell);
        view.html = html;
        view
    }
}

/// Sidebar entries for `graph`, marking the active relation or custom view.
pub(crate) fn nav_items(
    config: &AdminConfig,
    graph: &SchemaGraph,
    active_table: Option<&str>,
    active_view: Option<&str>,
) -> Vec<NavItem> {
    let mut items: Vec<NavItem> = graph
        .tables()
        .map(|table| NavItem {
            name: table.id().name().to_owned(),
            href: format!("{}/{}", config.base_path_value(), table.id().name()),
            is_view: matches!(
                table.kind(),
                RelationKind::View | RelationKind::MaterializedView
            ),
            is_custom: false,
            is_active: active_table.is_some_and(|name| name == table.id().name()),
        })
        .collect();
    items.extend(
        config
            .custom_views_value()
            .iter()
            .filter(|view| view.is_in_nav())
            .map(|view| NavItem {
                name: view.title().to_owned(),
                href: format!("{}{}", config.base_path_value(), view.path()),
                is_view: false,
                is_custom: true,
                is_active: active_view == Some(view.name()),
            }),
    );
    items
}

/// The page shell: head, sidebar and main content block.
#[derive(Template)]
#[template(path = "layout.html")]
pub(crate) struct LayoutPage {
    /// The mount prefix every URL is built from.
    pub(crate) base_path: String,
    /// The signed CSRF token for the meta tag.
    pub(crate) csrf_token: String,
    /// Sidebar entries in graph order.
    pub(crate) nav_items: Vec<NavItem>,
    /// Whether the sidebar has no entries at all.
    pub(crate) nav_is_empty: bool,
}

/// A custom view rendered inside the standard shell.
#[derive(Template)]
#[template(path = "custom.html")]
pub(crate) struct CustomPage {
    /// The mount prefix every URL is built from.
    pub(crate) base_path: String,
    /// The signed CSRF token for the meta tag.
    pub(crate) csrf_token: String,
    /// Sidebar entries in graph order.
    pub(crate) nav_items: Vec<NavItem>,
    /// Whether the sidebar has no entries at all.
    pub(crate) nav_is_empty: bool,
    /// The page title.
    pub(crate) title: String,
    /// Developer-authored HTML content, inserted unescaped.
    pub(crate) content: String,
}

/// Renders a custom view's content inside the standard admin shell.
///
/// `content` is trusted developer HTML (the view handler owns it); it is the
/// one place the templates deliberately bypass escaping.
///
/// # Errors
///
/// Returns [`AdminError::Internal`] when the template cannot render.
pub(crate) fn custom_page(
    base_path: &str,
    csrf_token: &str,
    nav_items: Vec<NavItem>,
    nav_is_empty: bool,
    title: &str,
    content: &str,
) -> Result<AdminResponse, AdminError> {
    render(CustomPage {
        base_path: base_path.to_owned(),
        csrf_token: csrf_token.to_owned(),
        nav_items,
        nav_is_empty,
        title: title.to_owned(),
        content: content.to_owned(),
    })
}

/// One sortable column header.
pub(crate) struct ColumnHeader {
    /// The column name.
    pub(crate) name: String,
    /// The `aria-sort` state of this header.
    pub(crate) aria_sort: &'static str,
}

/// The list page: one relation's rows as a grid.
//
// The booleans are independent template conditions (`writable`, `has_actions`,
// `has_bulk`, `nav_is_empty`); folding them into an enum would only move the
// branching into the template.
#[allow(clippy::struct_excessive_bools)]
#[derive(Template)]
#[template(path = "list.html")]
pub(crate) struct ListPage {
    /// The mount prefix every URL is built from.
    pub(crate) base_path: String,
    /// The signed CSRF token for the meta tag.
    pub(crate) csrf_token: String,
    /// Whether the panel accepts mutations (false under read-only).
    pub(crate) writable: bool,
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
    /// Decoded rows in query order, each with its action buttons.
    pub(crate) rows: Vec<RowView>,
    /// Whether the table has registered row actions (renders the column).
    pub(crate) has_actions: bool,
    /// The visible bulk actions; empty renders no selection column.
    pub(crate) bulk_actions: Vec<BulkActionView>,
    /// Whether the selection column and the bulk form render.
    pub(crate) has_bulk: bool,
    /// The empty-state sentence, present only when the page returned no row.
    pub(crate) empty_body: Option<String>,
    /// The count line above the grid.
    pub(crate) count_line: String,
    /// The search term echoed into the toolbar; `None` hides the search box
    /// when the table has nothing search can match.
    pub(crate) search_value: Option<String>,
    /// The active sort column, echoed into the form.
    pub(crate) sort_value: String,
    /// The active sort direction (`asc` or `desc`).
    pub(crate) dir_value: &'static str,
    /// The effective page size.
    pub(crate) per_page: u32,
    /// Link to the unfiltered list, present only when filters are active.
    pub(crate) clear_href: Option<String>,
    /// The 400 banner message when the submitted query did not parse.
    pub(crate) error: Option<String>,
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

/// One row of the dashboard table index.
pub(crate) struct DashboardRelation {
    /// The relation name.
    pub(crate) name: String,
    /// The list URL of the relation.
    pub(crate) href: String,
    /// The relation badge text.
    pub(crate) badge: &'static str,
    /// How many columns the relation has.
    pub(crate) column_count: usize,
}

/// The refresh success banner data.
pub(crate) struct RefreshSummary {
    /// The table count carried by `?refreshed=`.
    pub(crate) tables: u64,
    /// The view count of the current graph.
    pub(crate) views: u64,
}

/// One widget rendered into the dashboard grid.
pub(crate) struct WidgetView {
    /// The widget title.
    pub(crate) title: String,
    /// The grid slot class (`top`, `main` or `side`).
    pub(crate) slot: &'static str,
    /// The grid width class (`small`, `medium` or `large`).
    pub(crate) size: &'static str,
    /// The rendered body: trusted kit output, inserted unescaped.
    pub(crate) html: String,
}

/// The dashboard: schema summary, the widget grid and the table index.
#[derive(Template)]
#[template(path = "dashboard.html")]
pub(crate) struct DashboardPage {
    /// The mount prefix every URL is built from.
    pub(crate) base_path: String,
    /// The signed CSRF token for the meta tag.
    pub(crate) csrf_token: String,
    /// Sidebar entries in graph order.
    pub(crate) nav_items: Vec<NavItem>,
    /// Whether the sidebar has no entries at all.
    pub(crate) nav_is_empty: bool,
    /// Relations that are not plain views.
    pub(crate) table_count: usize,
    /// Relations of kind view.
    pub(crate) view_count: usize,
    /// The index rows.
    pub(crate) relations: Vec<DashboardRelation>,
    /// The refresh banner, when the URL carried a parseable count.
    pub(crate) refresh: Option<RefreshSummary>,
    /// Widgets placed in the full-width top row.
    pub(crate) top_widgets: Vec<WidgetView>,
    /// Widgets placed in the wide column.
    pub(crate) main_widgets: Vec<WidgetView>,
    /// Widgets placed in the narrow column.
    pub(crate) side_widgets: Vec<WidgetView>,
}

/// Renders the dashboard for `graph`; `refreshed` is the `?refreshed=` count.
///
/// The widgets are partitioned by slot in registration order, so the grid is
/// deterministic; an empty set leaves the page exactly as it was before
/// widgets existed.
///
/// # Errors
///
/// Returns [`AdminError::Internal`] when the template cannot render.
pub(crate) fn dashboard_page(
    config: &AdminConfig,
    graph: &SchemaGraph,
    refreshed: Option<u64>,
    csrf_token: &str,
    widgets: Vec<WidgetOutput>,
) -> Result<AdminResponse, AdminError> {
    let view_count = graph
        .tables()
        .filter(|table| table.kind() == RelationKind::View)
        .count();
    let table_count = graph.tables().count().saturating_sub(view_count);
    let views = u64::try_from(view_count).map_err(|_| AdminError::Internal {
        message: "the view count does not fit in u64".to_owned(),
    })?;
    let relations = graph
        .tables()
        .map(|table| DashboardRelation {
            name: table.id().name().to_owned(),
            href: format!("{}/{}", config.base_path_value(), table.id().name()),
            badge: table.kind().label(),
            column_count: table.columns().len(),
        })
        .collect();
    let mut top_widgets = Vec::new();
    let mut main_widgets = Vec::new();
    let mut side_widgets = Vec::new();
    for widget in widgets {
        let slot = widget.slot();
        let view = WidgetView {
            title: widget.title().to_owned(),
            slot: slot.as_str(),
            size: widget.size().as_str(),
            html: widget.html().to_string(),
        };
        match slot {
            WidgetSlot::Top => top_widgets.push(view),
            WidgetSlot::Main => main_widgets.push(view),
            WidgetSlot::Side => side_widgets.push(view),
        }
    }
    render(DashboardPage {
        base_path: config.base_path_value().to_owned(),
        csrf_token: csrf_token.to_owned(),
        nav_items: nav_items(config, graph, None, None),
        nav_is_empty: graph.is_empty(),
        table_count,
        view_count,
        relations,
        refresh: refreshed.map(|tables| RefreshSummary { tables, views }),
        top_widgets,
        main_widgets,
        side_widgets,
    })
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
    /// Custom renderer output for this field, when one is registered.
    pub(crate) html: Option<String>,
}

/// The detail page: one record as a definition list.
#[derive(Template)]
#[template(path = "detail.html")]
pub(crate) struct DetailPage {
    /// The mount prefix every URL is built from.
    pub(crate) base_path: String,
    /// The signed CSRF token for the meta tag.
    pub(crate) csrf_token: String,
    /// A banner message (for example a failed delete).
    pub(crate) error: Option<String>,
    /// Whether the panel accepts mutations (false under read-only).
    pub(crate) writable: bool,
    /// The edit form URL, when the record can be edited.
    pub(crate) edit_href: Option<String>,
    /// The delete form action, when the record can be deleted.
    pub(crate) delete_action: Option<String>,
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
    /// Custom row actions registered for this table.
    pub(crate) actions: Vec<ActionView>,
    /// Link back to the relation's list page.
    pub(crate) back_href: String,
}

/// The control a form field renders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ControlKind {
    /// An `<input>` whose type comes from the field.
    Input,
    /// A checkbox.
    Checkbox,
    /// A textarea.
    Textarea,
    /// A select over enum variants.
    Select,
    /// A text input with a foreign-key datalist.
    ForeignKey,
}

/// One select option.
pub(crate) struct FormVariant {
    /// The enum variant label.
    pub(crate) label: String,
    /// Whether it is the current value.
    pub(crate) selected: bool,
}

/// One field of a rendered form.
pub(crate) struct FormFieldView {
    /// The column name.
    pub(crate) name: String,
    /// The readable SQL type.
    pub(crate) data_type: String,
    /// Whether the column accepts NULL (renders the NULL toggle).
    pub(crate) is_nullable: bool,
    /// Whether the column is masked (renders a disabled control).
    pub(crate) is_masked: bool,
    /// The control to render.
    pub(crate) kind: ControlKind,
    /// The input type for [`ControlKind::Input`].
    pub(crate) input_type: &'static str,
    /// The enum variants for [`ControlKind::Select`].
    pub(crate) variants: Vec<FormVariant>,
    /// The FK parent table, when the field is a foreign key.
    pub(crate) fk_parent: Option<String>,
    /// The FK lookup URL, when the field is a foreign key.
    pub(crate) fk_endpoint: String,
    /// The current value as text.
    pub(crate) value: String,
    /// Whether the current value is NULL.
    pub(crate) is_null: bool,
    /// A constraint message for this field.
    pub(crate) error: Option<String>,
}

impl FormFieldView {
    fn from_field(field: &FormField) -> Self {
        let (kind, input_type) = match field.fk_parent() {
            Some(_) => (ControlKind::ForeignKey, "text"),
            None => match field.widget() {
                Widget::Text => (ControlKind::Input, "text"),
                Widget::Number => (ControlKind::Input, "number"),
                Widget::Date => (ControlKind::Input, "date"),
                Widget::DateTime => (ControlKind::Input, "datetime-local"),
                Widget::Checkbox => (ControlKind::Checkbox, "checkbox"),
                Widget::Textarea | Widget::Json => (ControlKind::Textarea, "text"),
                Widget::Select => (ControlKind::Select, "text"),
            },
        };
        let value = field.value_text().to_owned();
        let value = match field.widget() {
            // datetime-local rejects an offset; keep the first 19 characters
            // (YYYY-MM-DDTHH:MM:SS), which both timestamp forms start with.
            Widget::DateTime => value.get(..19).unwrap_or(value.as_str()).to_owned(),
            _ => value,
        };
        let variants = field
            .variants()
            .iter()
            .map(|variant| FormVariant {
                label: variant.clone(),
                selected: *variant == value,
            })
            .collect();
        Self {
            name: field.name().to_owned(),
            data_type: field.data_type().to_owned(),
            is_nullable: field.is_nullable(),
            is_masked: false,
            kind,
            input_type,
            variants,
            fk_parent: field.fk_parent().map(str::to_owned),
            fk_endpoint: String::new(),
            value,
            is_null: matches!(field.value(), FieldValue::Null),
            error: None,
        }
    }
}

/// The create/edit form.
#[derive(Template)]
#[template(path = "form.html")]
pub(crate) struct FormPage {
    /// The mount prefix every URL is built from.
    pub(crate) base_path: String,
    /// The signed CSRF token for the meta tag and the hidden field.
    pub(crate) csrf_token: String,
    /// Sidebar entries in graph order.
    pub(crate) nav_items: Vec<NavItem>,
    /// Whether the sidebar has no entries at all.
    pub(crate) nav_is_empty: bool,
    /// The relation being edited.
    pub(crate) table_name: String,
    /// The page heading.
    pub(crate) heading: String,
    /// Where the form submits.
    pub(crate) action: String,
    /// The fields in catalog order.
    pub(crate) fields: Vec<FormFieldView>,
}

/// The render inputs of one form page.
#[derive(Clone, Copy)]
pub(crate) struct FormRequest<'a> {
    /// The page heading.
    pub(crate) heading: &'a str,
    /// Where the form submits.
    pub(crate) action: &'a str,
    /// The signed CSRF token.
    pub(crate) csrf_token: &'a str,
    /// Field-level messages from a failed write.
    pub(crate) errors: &'a [FieldMessage],
}

/// Renders the create or edit form of one relation.
///
/// # Errors
///
/// Returns [`AdminError::Internal`] when the template cannot render.
pub(crate) fn form_page(
    config: &AdminConfig,
    graph: &SchemaGraph,
    table: &TableInfo,
    fields: &[FormField],
    request: FormRequest<'_>,
) -> Result<AdminResponse, AdminError> {
    let mut fields: Vec<FormFieldView> = fields.iter().map(FormFieldView::from_field).collect();
    let masked = config.masked_columns_value();
    for field in &mut fields {
        field.is_masked = masked.iter().any(|(table_name, column_name)| {
            table_name == table.id().name() && column_name == &field.name
        });
        if field.is_masked {
            crate::mask::MASK.clone_into(&mut field.value);
        }
        if let Some(parent) = &field.fk_parent {
            field.fk_endpoint = format!("{}/api/fk-lookup/{parent}", config.base_path_value());
        }
    }
    for message in request.errors {
        if let Some(field) = fields.iter_mut().find(|field| field.name == message.column) {
            field.error = Some(message.message.clone());
        }
    }
    render(FormPage {
        base_path: config.base_path_value().to_owned(),
        csrf_token: request.csrf_token.to_owned(),
        nav_items: nav_items(config, graph, Some(table.id().name()), None),
        nav_is_empty: graph.is_empty(),
        table_name: table.id().name().to_owned(),
        heading: request.heading.to_owned(),
        action: request.action.to_owned(),
        fields,
    })
}

use crate::query::audit::AuditEntry;

/// The audit viewer page.
#[derive(Template)]
#[template(path = "audit.html")]
pub(crate) struct AuditPage {
    /// The mount prefix every URL is built from.
    pub(crate) base_path: String,
    /// The signed CSRF token for the meta tag.
    pub(crate) csrf_token: String,
    /// Sidebar entries in graph order.
    pub(crate) nav_items: Vec<NavItem>,
    /// Whether the sidebar has no entries at all.
    pub(crate) nav_is_empty: bool,
    /// The newest entries.
    pub(crate) entries: Vec<AuditEntry>,
    /// The table filter value.
    pub(crate) table_filter: String,
    /// The actor filter value.
    pub(crate) actor_filter: String,
    /// The action filter value.
    pub(crate) action_filter: String,
}

/// Renders the audit viewer.
///
/// # Errors
///
/// Returns [`AdminError::Internal`] when the template cannot render.
pub(crate) fn audit_page(
    config: &AdminConfig,
    graph: &SchemaGraph,
    entries: Vec<AuditEntry>,
    filters: (String, String, String),
    csrf_token: &str,
) -> Result<AdminResponse, AdminError> {
    let (table_filter, actor_filter, action_filter) = filters;
    render(AuditPage {
        base_path: config.base_path_value().to_owned(),
        csrf_token: csrf_token.to_owned(),
        nav_items: nav_items(config, graph, None, None),
        nav_is_empty: graph.is_empty(),
        entries,
        table_filter,
        actor_filter,
        action_filter,
    })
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

/// Which error page copy to render.
#[derive(Clone, Copy)]
pub(crate) enum ErrorKind {
    /// A table path that resolved to nothing.
    Table,
    /// A record path that resolved to nothing.
    Record,
    /// A failed schema refresh.
    Refresh,
    /// Anything else.
    Server,
}

/// What the failing request addressed.
#[derive(Clone, Copy)]
pub(crate) enum ErrorContext {
    /// A table path.
    Table,
    /// A record path.
    Record,
    /// The schema refresh route.
    Refresh,
}

impl ErrorKind {
    fn for_error(error: &AdminError, context: ErrorContext) -> Self {
        if matches!(context, ErrorContext::Refresh) {
            return Self::Refresh;
        }
        if matches!(error, AdminError::NotFound { .. }) {
            return match context {
                ErrorContext::Table => Self::Table,
                ErrorContext::Record => Self::Record,
                ErrorContext::Refresh => Self::Server,
            };
        }
        Self::Server
    }
}

/// The error page: the full layout with status, copy and recovery links.
#[derive(Template)]
#[template(path = "error.html")]
pub(crate) struct ErrorPage {
    /// The mount prefix every URL is built from.
    pub(crate) base_path: String,
    /// The signed CSRF token for the meta tag.
    pub(crate) csrf_token: String,
    /// Sidebar entries in graph order.
    pub(crate) nav_items: Vec<NavItem>,
    /// Whether the sidebar has no entries at all.
    pub(crate) nav_is_empty: bool,
    /// The HTTP status code.
    pub(crate) status: u16,
    /// Which copy block to render.
    pub(crate) kind: ErrorKind,
    /// The client-safe error message.
    pub(crate) message: String,
    /// The retry link, for refresh failures.
    pub(crate) retry_href: Option<String>,
    /// The link back to the dashboard.
    pub(crate) back_href: String,
}

/// Renders the error page for `error`, with the sidebar of `graph`.
///
/// # Errors
///
/// Returns [`AdminError::Internal`] when the template cannot render.
pub(crate) fn error_page(
    config: &AdminConfig,
    graph: &SchemaGraph,
    error: &AdminError,
    context: ErrorContext,
    csrf_token: &str,
) -> Result<AdminResponse, AdminError> {
    let kind = ErrorKind::for_error(error, context);
    let mut response = render(ErrorPage {
        base_path: config.base_path_value().to_owned(),
        csrf_token: csrf_token.to_owned(),
        nav_items: nav_items(config, graph, None, None),
        nav_is_empty: graph.is_empty(),
        status: error.status_code().as_u16(),
        kind,
        message: error.public_message(),
        retry_href: matches!(kind, ErrorKind::Refresh)
            .then(|| format!("{}/schema/refresh", config.base_path_value())),
        back_href: format!("{}/", config.base_path_value()),
    })?;
    response.status = error.status_code();
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::{DashboardPage, LayoutPage, ListPage, NavItem, RefreshSummary, render};

    fn cell(text: &str) -> super::CellView {
        super::CellView {
            text: text.to_owned(),
            is_null: false,
            link: None,
            html: None,
        }
    }

    fn nav(name: &str, is_view: bool) -> NavItem {
        NavItem {
            name: name.to_owned(),
            href: format!("/{name}"),
            is_view,
            is_custom: false,
            is_active: false,
        }
    }

    fn layout_html(items: Vec<NavItem>) -> String {
        let page = LayoutPage {
            base_path: String::new(),
            csrf_token: String::new(),
            nav_is_empty: items.is_empty(),
            nav_items: items,
        };
        let response = render(page).expect("the layout renders");
        body_text(response.body)
    }

    fn list_page(rows: Vec<Vec<super::CellView>>) -> ListPage {
        ListPage {
            base_path: String::new(),
            csrf_token: String::new(),
            nav_items: Vec::new(),
            nav_is_empty: true,
            table_name: "users".to_owned(),
            headers: Vec::new(),
            columns: Vec::new(),
            rows: rows
                .into_iter()
                .map(|cells| super::RowView {
                    key: None,
                    cells,
                    actions: Vec::new(),
                })
                .collect(),
            has_actions: false,
            bulk_actions: Vec::new(),
            has_bulk: false,
            empty_body: None,
            count_line: "1 row".to_owned(),
            search_value: Some(String::new()),
            sort_value: String::new(),
            dir_value: "asc",
            per_page: 25,
            clear_href: None,
            error: None,
            writable: true,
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

    fn dashboard() -> DashboardPage {
        DashboardPage {
            base_path: String::new(),
            csrf_token: String::new(),
            nav_items: Vec::new(),
            nav_is_empty: true,
            table_count: 0,
            view_count: 0,
            relations: Vec::new(),
            refresh: None,
            top_widgets: Vec::new(),
            main_widgets: Vec::new(),
            side_widgets: Vec::new(),
        }
    }

    /// One widget view with a distinctive body.
    fn widget(title: &str, slot: &'static str, size: &'static str) -> super::WidgetView {
        super::WidgetView {
            title: title.to_owned(),
            slot,
            size,
            html: format!("<p>{title} body</p>"),
        }
    }

    #[test]
    fn dashboard_widgets_render_in_their_slot_in_registration_order() {
        let page = DashboardPage {
            main_widgets: vec![
                widget("First", "main", "medium"),
                widget("Second", "main", "large"),
            ],
            side_widgets: vec![widget("Aside", "side", "small")],
            ..dashboard()
        };
        let html = body_text(render(page).expect("the dashboard renders").body);
        let main = html
            .find("dashboard-widgets--main")
            .expect("the main column renders");
        let first = html.find("First").expect("the first widget renders");
        let second = html.find("Second").expect("the second widget renders");
        let side = html
            .find("dashboard-widgets--side")
            .expect("the side column renders");
        let aside = html.find("Aside").expect("the side widget renders");
        assert!(
            main < first && first < second && second < side && side < aside,
            "{html}"
        );
        assert!(
            html.contains(r#"class="card widget widget--main widget--large""#),
            "{html}"
        );
        assert!(
            html.contains(r#"class="card widget widget--side widget--small""#),
            "{html}"
        );
    }

    #[test]
    fn the_dashboard_without_widgets_is_unchanged() {
        let html = body_text(render(dashboard()).expect("the dashboard renders").body);
        assert!(!html.contains("dashboard-grid"), "{html}");
        assert!(html.contains("No tables in the allowed schemas."), "{html}");
    }

    #[test]
    fn the_table_index_renders_below_the_widget_grid() {
        let page = DashboardPage {
            relations: vec![super::DashboardRelation {
                name: "users".to_owned(),
                href: "/users".to_owned(),
                badge: "table",
                column_count: 3,
            }],
            main_widgets: vec![widget("Metrics", "main", "medium")],
            ..dashboard()
        };
        let html = body_text(render(page).expect("the dashboard renders").body);
        let grid = html.find("dashboard-grid").expect("the grid renders");
        let metrics = html.find("Metrics").expect("the widget renders");
        let index = html
            .find("<h2>Tables</h2>")
            .expect("the table index renders");
        assert!(grid < metrics && metrics < index, "{html}");
    }

    #[test]
    fn refresh_banner_renders_only_with_a_summary() {
        let with = DashboardPage {
            refresh: Some(RefreshSummary {
                tables: 3,
                views: 2,
            }),
            ..dashboard()
        };
        let html = body_text(render(with).expect("the dashboard renders").body);
        assert!(html.contains("Schema refreshed: 3 tables, 2 views."));

        let without = DashboardPage {
            refresh: None,
            ..dashboard()
        };
        let html = body_text(render(without).expect("the dashboard renders").body);
        assert!(!html.contains("Schema refreshed"));
    }

    #[test]
    fn list_page_renders_rows_and_the_active_entry() {
        let active = NavItem {
            name: "users".to_owned(),
            href: "/users".to_owned(),
            is_view: false,
            is_custom: false,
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
    fn list_actions_render_as_links_and_csrf_forms() {
        use super::{ActionView, RowView};

        let page = ListPage {
            has_actions: true,
            rows: vec![RowView {
                key: Some("1".to_owned()),
                cells: vec![cell("1")],
                actions: vec![
                    ActionView {
                        label: "Inspect".to_owned(),
                        method: "get",
                        url: "/users/1/actions/inspect".to_owned(),
                        confirm: None,
                        danger: false,
                        id: "users-1-inspect".to_owned(),
                        armed_label: "Confirm Inspect".to_owned(),
                        arm: false,
                    },
                    ActionView {
                        label: "Refund".to_owned(),
                        method: "post",
                        url: "/users/1/actions/refund".to_owned(),
                        confirm: Some("Refund this user?".to_owned()),
                        danger: true,
                        id: "users-1-refund".to_owned(),
                        armed_label: "Refund this user?".to_owned(),
                        arm: true,
                    },
                ],
            }],
            ..list_page(Vec::new())
        };
        let html = body_text(render(page).expect("the list renders").body);
        assert!(html.contains(">Actions</th>"), "{html}");
        assert!(html.contains("href=\"/users/1/actions/inspect\""), "{html}");
        assert!(
            html.contains("action=\"/users/1/actions/refund\""),
            "{html}"
        );
        assert!(html.contains("name=\"_csrf\""), "{html}");
        assert!(html.contains("button--danger"), "{html}");
        assert!(html.contains("Refund this user?"), "{html}");
    }

    /// Renders one list row carrying `actions`.
    fn actions_html(actions: Vec<super::ActionView>) -> String {
        let page = ListPage {
            has_actions: true,
            rows: vec![super::RowView {
                key: Some("1".to_owned()),
                cells: vec![cell("1")],
                actions,
            }],
            ..list_page(Vec::new())
        };
        body_text(render(page).expect("the list renders").body)
    }

    /// One action view with the arm fields derived the way `for_row` does.
    fn action_view(
        label: &str,
        method: &'static str,
        confirm: Option<&str>,
        arm: bool,
    ) -> super::ActionView {
        super::ActionView {
            label: label.to_owned(),
            method,
            url: "/users/1/actions/test".to_owned(),
            confirm: confirm.map(str::to_owned),
            danger: arm,
            id: "users-1-test".to_owned(),
            armed_label: confirm.map_or_else(|| format!("Confirm {label}"), str::to_owned),
            arm,
        }
    }

    #[test]
    fn danger_actions_render_the_arm_bindings() {
        let html = actions_html(vec![action_view(
            "Refund",
            "post",
            Some("Refund this user?"),
            true,
        )]);
        for expected in [
            "x-data=\"armedAction\"",
            "data-action-id=\"users-1-test\"",
            "data-armed-label=\"Refund this user?\"",
            "aria-pressed",
            "@focusout=\"cancel()\"",
            "@click.outside=\"cancel()\"",
            "@keydown.escape.window=\"cancel()\"",
            "button--danger-armed",
        ] {
            assert!(html.contains(expected), "missing {expected}: {html}");
        }
    }

    #[test]
    fn neutral_actions_render_without_arm_bindings() {
        let html = actions_html(vec![action_view("Inspect", "get", None, false)]);
        for absent in [
            "data-action-id=",
            "data-armed-label=",
            "aria-pressed",
            "@focusout",
            "@click.outside",
            "@keydown.escape.window=\"cancel()\"",
            "button--danger-armed",
        ] {
            assert!(!html.contains(absent), "unexpected {absent}: {html}");
        }
    }

    #[test]
    fn hostile_action_labels_render_escaped() {
        let hostile = "<script>alert(1)</script> \"";
        let html = actions_html(vec![action_view(hostile, "post", Some(hostile), true)]);
        assert!(!html.contains("<script>alert(1)</script>"), "{html}");
        assert!(!html.contains(hostile), "{html}");
        assert!(html.contains("&#60;script&#62;"), "{html}");
    }

    /// One bulk action view with the URL the list page builds.
    fn bulk(name: &str, label: &str, danger: bool, confirm: Option<&str>) -> super::BulkActionView {
        super::BulkActionView {
            name: name.to_owned(),
            label: label.to_owned(),
            url: format!("/users/actions/{name}"),
            danger,
            confirm: confirm.map(str::to_owned),
        }
    }

    /// One list row carrying an optional encoded key.
    fn keyed_row(key: Option<&str>) -> super::RowView {
        super::RowView {
            key: key.map(str::to_owned),
            cells: vec![cell("1")],
            actions: Vec::new(),
        }
    }

    #[test]
    fn bulk_actions_render_the_selection_column_the_csrf_form_and_one_button_each() {
        let page = ListPage {
            has_bulk: true,
            bulk_actions: vec![
                bulk("archive", "Archive", false, None),
                bulk("purge", "Purge", true, Some("Purge the selected rows?")),
            ],
            rows: vec![keyed_row(Some("1")), keyed_row(Some("2"))],
            ..list_page(Vec::new())
        };
        let html = body_text(render(page).expect("the list renders").body);
        assert!(html.contains(r#"id="bulk-form""#), "{html}");
        assert!(html.contains(r#"name="_csrf""#), "{html}");
        assert!(html.contains(r#"form="bulk-form""#), "{html}");
        assert!(
            html.contains(r#"formaction="/users/actions/archive""#),
            "{html}"
        );
        assert!(
            html.contains(r#"formaction="/users/actions/purge""#),
            "{html}"
        );
        assert!(html.contains("button--danger"), "{html}");
        assert!(html.contains("Purge the selected rows?"), "{html}");
        assert_eq!(html.matches(r#"name="pk""#).count(), 2, "{html}");
        assert!(html.contains(r#"aria-label="Select all rows""#), "{html}");
        assert!(html.contains(r#"role="status""#), "{html}");
    }

    #[test]
    fn without_bulk_actions_no_selection_column_renders() {
        let page = ListPage {
            rows: vec![keyed_row(Some("1"))],
            ..list_page(Vec::new())
        };
        let html = body_text(render(page).expect("the list renders").body);
        assert!(!html.contains(r#"id="bulk-form""#), "{html}");
        assert!(!html.contains(r#"name="pk""#), "{html}");
        assert!(!html.contains("Select all rows"), "{html}");
    }

    #[test]
    fn an_unkeyed_row_renders_no_checkbox() {
        let page = ListPage {
            has_bulk: true,
            bulk_actions: vec![bulk("archive", "Archive", false, None)],
            rows: vec![keyed_row(None)],
            ..list_page(Vec::new())
        };
        let html = body_text(render(page).expect("the list renders").body);
        assert!(html.contains(r#"id="bulk-form""#), "{html}");
        assert!(!html.contains(r#"name="pk""#), "{html}");
    }

    #[test]
    fn a_custom_page_renders_inside_the_shell() {
        let html = body_text(
            super::custom_page(
                "/admin",
                "token",
                vec![nav("users", false)],
                false,
                "Reports",
                "<p>custom body</p>",
            )
            .expect("the custom page renders")
            .body,
        );
        assert!(html.contains("<h1>Reports</h1>"), "{html}");
        assert!(html.contains("<p>custom body</p>"), "{html}");
        assert!(html.contains("href=\"/users\""), "{html}");
    }

    #[test]
    fn search_box_hides_when_the_table_has_nothing_to_search() {
        let shown = body_text(
            render(list_page(Vec::new()))
                .expect("the list renders")
                .body,
        );
        assert!(shown.contains("name=\"q\""), "{shown}");

        let page = ListPage {
            search_value: None,
            ..list_page(Vec::new())
        };
        let hidden = body_text(render(page).expect("the list renders").body);
        assert!(!hidden.contains("name=\"q\""), "{hidden}");
    }

    #[test]
    fn list_error_banner_renders() {
        let page = ListPage {
            error: Some("bad page".to_owned()),
            ..list_page(Vec::new())
        };
        let html = body_text(render(page).expect("the list renders").body);
        assert!(html.contains("Invalid query parameter"));
        assert!(html.contains("bad page"));
    }

    #[test]
    fn error_pages_use_the_documented_copy() {
        use super::ErrorContext;
        use crate::error::AdminError;

        fn error_html(context: ErrorContext, error: &AdminError) -> String {
            let response = super::error_page(
                &crate::config::AdminConfig::default(),
                &crate::introspect::SchemaGraph::new(),
                error,
                context,
                "",
            )
            .expect("the error page renders");
            body_text(response.body)
        }

        let table = error_html(
            ErrorContext::Table,
            &AdminError::NotFound {
                path: "/users".to_owned(),
            },
        );
        assert!(table.contains("Table not found"));

        let record = error_html(
            ErrorContext::Record,
            &AdminError::NotFound {
                path: "/users/1".to_owned(),
            },
        );
        assert!(record.contains("Record not found"));

        let refresh = error_html(
            ErrorContext::Refresh,
            &AdminError::Internal {
                message: "boom".to_owned(),
            },
        );
        assert!(refresh.contains("Schema refresh failed"));
        assert!(refresh.contains("Try again"));

        let server = error_html(
            ErrorContext::Refresh,
            &AdminError::Database(sqlx::Error::RowNotFound),
        );
        assert!(server.contains("Schema refresh failed"));
        assert!(!server.contains("RowNotFound"));
    }

    #[test]
    fn foreign_key_fields_render_a_datalist() {
        let graph = crate::introspect::SchemaGraph::new();
        let column = crate::introspect::ColumnInfo::new(
            "team_id", "bigint", "int8", false, None, false, None,
        );
        let table = crate::introspect::TableInfo::new(
            crate::introspect::TableId::new("public", "members"),
            crate::introspect::RelationKind::Table,
            vec![column.clone()],
            vec!["id".to_owned()],
            Vec::new(),
            None,
        );
        let field =
            crate::form::FormField::from_column(&column, &graph, crate::form::FieldValue::Missing)
                .with_fk_parent(Some("teams".to_owned()));
        let response = super::form_page(
            &crate::config::AdminConfig::default(),
            &graph,
            &table,
            &[field],
            super::FormRequest {
                heading: "New members",
                action: "/members/new",
                csrf_token: "",
                errors: &[],
            },
        )
        .expect("the form renders");
        let html = body_text(response.body);
        assert!(html.contains("x-data=\"fkLookup\""), "{html}");
        assert!(html.contains("/api/fk-lookup/teams"), "{html}");
        assert!(html.contains("<datalist"), "{html}");
    }

    fn detail() -> super::DetailPage {
        super::DetailPage {
            base_path: String::new(),
            csrf_token: String::new(),
            error: None,
            writable: true,
            edit_href: Some("/users/1/edit".to_owned()),
            delete_action: Some("/users/1/delete".to_owned()),
            nav_items: Vec::new(),
            nav_is_empty: true,
            table_name: "users".to_owned(),
            relation_kind: "table",
            primary_key: "1".to_owned(),
            fields: Vec::new(),
            actions: Vec::new(),
            back_href: "/users".to_owned(),
        }
    }

    #[test]
    fn read_only_hides_mutation_controls() {
        let list_html = body_text(
            render(ListPage {
                writable: false,
                ..list_page(Vec::new())
            })
            .expect("the list renders")
            .body,
        );
        assert!(!list_html.contains("New users"), "{list_html}");
        let detail_html = body_text(
            render(super::DetailPage {
                writable: false,
                edit_href: None,
                delete_action: None,
                ..detail()
            })
            .expect("the detail renders")
            .body,
        );
        assert!(!detail_html.contains(">Edit<"), "{detail_html}");
        assert!(!detail_html.contains(">Delete<"), "{detail_html}");

        let list_html = body_text(render(list_page(Vec::new())).expect("renders").body);
        assert!(list_html.contains("New users"), "{list_html}");
        let detail_html = body_text(render(detail()).expect("renders").body);
        assert!(detail_html.contains(">Edit<"), "{detail_html}");
        assert!(detail_html.contains(">Delete<"), "{detail_html}");
    }

    #[test]
    fn hostile_values_are_escaped() {
        let page = ListPage {
            columns: vec!["name".to_owned()],
            rows: vec![super::RowView {
                key: Some("1".to_owned()),
                cells: vec![cell("<script>alert(1)</script>")],
                actions: Vec::new(),
            }],
            ..list_page(Vec::new())
        };
        let html = body_text(render(page).expect("the list renders").body);
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&#60;script&#62;"), "{html}");
    }

    /// The relation the field-renderer tests resolve columns on.
    fn field_renderer_table() -> crate::introspect::TableInfo {
        crate::introspect::TableInfo::new(
            crate::introspect::TableId::new("public", "users"),
            crate::introspect::RelationKind::Table,
            vec![
                crate::introspect::ColumnInfo::new("id", "bigint", "int8", false, None, true, None),
                crate::introspect::ColumnInfo::new(
                    "name", "text", "text", false, None, false, None,
                ),
            ],
            vec!["id".to_owned()],
            Vec::new(),
            None,
        )
    }

    #[test]
    fn field_renderer_sets_the_cell_html_only_for_the_matching_column() {
        use crate::{
            config::AdminConfig,
            ext::{FieldRenderer, Html},
        };
        let config = AdminConfig::new().field_renderer(FieldRenderer::new(
            "users",
            "name",
            |cell, _table| Html::text(format!("[{cell}]")),
        ));
        let table = field_renderer_table();
        let matching = super::CellView::for_cell(
            &config,
            &table,
            "name",
            crate::query::Cell::Text("ada".to_owned()),
        );
        assert_eq!(matching.html.as_deref(), Some("[ada]"));
        assert_eq!(matching.text, "ada");
        let plain = super::CellView::for_cell(&config, &table, "id", crate::query::Cell::Int(7));
        assert_eq!(plain.html, None);
        assert_eq!(plain.text, "7");
    }

    #[test]
    fn field_renderer_output_is_escaped_unless_raw() {
        use crate::{
            config::AdminConfig,
            ext::{FieldRenderer, Html},
        };
        let table = field_renderer_table();
        let escaped_config = AdminConfig::new().field_renderer(FieldRenderer::new(
            "users",
            "name",
            |_cell, _table| Html::text("<b>"),
        ));
        let escaped = super::CellView::for_cell(
            &escaped_config,
            &table,
            "name",
            crate::query::Cell::Text("x".to_owned()),
        );
        assert_eq!(escaped.html.as_deref(), Some("&#60;b&#62;"));
        let raw_config = AdminConfig::new().field_renderer(FieldRenderer::new(
            "users",
            "name",
            |_cell, _table| Html::raw("<b>"),
        ));
        let raw = super::CellView::for_cell(
            &raw_config,
            &table,
            "name",
            crate::query::Cell::Text("x".to_owned()),
        );
        assert_eq!(raw.html.as_deref(), Some("<b>"));
    }

    #[test]
    fn field_renderer_renders_the_custom_html_in_one_column_only() {
        use crate::{
            config::AdminConfig,
            ext::{FieldRenderer, Html},
        };
        let config = AdminConfig::new().field_renderer(FieldRenderer::new(
            "users",
            "name",
            |cell, _table| Html::raw(format!("<strong>{}</strong>", Html::text(cell))),
        ));
        let table = field_renderer_table();
        let cells = vec![
            super::CellView::for_cell(&config, &table, "id", crate::query::Cell::Int(1)),
            super::CellView::for_cell(
                &config,
                &table,
                "name",
                crate::query::Cell::Text("ada".to_owned()),
            ),
        ];
        let page = ListPage {
            columns: vec!["id".to_owned(), "name".to_owned()],
            rows: vec![super::RowView {
                key: None,
                cells,
                actions: Vec::new(),
            }],
            ..list_page(Vec::new())
        };
        let html = body_text(render(page).expect("the list renders").body);
        assert!(html.contains("<strong>ada</strong>"), "{html}");
        // The non-matching column keeps the default rendering.
        assert!(html.contains(">1</td>"), "{html}");
        assert!(!html.contains("<strong>1</strong>"), "{html}");
    }

    #[test]
    fn field_renderer_never_sees_a_masked_value() {
        use crate::{
            config::AdminConfig,
            ext::{FieldRenderer, Html},
        };
        let config = AdminConfig::new()
            .mask_columns(vec![("users".to_owned(), "name".to_owned())])
            .field_renderer(FieldRenderer::new("users", "name", |cell, _table| {
                Html::text(format!("rendered: {cell}"))
            }));
        let table = field_renderer_table();
        let mut values = vec![
            crate::query::Cell::Int(1),
            crate::query::Cell::Text("sentinel".to_owned()),
        ];
        crate::mask::mask_cells(&table, &mut values, config.masked_columns_value());
        let cells: Vec<super::CellView> = values
            .into_iter()
            .zip(table.columns())
            .map(|(cell, column)| super::CellView::for_cell(&config, &table, column.name(), cell))
            .collect();
        let page = ListPage {
            rows: vec![super::RowView {
                key: None,
                cells,
                actions: Vec::new(),
            }],
            ..list_page(Vec::new())
        };
        let html = body_text(render(page).expect("the list renders").body);
        assert!(html.contains(crate::mask::MASK), "{html}");
        assert!(html.contains("rendered: "), "{html}");
        assert!(!html.contains("sentinel"), "{html}");
    }

    #[test]
    fn field_renderer_renders_a_detail_field_html_slot() {
        let field =
            |name: &str, text: &str, is_null: bool, html: Option<&str>| super::DetailField {
                name: name.to_owned(),
                text: text.to_owned(),
                is_null,
                json: None,
                href: None,
                missing_parent: false,
                html: html.map(str::to_owned),
            };
        let page = super::DetailPage {
            fields: vec![
                field("name", "ada", false, Some("<strong>custom</strong>")),
                field("email", "plain", false, None),
                field("gone", "NULL", true, Some("<strong>never</strong>")),
            ],
            ..detail()
        };
        let html = body_text(render(page).expect("the detail renders").body);
        assert!(html.contains("<strong>custom</strong>"), "{html}");
        assert!(html.contains("plain"), "{html}");
        // A NULL field keeps its NULL display: the renderer never hides it.
        assert!(!html.contains("<strong>never</strong>"), "{html}");
        assert!(html.contains(">NULL<"), "{html}");
    }
}
