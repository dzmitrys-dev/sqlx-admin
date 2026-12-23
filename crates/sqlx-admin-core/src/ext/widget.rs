//! Dashboard widgets: registration, the handler context and declarative
//! constructors.
//!
//! A widget is registered on [`AdminConfig`](crate::AdminConfig) in order and
//! renders into the dashboard grid by slot. Declarative constructors
//! ([`Widget::counter`], [`Widget::counter_exact`], [`Widget::link`],
//! [`Widget::badges`]) build the same [`Widget`] as a closure, so the grid does
//! not care how a widget was made. Every body is [`Html`], escaped by
//! construction.

use std::{fmt, future::Future, sync::Arc};

use sqlx::PgPool;

use super::{BoxFuture, Handler, Html, kit::BadgeTone};
use crate::{
    config::AdminConfig,
    error::AdminError,
    introspect::SchemaGraph,
    request::{AdminActor, AdminRequest},
};

/// Where a widget renders in the dashboard grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WidgetSlot {
    /// A full-width row above the columns.
    Top,
    /// The wide column (the default).
    #[default]
    Main,
    /// The narrow column.
    Side,
}

impl WidgetSlot {
    /// The lowercase class name the dashboard template uses.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Main => "main",
            Self::Side => "side",
        }
    }
}

/// How much grid width a widget claims.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WidgetSize {
    /// One column.
    Small,
    /// The default width.
    #[default]
    Medium,
    /// Every column of its row.
    Large,
}

impl WidgetSize {
    /// The lowercase class name the dashboard template uses.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
        }
    }
}

/// Everything a widget handler receives.
///
/// The context owns its data (the pool is a cheap handle clone and the schema
/// graph is a snapshot, never a held lock), so a handler can move it into an
/// `async move` block without lifetime parameters.
pub struct WidgetContext {
    /// The panel configuration at dispatch time.
    config: AdminConfig,
    /// A snapshot of the schema graph (cloned, never a held lock).
    graph: SchemaGraph,
    /// The database pool, when the panel is connected.
    pool: Option<PgPool>,
    /// The request that reached the dashboard.
    request: AdminRequest,
    /// The signed CSRF token of this request.
    csrf_token: String,
}

impl WidgetContext {
    /// Builds the context from already-resolved panel state.
    pub(crate) fn new(
        config: AdminConfig,
        graph: SchemaGraph,
        pool: Option<PgPool>,
        request: AdminRequest,
        csrf_token: String,
    ) -> Self {
        Self {
            config,
            graph,
            pool,
            request,
            csrf_token,
        }
    }

    /// The panel configuration.
    #[must_use]
    pub fn config(&self) -> &AdminConfig {
        &self.config
    }

    /// The schema graph snapshot the widget may read.
    #[must_use]
    pub fn graph(&self) -> &SchemaGraph {
        &self.graph
    }

    /// The database pool, when the panel is connected.
    #[must_use]
    pub fn pool(&self) -> Option<&PgPool> {
        self.pool.as_ref()
    }

    /// The request that reached the dashboard.
    #[must_use]
    pub fn request(&self) -> &AdminRequest {
        &self.request
    }

    /// The signed CSRF token, for forms rendered by the widget.
    #[must_use]
    pub fn csrf_token(&self) -> &str {
        &self.csrf_token
    }

    /// The authenticated principal, when the embedding app provided one.
    #[must_use]
    pub fn actor(&self) -> Option<&AdminActor> {
        self.request.actor.as_ref()
    }

    /// The mount prefix, for building links.
    #[must_use]
    pub fn base_path(&self) -> &str {
        self.config.base_path_value()
    }

    /// Renders the template registered under `name` against this widget's
    /// request context.
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::Internal`] when no template is registered under
    /// `name` or the template fails to render.
    pub fn render_template(&self, name: &str) -> Result<Html, AdminError> {
        let entry = self
            .config
            .template_named(name)
            .ok_or_else(|| AdminError::Internal {
                message: format!("no template registered under {name:?}"),
            })?;
        let context = crate::ext::registry::RenderContext::from(self);
        Ok(Html::raw(entry.run(&context)?))
    }
}

/// The boxed handler a [`Widget`] stores.
type WidgetFn = dyn Fn(WidgetContext) -> BoxFuture<Result<Html, AdminError>> + Send + Sync;

/// One dashboard widget: a title, a grid placement and a body handler.
#[derive(Clone, PartialEq, Eq)]
pub struct Widget {
    title: String,
    slot: WidgetSlot,
    size: WidgetSize,
    handler: Handler<WidgetFn>,
}

impl fmt::Debug for Widget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Widget")
            .field("title", &self.title)
            .field("slot", &self.slot)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl Widget {
    /// Registers a widget titled `title`, rendered by `handler`.
    #[must_use]
    pub fn new<F, Fut>(title: impl Into<String>, handler: F) -> Self
    where
        F: Fn(WidgetContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Html, AdminError>> + Send + 'static,
    {
        Self {
            title: title.into(),
            slot: WidgetSlot::default(),
            size: WidgetSize::default(),
            handler: Handler::new(Arc::new(move |ctx| Box::pin(handler(ctx)))),
        }
    }

    /// Places this widget in `slot`.
    #[must_use]
    pub fn slot(mut self, slot: WidgetSlot) -> Self {
        self.slot = slot;
        self
    }

    /// Makes this widget span `size`.
    #[must_use]
    pub fn size(mut self, size: WidgetSize) -> Self {
        self.size = size;
        self
    }

    /// The widget title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The grid slot this widget renders into.
    #[must_use]
    pub fn slot_value(&self) -> WidgetSlot {
        self.slot
    }

    /// The grid width this widget claims.
    #[must_use]
    pub fn size_value(&self) -> WidgetSize {
        self.size
    }

    /// A counter of `table` from PostgreSQL's row estimate.
    ///
    /// The estimate (`pg_class.reltuples`) is one cheap catalog lookup, so
    /// the widget stays fast on large tables. Without a database, or when the
    /// schema graph does not own `table`, the body is a muted state instead of
    /// an error.
    #[must_use]
    pub fn counter(title: impl Into<String>, table: impl Into<String>) -> Self {
        Self::counter_with(title, table, false)
    }

    /// An exact counter of `table` (`count(*)`).
    ///
    /// Exact counts scan the relation; prefer [`Widget::counter`] on large
    /// tables.
    #[must_use]
    pub fn counter_exact(title: impl Into<String>, table: impl Into<String>) -> Self {
        Self::counter_with(title, table, true)
    }

    /// The shared body of both counter constructors.
    fn counter_with(title: impl Into<String>, table: impl Into<String>, exact: bool) -> Self {
        let table = table.into();
        Self::new(title, move |context| {
            let table = table.clone();
            async move { counter_body(&context, &table, exact).await }
        })
    }

    /// A card link: `label` pointing at `href`.
    #[must_use]
    pub fn link(
        title: impl Into<String>,
        label: impl Into<String>,
        href: impl Into<String>,
    ) -> Self {
        let label = label.into();
        let href = href.into();
        Self::new(title, move |_context| {
            let label = label.clone();
            let href = href.clone();
            async move {
                Ok(Html::raw(format!(
                    r#"<a class="widget-link" href="{}">{}</a>"#,
                    Html::text(&href),
                    Html::text(&label)
                )))
            }
        })
    }

    /// A list of badges, rendered in order.
    #[must_use]
    pub fn badges(title: impl Into<String>, items: Vec<(String, BadgeTone)>) -> Self {
        Self::new(title, move |_context| {
            let items = items.clone();
            async move {
                let mut rendered = String::from(r#"<div class="widget-badges">"#);
                for (label, tone) in items {
                    rendered.push_str(&super::kit::badge(label, tone).to_string());
                }
                rendered.push_str("</div>");
                Ok(Html::raw(rendered))
            }
        })
    }

    /// Runs the handler and tags its body with this widget's placement.
    pub(crate) async fn run(&self, ctx: WidgetContext) -> Result<WidgetOutput, AdminError> {
        let html = (self.handler)(ctx).await?;
        Ok(WidgetOutput {
            title: self.title.clone(),
            slot: self.slot,
            size: self.size,
            html,
        })
    }
}

/// One widget's rendered body, ready for the dashboard template.
pub struct WidgetOutput {
    /// The widget title.
    title: String,
    /// The grid slot the body belongs to.
    slot: WidgetSlot,
    /// The grid width the body claims.
    size: WidgetSize,
    /// The rendered body.
    html: Html,
}

impl WidgetOutput {
    /// The widget title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The grid slot the body belongs to.
    #[must_use]
    pub fn slot(&self) -> WidgetSlot {
        self.slot
    }

    /// The grid width the body claims.
    #[must_use]
    pub fn size(&self) -> WidgetSize {
        self.size
    }

    /// The rendered body.
    #[must_use]
    pub fn html(&self) -> &Html {
        &self.html
    }
}

/// The body of a counter widget: validate the table, then count it.
///
/// The graph lookup runs before any SQL, so a name the schema does not own
/// never reaches a query; a missing relation and a missing pool both render a
/// muted state instead of an error.
async fn counter_body(
    context: &WidgetContext,
    table: &str,
    exact: bool,
) -> Result<Html, AdminError> {
    let Some(info) = context.graph().table(table) else {
        return Ok(muted(format!("No table named {table:?} in the schema.")));
    };
    let Some(pool) = context.pool() else {
        return Ok(muted("Not connected to a database."));
    };
    let quoted = info.id().quoted();
    let mut count: i64 = if exact {
        // The only dynamic part is the graph-validated, quoted identifier
        // (`TableId::quoted`), never a request value.
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM {quoted}"
        )))
        .fetch_one(pool)
        .await?
    } else {
        sqlx::query_scalar(
            "SELECT COALESCE((SELECT reltuples::bigint FROM pg_class WHERE oid = to_regclass($1)), 0)",
        )
        .bind(&quoted)
        .fetch_one(pool)
        .await?
    };
    // A freshly seeded table has never been analyzed, so reltuples is 0 and
    // the estimate would read "0" beside real rows. Fall back to an exact
    // count in that case and drop the "approximate" note.
    let mut approximate = !exact;
    if approximate && count <= 0 {
        count = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM {quoted}"
        )))
        .fetch_one(pool)
        .await?;
        approximate = false;
    }
    let note = if approximate {
        r#"<p class="muted">approximate</p>"#
    } else {
        ""
    };
    Ok(Html::raw(format!(
        r#"<p class="widget-value">{}</p>{note}"#,
        Html::text(count)
    )))
}

/// A muted status paragraph - the no-database / unknown-table state.
fn muted(message: impl fmt::Display) -> Html {
    Html::raw(format!(r#"<p class="muted">{}</p>"#, Html::text(message)))
}

#[cfg(test)]
mod tests {
    use super::{Widget, WidgetContext, WidgetSize, WidgetSlot};
    use crate::config::AdminConfig;
    use crate::ext::{Html, RenderContext};
    use crate::introspect::SchemaGraph;
    use crate::request::AdminRequest;
    use http::{HeaderMap, Method};

    fn request(path: &str) -> AdminRequest {
        AdminRequest::new(Method::GET, path, None, HeaderMap::new(), Vec::new(), None)
    }

    fn context(config: AdminConfig, graph: SchemaGraph) -> WidgetContext {
        WidgetContext::new(config, graph, None, request("/"), "token".to_owned())
    }

    /// A graph owning one `public.users` relation.
    fn users_graph() -> SchemaGraph {
        let mut graph = SchemaGraph::new();
        graph.insert_table(crate::introspect::TableInfo::new(
            crate::introspect::TableId::new("public", "users"),
            crate::introspect::RelationKind::Table,
            Vec::new(),
            vec!["id".to_owned()],
            Vec::new(),
            None,
        ));
        graph
    }

    #[test]
    fn a_closure_widget_defaults_to_main_and_medium() {
        let widget = Widget::new("Metrics", |_ctx| async move { Ok(Html::text("42")) });
        assert_eq!(widget.slot_value(), WidgetSlot::Main);
        assert_eq!(widget.size_value(), WidgetSize::Medium);
        let placed = widget.slot(WidgetSlot::Side).size(WidgetSize::Large);
        assert_eq!(placed.slot_value(), WidgetSlot::Side);
        assert_eq!(placed.size_value(), WidgetSize::Large);
    }

    #[tokio::test]
    async fn a_counter_without_a_pool_renders_the_muted_state() {
        let widget = Widget::counter("Users", "users");
        let output = widget
            .run(context(AdminConfig::default(), users_graph()))
            .await
            .expect("the counter renders without a database");
        let html = output.html().to_string();
        assert!(html.contains(r#"class="muted""#), "{html}");
        assert!(html.contains("Not connected"), "{html}");
    }

    #[tokio::test]
    async fn a_widget_handler_receives_its_context() {
        let widget = Widget::new("Metrics", |ctx| async move {
            assert_eq!(ctx.base_path(), "/admin");
            assert!(ctx.graph().is_empty());
            assert!(ctx.pool().is_none());
            assert_eq!(ctx.request().path, "/");
            assert_eq!(ctx.csrf_token(), "token");
            Ok(Html::text("ran"))
        });
        let config = AdminConfig::default().base_path("/admin");
        let output = widget
            .run(context(config, SchemaGraph::new()))
            .await
            .expect("the handler runs");
        assert_eq!(output.html().to_string(), "ran");
    }

    #[tokio::test]
    async fn a_counter_validates_its_table_before_any_sql() {
        let widget = Widget::counter_exact("Users", "users");
        let output = widget
            .run(context(AdminConfig::default(), SchemaGraph::new()))
            .await
            .expect("the counter renders without a database");
        let html = output.html().to_string();
        assert!(html.contains("No table named"), "{html}");
        assert!(
            !html.contains("Not connected"),
            "the graph check runs first: {html}"
        );
    }

    #[derive(askama::Template)]
    #[template(source = "<p>{{ name }}</p>", ext = "html")]
    struct WidgetTemplate {
        name: String,
    }

    #[test]
    fn a_widget_renders_a_registered_template() {
        let config = AdminConfig::default().template(crate::ext::TemplateEntry::new(
            "widget-template",
            |context: &RenderContext| WidgetTemplate {
                name: context.base_path().to_owned(),
            },
        ));
        let widget_context = context(config.base_path("/admin"), SchemaGraph::new());
        let html = widget_context
            .render_template("widget-template")
            .expect("the registered template renders");
        assert!(html.to_string().contains("/admin"), "{html}");
    }

    #[test]
    fn the_render_context_carries_the_widget_context() {
        let widget_context = context(
            AdminConfig::default().base_path("/admin"),
            SchemaGraph::new(),
        );
        let render = RenderContext::from(&widget_context);
        assert_eq!(render.base_path(), widget_context.base_path());
        assert_eq!(render.csrf_token(), widget_context.csrf_token());
        assert_eq!(render.pool().is_none(), widget_context.pool().is_none());
        assert_eq!(render.actor().is_none(), widget_context.actor().is_none());
        assert_eq!(render.graph().is_empty(), widget_context.graph().is_empty());
        assert_eq!(render.request().path, widget_context.request().path);
    }
}
