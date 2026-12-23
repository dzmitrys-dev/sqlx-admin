//! The named template registry: render any Askama template by name.
//!
//! [`TemplateEntry`] stores a factory closure rather than a template instance
//! (Askama's [`Template`](askama::Template) trait is not dyn-compatible), and
//! every registration lives behind the shared [`Handler`] identity wrapper so
//! [`AdminConfig`] stays comparable.

use std::{fmt, sync::Arc};

use sqlx::PgPool;

use super::{Handler, ViewContext};
use crate::{
    config::AdminConfig,
    error::AdminError,
    introspect::SchemaGraph,
    request::{AdminActor, AdminRequest},
};

/// The render closure stored by a [`TemplateEntry`].
type TemplateFn = dyn Fn(&RenderContext) -> Result<String, AdminError> + Send + Sync;

/// Everything a registered template may read while rendering.
///
/// It is a snapshot of the request-scoped context, so a factory closure can
/// take it by reference without borrowing the handler's context.
pub struct RenderContext {
    /// The mount prefix.
    base_path: String,
    /// The signed CSRF token of this request.
    csrf_token: String,
    /// The authenticated principal, when the embedding app provided one.
    actor: Option<AdminActor>,
    /// The database pool, when the panel is connected.
    pool: Option<PgPool>,
    /// The schema graph snapshot.
    graph: SchemaGraph,
    /// The panel configuration.
    config: AdminConfig,
    /// The request that reached the view.
    request: AdminRequest,
}

impl From<&ViewContext> for RenderContext {
    fn from(context: &ViewContext) -> Self {
        Self {
            base_path: context.base_path().to_owned(),
            csrf_token: context.csrf_token().to_owned(),
            actor: context.actor().cloned(),
            pool: context.pool().cloned(),
            graph: context.graph().clone(),
            config: context.config().clone(),
            request: context.request().clone(),
        }
    }
}

impl From<&super::WidgetContext> for RenderContext {
    fn from(context: &super::WidgetContext) -> Self {
        Self {
            base_path: context.base_path().to_owned(),
            csrf_token: context.csrf_token().to_owned(),
            actor: context.actor().cloned(),
            pool: context.pool().cloned(),
            graph: context.graph().clone(),
            config: context.config().clone(),
            request: context.request().clone(),
        }
    }
}

impl RenderContext {
    /// The mount prefix, for building links.
    #[must_use]
    pub fn base_path(&self) -> &str {
        &self.base_path
    }

    /// The signed CSRF token, for forms rendered by the template.
    #[must_use]
    pub fn csrf_token(&self) -> &str {
        &self.csrf_token
    }

    /// The authenticated principal, when the embedding app provided one.
    #[must_use]
    pub fn actor(&self) -> Option<&AdminActor> {
        self.actor.as_ref()
    }

    /// The database pool, when the panel is connected.
    #[must_use]
    pub fn pool(&self) -> Option<&PgPool> {
        self.pool.as_ref()
    }

    /// The schema graph snapshot.
    #[must_use]
    pub fn graph(&self) -> &SchemaGraph {
        &self.graph
    }

    /// The panel configuration.
    #[must_use]
    pub fn config(&self) -> &AdminConfig {
        &self.config
    }

    /// The request that reached the view.
    #[must_use]
    pub fn request(&self) -> &AdminRequest {
        &self.request
    }
}

/// One named template registration.
#[derive(Clone, PartialEq, Eq)]
pub struct TemplateEntry {
    name: String,
    render: Handler<TemplateFn>,
}

impl fmt::Debug for TemplateEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TemplateEntry")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl TemplateEntry {
    /// Registers `factory` under `name`.
    ///
    /// `factory` runs for every render and receives the request-scoped
    /// [`RenderContext`], so the template always renders current values.
    #[must_use]
    pub fn new<T, F>(name: impl Into<String>, factory: F) -> Self
    where
        T: askama::Template + 'static,
        F: Fn(&RenderContext) -> T + Send + Sync + 'static,
    {
        Self {
            name: name.into(),
            render: Handler::new(Arc::new(move |context: &RenderContext| {
                factory(context)
                    .render()
                    .map_err(|error| AdminError::Internal {
                        message: format!("template rendering failed: {error}"),
                    })
            })),
        }
    }

    /// The registration name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Renders the template against `context`.
    pub(crate) fn run(&self, context: &RenderContext) -> Result<String, AdminError> {
        (self.render)(context)
    }
}

#[cfg(test)]
mod tests {
    use super::{RenderContext, TemplateEntry};
    use crate::config::AdminConfig;
    use crate::error::AdminError;
    use crate::ext::ViewContext;
    use crate::introspect::SchemaGraph;
    use crate::request::AdminRequest;
    use crate::response::{AdminResponse, ResponseBody};
    use http::{HeaderMap, Method};

    #[derive(askama::Template)]
    #[template(
        source = "<p>{{ name }}</p><ul>{% for row in rows %}<li>{{ row }}</li>{% endfor %}</ul>",
        ext = "html"
    )]
    struct Hello {
        name: String,
        rows: Vec<String>,
    }

    #[derive(askama::Template)]
    #[template(source = "first", ext = "html")]
    struct First;

    #[derive(askama::Template)]
    #[template(source = "second", ext = "html")]
    struct Second;

    fn view_context(config: AdminConfig) -> ViewContext {
        ViewContext::new(
            AdminRequest::new(
                Method::GET,
                "/views/reports",
                None,
                HeaderMap::new(),
                Vec::new(),
                None,
            ),
            None,
            config.base_path_value().to_owned(),
            "token".to_owned(),
            Vec::new(),
            true,
            "Reports".to_owned(),
            config,
            SchemaGraph::new(),
        )
    }

    fn body(response: AdminResponse) -> String {
        match response.body {
            ResponseBody::Html(html) => html,
            other => format!("{other:?}"),
        }
    }

    #[test]
    fn a_registered_template_renders_with_the_context() {
        let config = AdminConfig::default()
            .base_path("/admin")
            .template(TemplateEntry::new("hello", |context: &RenderContext| {
                Hello {
                    name: context.base_path().to_owned(),
                    rows: vec!["one".to_owned()],
                }
            }));
        let html = body(
            view_context(config)
                .render_template("hello")
                .expect("the template renders"),
        );
        assert!(
            html.contains("<p>/admin</p><ul><li>one</li></ul>"),
            "{html}"
        );
    }

    #[test]
    fn an_unknown_template_name_is_a_typed_error() {
        let error = view_context(AdminConfig::default())
            .render_template("missing")
            .expect_err("an unknown name is an error");
        assert!(matches!(error, AdminError::Internal { .. }), "{error:?}");
    }

    #[test]
    fn a_duplicate_template_name_keeps_the_first_registration() {
        let config = AdminConfig::default()
            .template(TemplateEntry::new("hello", |_: &RenderContext| First))
            .template(TemplateEntry::new("hello", |_: &RenderContext| Second));
        let entry = config.template_named("hello").expect("registered");
        let context = RenderContext::from(&view_context(AdminConfig::default()));
        assert_eq!(entry.run(&context).expect("renders"), "first");
    }

    #[test]
    fn templates_keep_their_registration_order() {
        let config = AdminConfig::default()
            .template(TemplateEntry::new("a", |_: &RenderContext| First))
            .template(TemplateEntry::new("b", |_: &RenderContext| Second));
        let names: Vec<&str> = config
            .templates_value()
            .iter()
            .map(TemplateEntry::name)
            .collect();
        assert_eq!(names, ["a", "b"]);
    }
}
