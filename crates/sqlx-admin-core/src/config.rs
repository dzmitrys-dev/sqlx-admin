//! Panel-wide configuration shared by both framework adapters.

use uuid::Uuid;

use crate::ext::{BulkAction, CustomView, FieldRenderer, RowAction, TemplateEntry, Widget};

/// Configuration for one [`AdminPanel`](crate::AdminPanel).
///
/// The panel is usually mounted under a base path (for example `/admin`).
/// Adapters strip that prefix from the request path before dispatching
/// (D-10), and core renders it back into links and redirects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminConfig {
    base_path: String,
    allowed_schemas: Vec<String>,
    search_columns: Vec<String>,
    csrf_secret: Vec<u8>,
    read_only: bool,
    masked_columns: Vec<(String, String)>,
    include_tables: Vec<String>,
    exclude_tables: Vec<String>,
    custom_views: Vec<CustomView>,
    home_view: Option<String>,
    row_actions: Vec<RowAction>,
    bulk_actions: Vec<BulkAction>,
    templates: Vec<TemplateEntry>,
    widgets: Vec<Widget>,
    field_renderers: Vec<FieldRenderer>,
}

impl Default for AdminConfig {
    fn default() -> Self {
        Self {
            base_path: String::new(),
            allowed_schemas: vec!["public".to_owned()],
            search_columns: Vec::new(),
            csrf_secret: default_csrf_secret(),
            read_only: false,
            masked_columns: Vec::new(),
            include_tables: Vec::new(),
            exclude_tables: Vec::new(),
            custom_views: Vec::new(),
            home_view: None,
            row_actions: Vec::new(),
            bulk_actions: Vec::new(),
            templates: Vec::new(),
            widgets: Vec::new(),
            field_renderers: Vec::new(),
        }
    }
}

/// Per-process randomness: two `UUIDv4` drawings, no new dependency.
fn default_csrf_secret() -> Vec<u8> {
    let mut secret = Vec::with_capacity(32);
    secret.extend_from_slice(Uuid::new_v4().as_bytes());
    secret.extend_from_slice(Uuid::new_v4().as_bytes());
    secret
}

impl AdminConfig {
    /// Creates an empty configuration: no base path, framework defaults.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Restricts introspection to these PostgreSQL schemas.
    ///
    /// The default is `["public"]`; internal relations are excluded
    /// independently of this list. An empty list introspects nothing.
    #[must_use]
    pub fn allowed_schemas(mut self, schemas: impl Into<Vec<String>>) -> Self {
        self.allowed_schemas = schemas.into();
        self
    }

    /// The schemas introspection is allowed to read.
    #[must_use]
    pub fn allowed_schemas_value(&self) -> &[String] {
        &self.allowed_schemas
    }

    /// Restricts free-text search to these column names (D-08).
    ///
    /// The default is empty: search then spans every string-typed column of
    /// the table. A configured name the table does not have is skipped.
    #[must_use]
    pub fn search_columns(mut self, columns: impl Into<Vec<String>>) -> Self {
        self.search_columns = columns.into();
        self
    }

    /// The configured search columns, empty when search is unrestricted.
    #[must_use]
    pub fn search_columns_value(&self) -> &[String] {
        &self.search_columns
    }

    /// Sets the CSRF signing secret.
    ///
    /// The default is random per process, so issued tokens do not survive a
    /// restart; a stable secret keeps a browser's cookie valid across them.
    #[must_use]
    pub fn csrf_secret(mut self, secret: impl Into<Vec<u8>>) -> Self {
        self.csrf_secret = secret.into();
        self
    }

    /// The CSRF signing secret.
    #[must_use]
    pub fn csrf_secret_value(&self) -> &[u8] {
        &self.csrf_secret
    }

    /// Makes the panel read-only: every mutation is rejected in core with
    /// `403`, not merely hidden in the UI.
    #[must_use]
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Whether mutations are rejected.
    #[must_use]
    pub fn read_only_value(&self) -> bool {
        self.read_only
    }

    /// Marks `(table, column)` pairs whose values may never be written.
    ///
    /// Phase 4 rejects writes to them with `403`; display masking is a later
    /// security control.
    #[must_use]
    pub fn mask_columns(mut self, columns: impl Into<Vec<(String, String)>>) -> Self {
        self.masked_columns = columns.into();
        self
    }

    /// The masked `(table, column)` pairs.
    #[must_use]
    pub fn masked_columns_value(&self) -> &[(String, String)] {
        &self.masked_columns
    }

    /// Restricts introspection to these relation names.
    ///
    /// Empty (the default) means every relation in the allowed schemas. When
    /// set, only the listed relations enter the schema graph - and therefore
    /// the navigation, every URL and every query.
    #[must_use]
    pub fn include_tables(mut self, tables: impl Into<Vec<String>>) -> Self {
        self.include_tables = tables.into();
        self
    }

    /// Hides these relation names from introspection.
    ///
    /// Applied after the include list and on top of the always-hidden
    /// internal relations.
    #[must_use]
    pub fn exclude_tables(mut self, tables: impl Into<Vec<String>>) -> Self {
        self.exclude_tables = tables.into();
        self
    }

    /// The configured include list.
    #[must_use]
    pub fn included_tables_value(&self) -> &[String] {
        &self.include_tables
    }

    /// The configured exclude list.
    #[must_use]
    pub fn excluded_tables_value(&self) -> &[String] {
        &self.exclude_tables
    }

    /// Registers a custom view, reachable at `{base_path}/views/{name}` and
    /// listed in the sidebar unless it is hidden.
    #[must_use]
    pub fn custom_view(mut self, view: CustomView) -> Self {
        self.custom_views.push(view);
        self
    }

    /// The registered custom views, in registration order.
    #[must_use]
    pub fn custom_views_value(&self) -> &[CustomView] {
        &self.custom_views
    }

    /// Finds a registered custom view by its URL segment.
    #[must_use]
    pub fn custom_view_named(&self, name: &str) -> Option<&CustomView> {
        self.custom_views.iter().find(|view| view.name() == name)
    }

    /// Renders this custom view as the dashboard at `/`.
    ///
    /// A name that is not registered falls back to the built-in dashboard.
    #[must_use]
    pub fn home_view(mut self, name: impl Into<String>) -> Self {
        self.home_view = Some(name.into());
        self
    }

    /// The custom view configured as the dashboard, when any.
    #[must_use]
    pub fn home_view_value(&self) -> Option<&str> {
        self.home_view.as_deref()
    }

    /// Registers a row action on its table.
    #[must_use]
    pub fn row_action(mut self, action: RowAction) -> Self {
        self.row_actions.push(action);
        self
    }

    /// The registered row actions, in registration order.
    #[must_use]
    pub fn row_actions_value(&self) -> &[RowAction] {
        &self.row_actions
    }

    /// The actions registered on `table`.
    pub fn row_actions_for<'a>(
        &'a self,
        table: &'a str,
    ) -> impl Iterator<Item = &'a RowAction> + 'a {
        self.row_actions
            .iter()
            .filter(move |action| action.table() == table)
    }

    /// The actions on `table` that can run under this configuration:
    /// read-only mode hides `POST` actions the dispatcher would reject.
    pub fn visible_row_actions_for<'a>(
        &'a self,
        table: &'a str,
    ) -> impl Iterator<Item = &'a RowAction> + 'a {
        self.row_actions_for(table)
            .filter(|action| !self.read_only || action.method() == crate::ext::ActionMethod::Get)
    }

    /// Finds one action by table and URL segment.
    #[must_use]
    pub fn row_action_named(&self, table: &str, name: &str) -> Option<&RowAction> {
        self.row_actions
            .iter()
            .find(|action| action.table() == table && action.name() == name)
    }

    /// Registers a bulk action on its table.
    #[must_use]
    pub fn bulk_action(mut self, action: BulkAction) -> Self {
        self.bulk_actions.push(action);
        self
    }

    /// The registered bulk actions, in registration order.
    #[must_use]
    pub fn bulk_actions_value(&self) -> &[BulkAction] {
        &self.bulk_actions
    }

    /// The bulk actions registered on `table`.
    pub fn bulk_actions_for<'a>(
        &'a self,
        table: &'a str,
    ) -> impl Iterator<Item = &'a BulkAction> + 'a {
        self.bulk_actions
            .iter()
            .filter(move |action| action.table() == table)
    }

    /// The bulk actions on `table` that can run under this configuration:
    /// every bulk action is a `POST` mutation, so read-only mode hides all of
    /// them.
    pub fn visible_bulk_actions_for<'a>(
        &'a self,
        table: &'a str,
    ) -> impl Iterator<Item = &'a BulkAction> + 'a {
        self.bulk_actions_for(table)
            .filter(|_| !self.read_only_value())
    }

    /// Finds one bulk action by table and URL segment.
    #[must_use]
    pub fn bulk_action_named(&self, table: &str, name: &str) -> Option<&BulkAction> {
        self.bulk_actions
            .iter()
            .find(|action| action.table() == table && action.name() == name)
    }

    /// Registers a named Askama template a custom view can render.
    #[must_use]
    pub fn template(mut self, entry: TemplateEntry) -> Self {
        self.templates.push(entry);
        self
    }

    /// The registered templates, in registration order.
    #[must_use]
    pub fn templates_value(&self) -> &[TemplateEntry] {
        &self.templates
    }

    /// Finds a registered template by name.
    ///
    /// First registration wins, the same rule as
    /// [`AdminConfig::custom_view_named`]: a later duplicate is kept in the
    /// list but never rendered by name.
    #[must_use]
    pub fn template_named(&self, name: &str) -> Option<&TemplateEntry> {
        self.templates.iter().find(|entry| entry.name() == name)
    }

    /// Registers one dashboard widget on the built-in dashboard.
    ///
    /// Widgets render in registration order; each one's slot and size place it
    /// in the dashboard grid. A configured [`AdminConfig::home_view`] replaces
    /// the whole dashboard, widgets included.
    #[must_use]
    pub fn dashboard_widget(mut self, widget: Widget) -> Self {
        self.widgets.push(widget);
        self
    }

    /// The registered dashboard widgets, in registration order.
    #[must_use]
    pub fn dashboard_widgets_value(&self) -> &[Widget] {
        &self.widgets
    }

    /// Registers a per-column cell renderer for the list and detail pages.
    #[must_use]
    pub fn field_renderer(mut self, renderer: FieldRenderer) -> Self {
        self.field_renderers.push(renderer);
        self
    }

    /// The registered field renderers, in registration order.
    #[must_use]
    pub fn field_renderers_value(&self) -> &[FieldRenderer] {
        &self.field_renderers
    }

    /// Finds the renderer registered for one `(table, column)` pair.
    ///
    /// First registration wins: a later duplicate is kept in the list but
    /// never resolved, the same rule as [`AdminConfig::template_named`].
    #[must_use]
    pub fn field_renderer_for(&self, table: &str, column: &str) -> Option<&FieldRenderer> {
        self.field_renderers
            .iter()
            .find(|renderer| renderer.table() == table && renderer.column() == column)
    }

    /// Sets the mount base path, for example `/admin`.
    ///
    /// The value is normalized: it is split on `/`, empty segments are
    /// dropped and the remainder is re-joined behind a single leading slash.
    /// `"/admin/"`, `"admin"` and `"//admin"` all become `"/admin"`; `"/"`,
    /// `""` and a path of only slashes all become `""` - the panel is mounted
    /// at the root. The base path is never a routing input: adapters strip the
    /// mount prefix before dispatching (D-10), core only renders it into links.
    #[must_use]
    pub fn base_path(mut self, path: impl Into<String>) -> Self {
        let path = path.into();
        let segments: Vec<&str> = path
            .split('/')
            .filter(|segment| !segment.is_empty())
            .collect();
        self.base_path = if segments.is_empty() {
            String::new()
        } else {
            format!("/{}", segments.join("/"))
        };
        self
    }

    /// Returns the configured base path, empty when mounted at the root.
    #[must_use]
    pub fn base_path_value(&self) -> &str {
        &self.base_path
    }

    /// Strips the mount prefix from a full request path.
    ///
    /// Segment-boundary safe: the mount prefix only matches whole leading
    /// segments, so `/administrator` is not under `/admin`. Returns the path
    /// relative to the mount (`/` for the mount root itself, with or without a
    /// trailing slash), or `None` when the path is not under the mount. An
    /// empty base path mounts at the root and returns the path unchanged.
    #[must_use]
    pub fn strip_mount<'a>(&self, full_path: &'a str) -> Option<&'a str> {
        if self.base_path.is_empty() {
            return Some(full_path);
        }
        match full_path.strip_prefix(self.base_path.as_str()) {
            Some("") => Some("/"),
            Some(rest) if rest.starts_with('/') => Some(rest),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AdminConfig;

    /// The base path of a config built from `path`.
    fn normalized(path: &str) -> String {
        AdminConfig::new()
            .base_path(path)
            .base_path_value()
            .to_owned()
    }

    #[test]
    fn default_base_path_is_empty() {
        assert_eq!(AdminConfig::default().base_path_value(), "");
    }

    #[test]
    fn an_already_canonical_path_is_unchanged() {
        assert_eq!(normalized("/admin"), "/admin");
    }

    #[test]
    fn a_trailing_slash_is_removed() {
        assert_eq!(normalized("/admin/"), "/admin");
    }

    #[test]
    fn a_missing_leading_slash_is_added() {
        assert_eq!(normalized("admin"), "/admin");
    }

    #[test]
    fn the_root_collapses_to_empty() {
        assert_eq!(normalized("/"), "");
    }

    #[test]
    fn an_empty_path_stays_empty() {
        assert_eq!(normalized(""), "");
    }

    #[test]
    fn empty_segments_are_collapsed() {
        assert_eq!(normalized("//admin//panel//"), "/admin/panel");
    }

    #[test]
    fn strip_mount_at_the_root_returns_the_path_unchanged() {
        let config = AdminConfig::new();
        assert_eq!(config.strip_mount("/users"), Some("/users"));
        assert_eq!(config.strip_mount("//users"), Some("//users"));
    }

    #[test]
    fn strip_mount_removes_an_exact_prefix() {
        let config = AdminConfig::new().base_path("/admin");
        assert_eq!(config.strip_mount("/admin/users"), Some("/users"));
        assert_eq!(config.strip_mount("/admin/users/42"), Some("/users/42"));
    }

    #[test]
    fn strip_mount_maps_the_mount_root_to_slash() {
        let config = AdminConfig::new().base_path("/admin");
        assert_eq!(config.strip_mount("/admin"), Some("/"));
        assert_eq!(config.strip_mount("/admin/"), Some("/"));
    }

    #[test]
    fn strip_mount_keeps_a_double_slash_after_the_mount() {
        let config = AdminConfig::new().base_path("/admin");
        assert_eq!(config.strip_mount("/admin//users"), Some("//users"));
    }

    #[test]
    fn strip_mount_rejects_partial_segment_matches() {
        let config = AdminConfig::new().base_path("/admin");
        assert_eq!(config.strip_mount("/administrator"), None);
        assert_eq!(config.strip_mount("/adminx/users"), None);
        assert_eq!(config.strip_mount("/users"), None);
    }

    #[test]
    fn custom_views_register_in_order() {
        use crate::ext::CustomView;

        let view = |name: &str| {
            let name = name.to_owned();
            CustomView::new(name.clone(), name.clone(), move |ctx| {
                let name = name.clone();
                async move { ctx.page(&format!("<p>{name}</p>")) }
            })
        };
        let config = AdminConfig::new()
            .custom_view(view("reports"))
            .custom_view(view("settings").hide_from_nav());
        let names: Vec<&str> = config
            .custom_views_value()
            .iter()
            .map(CustomView::name)
            .collect();
        assert_eq!(names, ["reports", "settings"]);
        assert!(config.custom_view_named("reports").is_some());
        assert!(!config.custom_view_named("settings").unwrap().is_in_nav());
        assert!(config.custom_view_named("missing").is_none());
        assert_eq!(config.home_view_value(), None);
        assert_eq!(
            config.home_view("reports").home_view_value(),
            Some("reports")
        );
    }

    #[test]
    fn row_actions_register_per_table() {
        use crate::ext::RowAction;

        let action = |table: &str, name: &str| {
            RowAction::new(table, name, name, |ctx| async move {
                Ok(ctx.redirect_to_list())
            })
        };
        let config = AdminConfig::new()
            .row_action(action("orders", "refund"))
            .row_action(action("orders", "ship"))
            .row_action(action("users", "ban"));
        let names: Vec<&str> = config
            .row_actions_for("orders")
            .map(RowAction::name)
            .collect();
        assert_eq!(names, ["refund", "ship"]);
        assert!(config.row_action_named("orders", "refund").is_some());
        assert!(config.row_action_named("orders", "ban").is_none());

        let read_only = AdminConfig::new()
            .read_only(true)
            .row_action(action("orders", "refund"))
            .row_action(action("orders", "inspect").post());
        // Read-only hides POST actions from the UI but keeps GET ones.
        let visible: Vec<&str> = read_only
            .visible_row_actions_for("orders")
            .map(RowAction::name)
            .collect();
        assert_eq!(visible, ["refund"]);
    }

    #[test]
    fn bulk_actions_register_per_table() {
        use crate::ext::BulkAction;

        let action = |table: &str, name: &str| {
            BulkAction::new(table, name, name, |ctx| async move {
                Ok(ctx.redirect_to_list())
            })
        };
        let config = AdminConfig::new()
            .bulk_action(action("orders", "archive"))
            .bulk_action(action("orders", "purge").danger().confirm("Purge?"))
            .bulk_action(action("users", "ban"));
        let names: Vec<&str> = config
            .bulk_actions_for("orders")
            .map(BulkAction::name)
            .collect();
        assert_eq!(names, ["archive", "purge"]);
        assert!(config.bulk_action_named("orders", "archive").is_some());
        assert!(config.bulk_action_named("orders", "ban").is_none());
        assert_eq!(config.visible_bulk_actions_for("orders").count(), 2);

        // Read-only hides every bulk action: all of them are POST mutations.
        let read_only = AdminConfig::new()
            .read_only(true)
            .bulk_action(action("orders", "archive"));
        assert_eq!(read_only.visible_bulk_actions_for("orders").count(), 0);
    }

    #[test]
    fn dashboard_widgets_register_in_order() {
        use crate::ext::{Html, Widget};

        let widget = |title: &str| {
            let title = title.to_owned();
            Widget::new(title, move |_ctx| async move { Ok(Html::text("")) })
        };
        let config = AdminConfig::new()
            .dashboard_widget(widget("Metrics"))
            .dashboard_widget(widget("Recent"));
        let titles: Vec<&str> = config
            .dashboard_widgets_value()
            .iter()
            .map(Widget::title)
            .collect();
        assert_eq!(titles, ["Metrics", "Recent"]);
    }

    #[test]
    fn field_renderer_for_matches_only_the_registered_pair() {
        use crate::ext::{FieldRenderer, Html};

        let config = AdminConfig::new().field_renderer(FieldRenderer::new(
            "users",
            "name",
            |_cell, _table| Html::text("custom"),
        ));
        assert!(config.field_renderer_for("users", "name").is_some());
        assert!(config.field_renderer_for("users", "email").is_none());
        assert!(config.field_renderer_for("orders", "name").is_none());
    }

    #[test]
    fn field_renderers_keep_the_first_registration() {
        use crate::ext::{FieldRenderer, Html};

        let config = AdminConfig::new()
            .field_renderer(FieldRenderer::new("users", "name", |_cell, _table| {
                Html::text("first")
            }))
            .field_renderer(FieldRenderer::new("users", "name", |_cell, _table| {
                Html::text("second")
            }));
        assert_eq!(config.field_renderers_value().len(), 2);
        let resolved = config
            .field_renderer_for("users", "name")
            .expect("the pair resolves");
        let first = config
            .field_renderers_value()
            .first()
            .expect("the first registration is kept");
        assert!(std::ptr::eq(resolved, first));
    }
}
