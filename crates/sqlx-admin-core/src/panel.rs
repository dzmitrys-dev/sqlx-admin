//! The framework-agnostic dispatcher every adapter calls into.

use std::sync::{Arc, RwLock};

use http::{Method, StatusCode};
use sqlx::PgPool;

use crate::{
    config::AdminConfig,
    csrf::CsrfContext,
    error::AdminError,
    introspect::{SchemaGraph, TableInfo},
    query::ListParams,
    request::AdminRequest,
    response::AdminResponse,
    route::{ParseError, ParsedPath, Route, parse_path},
};

/// The admin panel: configuration, database state and the single dispatch
/// entry point.
///
/// Adapters own exactly one instance and forward every request to
/// [`AdminPanel::handle`]; routing, rendering and error mapping all happen
/// here, so both frameworks observe identical behavior.
#[derive(Debug, Clone)]
pub struct AdminPanel {
    config: AdminConfig,
    pool: Option<PgPool>,
    schema: Arc<RwLock<SchemaGraph>>,
}

impl AdminPanel {
    /// Builds a panel from its configuration alone: no database pool and an
    /// empty schema graph.
    ///
    /// Use [`AdminPanel::connect`] when the panel should introspect a live
    /// database.
    #[must_use]
    pub fn new(config: AdminConfig) -> Self {
        Self {
            config,
            pool: None,
            schema: Arc::new(RwLock::new(SchemaGraph::new())),
        }
    }

    /// Builds a panel backed by `pool` and runs the initial introspection.
    ///
    /// Fails with a typed error when the catalog cannot be read; no partial
    /// panel is returned.
    pub async fn connect(config: AdminConfig, pool: PgPool) -> Result<Self, AdminError> {
        let graph = crate::introspect::catalog::introspect(&pool, &config).await?;
        crate::query::audit::ensure_audit_table(&pool).await?;
        Ok(Self {
            config,
            pool: Some(pool),
            schema: Arc::new(RwLock::new(graph)),
        })
    }

    /// Borrows the panel configuration.
    #[must_use]
    pub fn config(&self) -> &AdminConfig {
        &self.config
    }

    /// The database pool, when the panel was connected.
    #[must_use]
    pub fn pool(&self) -> Option<&PgPool> {
        self.pool.as_ref()
    }

    /// Takes a short-lived read lock on the schema graph.
    ///
    /// A poisoned lock is a typed internal error, never a panic. The guard must
    /// not be held across an `await`.
    fn schema_read(&self) -> Result<std::sync::RwLockReadGuard<'_, SchemaGraph>, AdminError> {
        self.schema.read().map_err(|_| AdminError::Internal {
            message: "the schema graph lock is poisoned".to_owned(),
        })
    }

    /// Clones the schema graph for tests and rendering.
    pub fn schema_snapshot(&self) -> Result<SchemaGraph, AdminError> {
        let guard = self.schema_read()?;
        Ok(guard.clone())
    }

    /// Rebuilds the schema graph from the live catalog and swaps it atomically.
    ///
    /// Returns the number of browsable relations after the swap. A panel
    /// without a database pool is a typed error, and a failed rebuild keeps the
    /// previous graph active.
    pub async fn refresh_schema(&self) -> Result<usize, AdminError> {
        let pool = self.pool.as_ref().ok_or_else(|| AdminError::Internal {
            message: "the panel is not connected to a database".to_owned(),
        })?;
        crate::introspect::refresh::refresh_schema(pool, &self.config, &self.schema).await
    }

    /// Returns the panel re-mounted at `base_path`, preserving every other
    /// field.
    ///
    /// Adapters call this instead of rebuilding a panel from its configuration
    /// alone: the panel owns runtime state (the database pool and the schema
    /// graph) that a rebuild would silently discard. The prefix is normalized
    /// through [`AdminConfig::base_path`], which stays the single source of
    /// truth for the mount prefix (D-03 of Phase 2).
    #[must_use]
    pub fn with_base_path(mut self, base_path: &str) -> Self {
        self.config = self.config.clone().base_path(base_path);
        self
    }

    /// Runs one registered custom view with its owned context.
    async fn run_custom_view(
        &self,
        view: &crate::ext::CustomView,
        graph: &SchemaGraph,
        request: AdminRequest,
        csrf: &CsrfContext,
    ) -> Result<AdminResponse, AdminError> {
        let nav_items =
            crate::ui::templates::nav_items(&self.config, graph, None, Some(view.name()));
        // Emptiness comes from the nav entries, not the graph: a panel with
        // custom views but no tables still renders its sidebar.
        let nav_is_empty = nav_items.is_empty();
        let context = crate::ext::ViewContext::new(
            request,
            self.pool.clone(),
            self.config.base_path_value().to_owned(),
            csrf.token().to_owned(),
            nav_items,
            nav_is_empty,
            view.title().to_owned(),
            self.config.clone(),
            graph.clone(),
        );
        view.run(context).await
    }

    /// Runs every registered dashboard widget in registration order.
    ///
    /// The schema graph is passed as an owned snapshot, so no read guard is
    /// held while a widget handler awaits.
    async fn gather_dashboard_widgets(
        &self,
        graph: &SchemaGraph,
        request: &AdminRequest,
        csrf: &CsrfContext,
    ) -> Result<Vec<crate::ext::WidgetOutput>, AdminError> {
        let mut widgets = Vec::new();
        for widget in self.config.dashboard_widgets_value() {
            let context = crate::ext::WidgetContext::new(
                self.config.clone(),
                graph.clone(),
                self.pool.clone(),
                request.clone(),
                csrf.token().to_owned(),
            );
            widgets.push(widget.run(context).await?);
        }
        Ok(widgets)
    }

    /// Dispatches one owned request to its handler.
    ///
    /// The dispatcher is async because handlers perform database I/O (SQLx is
    /// asynchronous); every adapter awaits this entry point.
    ///
    /// Returns the rendered response on success, or a typed [`AdminError`]
    /// that adapters turn into a response with [`AdminError::into_response`].
    ///
    /// `HEAD` is treated as `GET` for the allow-list decision: an HTTP `HEAD`
    /// is a `GET` without a body, so a route that answers `GET` must not
    /// answer `405` to it (the adapter drops the body).
    pub async fn handle(&self, request: AdminRequest) -> Result<AdminResponse, AdminError> {
        let csrf = CsrfContext::from_request(&self.config, &request.cookies)?;
        let mut response = self.dispatch(request, &csrf).await?;
        if let Some(cookie) = csrf.set_cookie() {
            response.cookies.push(cookie.to_owned());
        }
        Ok(response)
    }

    /// Routes one request and renders its answer.
    async fn dispatch(
        &self,
        request: AdminRequest,
        csrf: &CsrfContext,
    ) -> Result<AdminResponse, AdminError> {
        let method = request.method.clone();
        let path = request.path.clone();
        let query_string = request.query_string.clone();
        // Compute the effective method instead of mutating the request.
        let effective = if method == Method::HEAD {
            Method::GET
        } else {
            method
        };
        match parse_path(&path) {
            Ok(ParsedPath::Redirect(to)) => {
                // Adapters deliver the query separately; a query already
                // embedded in the path must never be appended twice.
                let location = match query_string {
                    Some(query) if !query.is_empty() && !to.contains('?') => {
                        format!("{to}?{query}")
                    },
                    _ => to,
                };
                Ok(AdminResponse::redirect(&format!(
                    "{}{location}",
                    self.config.base_path_value()
                )))
            },
            Ok(ParsedPath::Route(route)) => {
                if !route.allows(&effective) {
                    return Err(AdminError::MethodNotAllowed {
                        allowed: route.allowed_methods().to_vec(),
                    });
                }
                // The allowlist proof: a table name is resolved through the
                // graph before any handler can see it. A name the graph does
                // not own is a 404 here, so it can never reach SQL.
                if let Route::Dashboard = &route {
                    let graph = self.schema_snapshot()?;
                    if let Some(name) = self.config.home_view_value()
                        && let Some(view) = self.config.custom_view_named(name)
                    {
                        return self.run_custom_view(view, &graph, request, csrf).await;
                    }
                    // Widgets gather only after the home_view short-circuit:
                    // a configured home view replaces the whole dashboard.
                    let widgets = self
                        .gather_dashboard_widgets(&graph, &request, csrf)
                        .await?;
                    return crate::ui::templates::dashboard_page(
                        &self.config,
                        &graph,
                        refreshed_tables(query_string.as_deref()),
                        csrf.token(),
                        widgets,
                    );
                }
                if let Route::Asset { path } = &route {
                    return crate::ui::assets::serve_asset(path);
                }
                if let Route::CustomView { name } = &route {
                    let graph = self.schema_snapshot()?;
                    let Some(view) = self.config.custom_view_named(name) else {
                        return Err(AdminError::NotFound { path });
                    };
                    return self.run_custom_view(view, &graph, request, csrf).await;
                }
                if let Route::FkLookup { table } = &route {
                    let graph = self.schema_snapshot()?;
                    let pool = self.pool.as_ref().ok_or_else(|| AdminError::Internal {
                        message: "the panel is not connected to a database".to_owned(),
                    })?;
                    let term = query_param(query_string.as_deref(), "q");
                    return crate::query::lookup::lookup(
                        pool,
                        &self.config,
                        &graph,
                        table,
                        term.as_deref(),
                    )
                    .await;
                }
                if let Route::List { table } = &route {
                    let graph = self.schema_snapshot()?;
                    let Some(info) = graph.table(table) else {
                        return crate::ui::templates::error_page(
                            &self.config,
                            &graph,
                            &AdminError::NotFound { path },
                            crate::ui::templates::ErrorContext::Table,
                            csrf.token(),
                        );
                    };
                    let pool = self.pool.as_ref().ok_or_else(|| AdminError::Internal {
                        message: "the panel is not connected to a database".to_owned(),
                    })?;
                    let params = match ListParams::parse(query_string.as_deref()) {
                        Ok(params) => params,
                        Err(error) => {
                            return crate::query::list::list_error_page(
                                &self.config,
                                &graph,
                                info,
                                crate::query::list::ListRequest {
                                    raw_query: query_string.as_deref(),
                                    csrf_token: csrf.token(),
                                },
                                &error,
                            );
                        },
                    };
                    let list_request = crate::query::list::ListRequest {
                        raw_query: query_string.as_deref(),
                        csrf_token: csrf.token(),
                    };
                    return match crate::query::list::list_page(
                        &self.config,
                        &graph,
                        pool,
                        info,
                        &params,
                        list_request,
                    )
                    .await
                    {
                        // A rejected sort/search column renders the styled list
                        // banner instead of a bare-text 400 page.
                        Err(error @ AdminError::BadRequest { .. }) => {
                            crate::query::list::list_error_page(
                                &self.config,
                                &graph,
                                info,
                                crate::query::list::ListRequest {
                                    raw_query: query_string.as_deref(),
                                    csrf_token: csrf.token(),
                                },
                                &error,
                            )
                        },
                        other => other,
                    };
                }
                if let Route::Row { table, pk } = &route {
                    let graph = self.schema_snapshot()?;
                    let Some(info) = graph.table(table) else {
                        return crate::ui::templates::error_page(
                            &self.config,
                            &graph,
                            &AdminError::NotFound { path },
                            crate::ui::templates::ErrorContext::Record,
                            csrf.token(),
                        );
                    };
                    let pool = self.pool.as_ref().ok_or_else(|| AdminError::Internal {
                        message: "the panel is not connected to a database".to_owned(),
                    })?;
                    if effective == Method::POST {
                        self.authorize_mutation(&request)?;
                        let fields = crate::form::create_form(&graph, info);
                        let values = crate::form::parse_form(&fields, &request.body_bytes)?;
                        self.reject_masked(info, &fields, &values)?;
                        let key = crate::query::PrimaryKey::decode(pk)?;
                        let audit = crate::query::audit::AuditContext {
                            actor: request.actor.as_ref(),
                            masked: self.config.masked_columns_value(),
                        };
                        match crate::query::write::update_record(
                            pool, info, &key, &fields, &values, &audit,
                        )
                        .await
                        {
                            Ok(()) => {
                                let location =
                                    key.href(self.config.base_path_value(), info.id().name());
                                let mut response = AdminResponse::redirect(&location);
                                response.status = StatusCode::SEE_OTHER;
                                return Ok(response);
                            },
                            Err(crate::query::write::WriteError::Constraint(messages)) => {
                                let heading = format!("Edit {} {}", info.id().name(), pk);
                                let action = format!(
                                    "{}/{}/{}",
                                    self.config.base_path_value(),
                                    info.id().name(),
                                    pk
                                );
                                return self.render_form_error(
                                    &graph,
                                    info,
                                    &fields,
                                    &values,
                                    crate::ui::templates::FormRequest {
                                        heading: &heading,
                                        action: &action,
                                        csrf_token: csrf.token(),
                                        errors: &messages,
                                    },
                                );
                            },
                            Err(crate::query::write::WriteError::Admin(error)) => {
                                return Err(error);
                            },
                        }
                    }
                    let error_note = query_param(query_string.as_deref(), "error");
                    return crate::query::detail::detail_page(
                        &self.config,
                        &graph,
                        pool,
                        info,
                        crate::query::detail::DetailRequest {
                            pk_segment: pk,
                            csrf_token: csrf.token(),
                            error: error_note.as_deref(),
                        },
                    )
                    .await;
                }
                if let Route::RowAction { table, pk, action } = &route {
                    let graph = self.schema_snapshot()?;
                    let Some(info) = graph.table(table) else {
                        return crate::ui::templates::error_page(
                            &self.config,
                            &graph,
                            &AdminError::NotFound { path },
                            crate::ui::templates::ErrorContext::Record,
                            csrf.token(),
                        );
                    };
                    let Some(registered) = self.config.row_action_named(info.id().name(), action)
                    else {
                        return Err(AdminError::NotFound { path });
                    };
                    let required = match registered.method() {
                        crate::ext::ActionMethod::Get => Method::GET,
                        crate::ext::ActionMethod::Post => Method::POST,
                    };
                    if effective != required {
                        return Err(AdminError::MethodNotAllowed {
                            allowed: vec![required],
                        });
                    }
                    if required == Method::POST {
                        self.authorize_mutation(&request)?;
                    }
                    let key = crate::query::PrimaryKey::decode(pk)?;
                    let context = crate::ext::ActionContext::new(
                        self.config.clone(),
                        self.pool.clone(),
                        info.clone(),
                        key,
                        pk.clone(),
                        action.clone(),
                        csrf.token().to_owned(),
                        request,
                        graph.clone(),
                    );
                    return registered.run(context).await;
                }
                if let Route::BulkAction { table, action } = &route {
                    let graph = self.schema_snapshot()?;
                    let Some(info) = graph.table(table) else {
                        return crate::ui::templates::error_page(
                            &self.config,
                            &graph,
                            &AdminError::NotFound { path },
                            crate::ui::templates::ErrorContext::Record,
                            csrf.token(),
                        );
                    };
                    let Some(registered) = self.config.bulk_action_named(info.id().name(), action)
                    else {
                        return Err(AdminError::NotFound { path });
                    };
                    // The route allows POST only, so a GET never reaches here;
                    // the gate is read-only first, then CSRF (T-07-10).
                    self.authorize_mutation(&request)?;
                    let body = std::str::from_utf8(&request.body_bytes).map_err(|_| {
                        AdminError::BadRequest {
                            message: "the request body is not UTF-8".to_owned(),
                        }
                    })?;
                    let pairs = serde_urlencoded::from_str::<Vec<(String, String)>>(body).map_err(
                        |error| AdminError::BadRequest {
                            message: format!(
                                "the request body is not a urlencoded pair list: {error}"
                            ),
                        },
                    )?;
                    // Every selected key is decoded and arity-checked against
                    // the graph-owned table before the handler sees it
                    // (T-07-11); duplicates collapse into their first position.
                    let mut keys: Vec<crate::query::PrimaryKey> = Vec::new();
                    for (_, value) in pairs.iter().filter(|(name, _)| name == "pk") {
                        let key = crate::query::PrimaryKey::decode(value)?;
                        if !keys.contains(&key) {
                            keys.push(key);
                        }
                    }
                    if keys.is_empty() {
                        return Err(AdminError::BadRequest {
                            message: "select at least one row".to_owned(),
                        });
                    }
                    let expected = info.primary_key().len();
                    if let Some(key) = keys.iter().find(|key| key.len() != expected) {
                        return Err(AdminError::BadRequest {
                            message: format!(
                                "primary key for {} expects {expected} component(s), got {}",
                                info.id().name(),
                                key.len()
                            ),
                        });
                    }
                    let context = crate::ext::BulkActionContext::new(
                        self.config.clone(),
                        graph.clone(),
                        self.pool.clone(),
                        info.clone(),
                        keys,
                        action.clone(),
                        csrf.token().to_owned(),
                        request,
                    );
                    return registered.run(context).await;
                }
                if let Route::New { table } = &route {
                    let graph = self.schema_snapshot()?;
                    let Some(info) = graph.table(table) else {
                        return crate::ui::templates::error_page(
                            &self.config,
                            &graph,
                            &AdminError::NotFound { path },
                            crate::ui::templates::ErrorContext::Table,
                            csrf.token(),
                        );
                    };
                    let fields = crate::form::create_form(&graph, info);
                    let action =
                        format!("{}/{}/new", self.config.base_path_value(), info.id().name());
                    let heading = format!("New {}", info.id().name());
                    if effective == Method::POST {
                        self.authorize_mutation(&request)?;
                        let values = crate::form::parse_form(&fields, &request.body_bytes)?;
                        self.reject_masked(info, &fields, &values)?;
                        let pool = self.pool.as_ref().ok_or_else(|| AdminError::Internal {
                            message: "the panel is not connected to a database".to_owned(),
                        })?;
                        let audit = crate::query::audit::AuditContext {
                            actor: request.actor.as_ref(),
                            masked: self.config.masked_columns_value(),
                        };
                        let key = match crate::query::write::create_record(
                            pool, info, &fields, &values, &audit,
                        )
                        .await
                        {
                            Ok(key) => key,
                            Err(crate::query::write::WriteError::Constraint(messages)) => {
                                return self.render_form_error(
                                    &graph,
                                    info,
                                    &fields,
                                    &values,
                                    crate::ui::templates::FormRequest {
                                        heading: &heading,
                                        action: &action,
                                        csrf_token: csrf.token(),
                                        errors: &messages,
                                    },
                                );
                            },
                            Err(crate::query::write::WriteError::Admin(error)) => {
                                return Err(error);
                            },
                        };
                        let location = key.href(self.config.base_path_value(), info.id().name());
                        let mut response = AdminResponse::redirect(&location);
                        response.status = StatusCode::SEE_OTHER;
                        return Ok(response);
                    }
                    return crate::ui::templates::form_page(
                        &self.config,
                        &graph,
                        info,
                        &fields,
                        crate::ui::templates::FormRequest {
                            heading: &heading,
                            action: &action,
                            csrf_token: csrf.token(),
                            errors: &[],
                        },
                    );
                }
                if let Route::Edit { table, pk } = &route {
                    let graph = self.schema_snapshot()?;
                    let Some(info) = graph.table(table) else {
                        return crate::ui::templates::error_page(
                            &self.config,
                            &graph,
                            &AdminError::NotFound { path },
                            crate::ui::templates::ErrorContext::Record,
                            csrf.token(),
                        );
                    };
                    let pool = self.pool.as_ref().ok_or_else(|| AdminError::Internal {
                        message: "the panel is not connected to a database".to_owned(),
                    })?;
                    let fields =
                        crate::form::edit_form(pool, &self.config, &graph, info, pk).await?;
                    let action = format!(
                        "{}/{}/{}",
                        self.config.base_path_value(),
                        info.id().name(),
                        pk
                    );
                    let heading = format!("Edit {} {}", info.id().name(), pk);
                    return crate::ui::templates::form_page(
                        &self.config,
                        &graph,
                        info,
                        &fields,
                        crate::ui::templates::FormRequest {
                            heading: &heading,
                            action: &action,
                            csrf_token: csrf.token(),
                            errors: &[],
                        },
                    );
                }
                if let Route::Delete { table, pk } = &route {
                    let graph = self.schema_snapshot()?;
                    let Some(info) = graph.table(table) else {
                        return crate::ui::templates::error_page(
                            &self.config,
                            &graph,
                            &AdminError::NotFound { path },
                            crate::ui::templates::ErrorContext::Record,
                            csrf.token(),
                        );
                    };
                    self.authorize_mutation(&request)?;
                    let pool = self.pool.as_ref().ok_or_else(|| AdminError::Internal {
                        message: "the panel is not connected to a database".to_owned(),
                    })?;
                    let key = crate::query::PrimaryKey::decode(pk)?;
                    let audit = crate::query::audit::AuditContext {
                        actor: request.actor.as_ref(),
                        masked: self.config.masked_columns_value(),
                    };
                    if let Err(error) =
                        crate::query::write::delete_record(pool, info, &key, &audit).await
                    {
                        let AdminError::BadRequest { message } = error else {
                            return Err(error);
                        };
                        let encoded = percent_encoding::utf8_percent_encode(
                            &message,
                            percent_encoding::NON_ALPHANUMERIC,
                        );
                        let location = format!(
                            "{}/{}/{}?error={encoded}",
                            self.config.base_path_value(),
                            info.id().name(),
                            pk
                        );
                        let mut response = AdminResponse::redirect(&location);
                        response.status = StatusCode::SEE_OTHER;
                        return Ok(response);
                    }
                    let location =
                        format!("{}/{}", self.config.base_path_value(), info.id().name());
                    let mut response = AdminResponse::redirect(&location);
                    response.status = StatusCode::SEE_OTHER;
                    return Ok(response);
                }
                if matches!(route, Route::SchemaRefresh) {
                    match self.refresh_schema().await {
                        Ok(tables) => {
                            let location =
                                format!("{}/?refreshed={tables}", self.config.base_path_value());
                            let mut response = AdminResponse::redirect(&location);
                            response.status = StatusCode::SEE_OTHER;
                            return Ok(response);
                        },
                        Err(error) => {
                            let graph = self.schema_snapshot()?;
                            return crate::ui::templates::error_page(
                                &self.config,
                                &graph,
                                &error,
                                crate::ui::templates::ErrorContext::Refresh,
                                csrf.token(),
                            );
                        },
                    }
                }
                if let Route::AuditLogs = &route {
                    let graph = self.schema_snapshot()?;
                    let pool = self.pool.as_ref().ok_or_else(|| AdminError::Internal {
                        message: "the panel is not connected to a database".to_owned(),
                    })?;
                    let table_filter =
                        query_param(query_string.as_deref(), "table").unwrap_or_default();
                    let actor_filter =
                        query_param(query_string.as_deref(), "actor").unwrap_or_default();
                    let action_filter =
                        query_param(query_string.as_deref(), "action").unwrap_or_default();
                    let entries = crate::query::audit::audit_entries(
                        pool,
                        non_empty(&table_filter),
                        non_empty(&actor_filter),
                        non_empty(&action_filter),
                    )
                    .await?;
                    return crate::ui::templates::audit_page(
                        &self.config,
                        &graph,
                        entries,
                        (table_filter, actor_filter, action_filter),
                        csrf.token(),
                    );
                }
                Err(AdminError::NotImplemented { route })
            },
            Err(ParseError::NotFound) => Err(AdminError::NotFound { path }),
            Err(other) => Err(AdminError::BadRequest {
                message: other.to_string(),
            }),
        }
    }

    /// The mutation gate: read-only first, then CSRF.
    ///
    /// The token comes from the `X-CSRF-Token` header (Alpine fetches) or the
    /// `_csrf` form pair (plain form posts).
    fn authorize_mutation(&self, request: &AdminRequest) -> Result<(), AdminError> {
        if self.config.read_only_value() {
            return Err(AdminError::ReadOnly);
        }
        let token = request
            .headers
            .get(crate::csrf::CSRF_HEADER)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
            .or_else(|| form_token(&request.body_bytes));
        crate::csrf::verify(
            self.config.csrf_secret_value(),
            &request.cookies,
            token.as_deref(),
        )
    }

    /// Rejects a submitted write to a masked column before any SQL.
    fn reject_masked(
        &self,
        table: &TableInfo,
        fields: &[crate::form::FormField],
        values: &[crate::form::FieldValue],
    ) -> Result<(), AdminError> {
        crate::ext::reject_masked_write(&self.config, table, fields, values)
    }

    /// Re-renders a form with the submitted values and constraint messages.
    fn render_form_error(
        &self,
        graph: &SchemaGraph,
        table: &TableInfo,
        fields: &[crate::form::FormField],
        values: &[crate::form::FieldValue],
        request: crate::ui::templates::FormRequest<'_>,
    ) -> Result<AdminResponse, AdminError> {
        let fields = crate::form::apply_values(fields, values);
        let mut response =
            crate::ui::templates::form_page(&self.config, graph, table, &fields, request)?;
        response.status = StatusCode::BAD_REQUEST;
        Ok(response)
    }
}

/// The `_csrf` form pair of a submitted body, when present.
fn form_token(body: &[u8]) -> Option<String> {
    let body = std::str::from_utf8(body).ok()?;
    let pairs = serde_urlencoded::from_str::<Vec<(String, String)>>(body).ok()?;
    pairs
        .into_iter()
        .find_map(|(key, value)| (key == "_csrf").then_some(value))
}

/// The `refreshed` count from a dashboard query string, when it parses.
///
/// An unparsable value renders no banner - never an error (UI-SPEC Refresh).
fn refreshed_tables(query: Option<&str>) -> Option<u64> {
    query_param(query, "refreshed").and_then(|value| value.parse().ok())
}

/// One decoded query parameter, when present.
fn query_param(query: Option<&str>, name: &str) -> Option<String> {
    let pairs: Vec<(String, String)> =
        serde_urlencoded::from_str(query.unwrap_or_default()).ok()?;
    pairs
        .into_iter()
        .find_map(|(key, value)| (key == name).then_some(value))
}

/// The value when it is not empty.
fn non_empty(value: &str) -> Option<&str> {
    (!value.is_empty()).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::AdminPanel;
    use crate::{
        config::AdminConfig,
        csrf::{CSRF_COOKIE, CsrfContext},
        error::AdminError,
        request::AdminRequest,
        response::ResponseBody,
        route::{ParsedPath, Route, parse_path},
    };
    use http::{
        HeaderMap, HeaderValue, Method, StatusCode,
        header::{ALLOW, CONTENT_TYPE, LOCATION},
    };

    /// Builds a minimal owned request for `method` + `path`.
    fn request(method: Method, path: &str) -> AdminRequest {
        AdminRequest {
            method,
            path: path.to_owned(),
            query_string: None,
            headers: HeaderMap::new(),
            cookies: Vec::new(),
            body_bytes: Vec::new(),
            actor: None,
        }
    }

    /// Builds a minimal owned request carrying an adapter-shaped query string.
    fn request_with_query(method: Method, path: &str, query: Option<&str>) -> AdminRequest {
        AdminRequest {
            query_string: query.map(str::to_owned),
            ..request(method, path)
        }
    }

    /// A panel with the default configuration (mounted at the root).
    fn panel() -> AdminPanel {
        AdminPanel::new(AdminConfig::default())
    }

    /// A panel whose graph owns one `public.users` relation.
    fn panel_with_table() -> AdminPanel {
        panel_with_table_config(AdminConfig::default())
    }

    /// A panel built from `config` whose graph owns one `public.users` relation.
    fn panel_with_table_config(config: AdminConfig) -> AdminPanel {
        let panel = AdminPanel::new(config);
        panel
            .schema
            .write()
            .unwrap()
            .insert_table(crate::introspect::TableInfo::new(
                crate::introspect::TableId::new("public", "users"),
                crate::introspect::RelationKind::Table,
                Vec::new(),
                vec!["id".to_owned()],
                Vec::new(),
                None,
            ));
        panel
    }

    #[tokio::test]
    async fn every_documented_route_reaches_the_dispatcher() {
        let result = panel().handle(request(Method::GET, "/audit-logs")).await;
        assert!(
            matches!(&result, Err(AdminError::Internal { .. })),
            "/audit-logs reaches its handler (which needs a pool): {result:?}"
        );
        assert!(matches!(
            parse_path("/audit-logs"),
            Ok(ParsedPath::Route(Route::AuditLogs))
        ));
    }

    #[tokio::test]
    async fn embedded_assets_are_served() {
        assert!(matches!(
            parse_path("/assets/css/admin.css"),
            Ok(ParsedPath::Route(Route::Asset { .. }))
        ));
        let response = panel()
            .handle(request(Method::GET, "/assets/css/admin.css"))
            .await
            .unwrap();
        assert_eq!(response.status, StatusCode::OK);
        assert_eq!(
            response.headers.get(CONTENT_TYPE).unwrap(),
            "text/css; charset=utf-8"
        );
        assert_eq!(
            response.headers.get("x-content-type-options").unwrap(),
            "nosniff"
        );

        let error = panel()
            .handle(request(Method::GET, "/assets/css/app.css"))
            .await
            .unwrap_err();
        assert!(matches!(error, AdminError::NotFound { .. }));
    }

    #[tokio::test]
    async fn table_routes_answer_404_when_the_graph_does_not_own_the_name() {
        for path in ["/users", "/users/new", "/users/42"] {
            let response = panel()
                .handle(request(Method::GET, path))
                .await
                .expect("the error page renders");
            assert_eq!(response.status, StatusCode::NOT_FOUND, "{path}");
            assert!(
                matches!(response.body, ResponseBody::Html(ref html) if html.contains("not found")),
                "{path}"
            );
        }
    }

    #[tokio::test]
    async fn a_graph_owned_table_reaches_the_dispatcher() {
        let panel = panel_with_table();
        for path in ["/users", "/users/42"] {
            let error = panel.handle(request(Method::GET, path)).await.unwrap_err();
            assert!(
                matches!(error, AdminError::Internal { .. }),
                "a graph-owned table must reach its handler (which needs a pool): {path}"
            );
        }
        assert!(matches!(
            parse_path("/users/42"),
            Ok(ParsedPath::Route(Route::Row { .. }))
        ));
    }

    #[tokio::test]
    async fn a_wrong_method_is_405_with_an_allow_header() {
        let error = panel()
            .handle(request(Method::POST, "/"))
            .await
            .unwrap_err();
        assert!(
            matches!(&error, AdminError::MethodNotAllowed { allowed } if allowed.as_slice() == [Method::GET]),
            "expected MethodNotAllowed with [GET], got {error:?}"
        );
        let response = error.into_response();
        assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(response.headers.get(ALLOW).unwrap(), "GET");
    }

    #[tokio::test]
    async fn head_is_treated_like_get() {
        let panel = panel();
        let get = panel
            .handle(request(Method::GET, "/"))
            .await
            .expect("GET renders");
        let cookie = get
            .cookies
            .first()
            .and_then(|cookie| cookie.split(';').next())
            .expect("the first response sets the CSRF cookie");
        let (name, value) = cookie.split_once('=').expect("the cookie has a value");
        let mut head_request = request(Method::HEAD, "/");
        head_request.cookies = vec![(name.to_owned(), value.to_owned())];
        let head = panel.handle(head_request).await.expect("HEAD renders");
        assert_eq!(get.status, head.status);
        assert_eq!(get.headers, head.headers);
        assert_eq!(get.body, head.body);
        assert!(matches!(
            parse_path("/"),
            Ok(ParsedPath::Route(Route::Dashboard))
        ));
    }

    #[tokio::test]
    async fn a_registered_custom_view_renders_in_the_shell() {
        use crate::ext::CustomView;

        let panel = AdminPanel::new(AdminConfig::default().custom_view(CustomView::new(
            "reports",
            "Reports",
            |ctx| async move {
                assert_eq!(ctx.title(), "Reports");
                ctx.page("<p>custom body</p>")
            },
        )));
        let response = panel
            .handle(request(Method::GET, "/views/reports"))
            .await
            .expect("the view renders");
        assert_eq!(response.status, StatusCode::OK);
        assert!(
            matches!(response.body, ResponseBody::Html(ref html) if html.contains("custom body") && html.contains("Reports")),
        );
    }

    #[tokio::test]
    async fn an_unregistered_custom_view_is_404() {
        let error = panel()
            .handle(request(Method::GET, "/views/missing"))
            .await
            .unwrap_err();
        assert!(matches!(error, AdminError::NotFound { .. }));
    }

    #[tokio::test]
    async fn ext_custom_view_renders_escaped_html() {
        use crate::ext::{CustomView, Html};

        let panel = AdminPanel::new(AdminConfig::default().base_path("/admin").custom_view(
            CustomView::new("toolkit", "Toolkit", |ctx| async move {
                assert_eq!(ctx.config().base_path_value(), "/admin");
                assert!(ctx.graph().is_empty());
                ctx.page_html(Html::text("<script>x</script>"))
            }),
        ));
        let response = panel
            .handle(request(Method::GET, "/views/toolkit"))
            .await
            .expect("the view renders");
        assert_eq!(response.status, StatusCode::OK);
        let html = match response.body {
            ResponseBody::Html(html) => html,
            other => format!("{other:?}"),
        };
        assert!(html.contains("&#60;script&#62;"), "{html}");
        assert!(!html.contains("<script>"), "{html}");
        // The custom view is listed even though the schema graph is empty.
        assert!(html.contains("/admin/views/toolkit"), "{html}");
    }

    #[tokio::test]
    async fn the_home_view_replaces_the_dashboard() {
        use crate::ext::CustomView;

        let panel = AdminPanel::new(
            AdminConfig::default()
                .custom_view(CustomView::new("home", "Home", |ctx| async move {
                    ctx.page("<p>my dashboard</p>")
                }))
                .home_view("home"),
        );
        let response = panel
            .handle(request(Method::GET, "/"))
            .await
            .expect("the home view renders");
        assert!(
            matches!(response.body, ResponseBody::Html(ref html) if html.contains("my dashboard")),
        );
    }

    #[tokio::test]
    async fn a_missing_home_view_falls_back_to_the_dashboard() {
        let panel = AdminPanel::new(AdminConfig::default().home_view("missing"));
        let response = panel
            .handle(request(Method::GET, "/"))
            .await
            .expect("the dashboard renders");
        assert!(matches!(response.body, ResponseBody::Html(ref html) if html.contains("Admin")),);
    }

    #[tokio::test]
    async fn dashboard_widgets_run_on_the_built_in_dashboard() {
        use crate::ext::{Html, Widget};
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };

        let ran = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&ran);
        let panel = AdminPanel::new(AdminConfig::default().dashboard_widget(Widget::new(
            "Metrics",
            move |_ctx| {
                let flag = Arc::clone(&flag);
                async move {
                    flag.store(true, Ordering::SeqCst);
                    Ok(Html::text("metrics"))
                }
            },
        )));
        panel
            .handle(request(Method::GET, "/"))
            .await
            .expect("the dashboard renders");
        assert!(ran.load(Ordering::SeqCst), "the widget handler ran");
    }

    #[tokio::test]
    async fn a_home_view_short_circuits_before_the_widgets() {
        use crate::ext::{CustomView, Html, Widget};
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };

        let ran = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&ran);
        let panel = AdminPanel::new(
            AdminConfig::default()
                .custom_view(CustomView::new("home", "Home", |ctx| async move {
                    ctx.page("<p>my dashboard</p>")
                }))
                .home_view("home")
                .dashboard_widget(Widget::new("Metrics", move |_ctx| {
                    let flag = Arc::clone(&flag);
                    async move {
                        flag.store(true, Ordering::SeqCst);
                        Ok(Html::text("metrics"))
                    }
                })),
        );
        panel
            .handle(request(Method::GET, "/"))
            .await
            .expect("the home view renders");
        assert!(!ran.load(Ordering::SeqCst), "the home view wins");
    }

    #[tokio::test]
    async fn a_widget_error_propagates_from_the_dashboard() {
        use crate::ext::{Html, Widget};

        let panel = AdminPanel::new(AdminConfig::default().dashboard_widget(Widget::new(
            "Broken",
            |_ctx| async move {
                Err::<Html, AdminError>(AdminError::Internal {
                    message: "widget boom".to_owned(),
                })
            },
        )));
        let error = panel.handle(request(Method::GET, "/")).await.unwrap_err();
        assert!(matches!(&error, AdminError::Internal { .. }), "{error:?}");
    }

    #[tokio::test]
    async fn a_dashboard_widget_renders_on_the_dashboard() {
        use crate::ext::{Html, Widget};

        let panel = AdminPanel::new(
            AdminConfig::default().dashboard_widget(Widget::new("Metrics", |_ctx| async move {
                Ok(Html::raw(r#"<p id="widget-body">42</p>"#))
            })),
        );
        let response = panel
            .handle(request(Method::GET, "/"))
            .await
            .expect("the dashboard renders");
        assert!(
            matches!(response.body, ResponseBody::Html(ref html) if html.contains(r#"<p id="widget-body">42</p>"#)),
        );
    }

    #[tokio::test]
    async fn a_get_row_action_runs_with_the_row_context() {
        use crate::ext::RowAction;

        let panel = panel_with_table_config(AdminConfig::default().row_action(RowAction::new(
            "users",
            "inspect",
            "Inspect",
            |ctx| async move {
                assert_eq!(ctx.table().id().name(), "users");
                assert_eq!(ctx.pk_segment(), "42");
                assert_eq!(ctx.action(), "inspect");
                assert_eq!(ctx.primary_key().encode(), "42");
                assert!(ctx.pool().is_none());
                Ok(ctx.redirect_to_row())
            },
        )));
        let response = panel
            .handle(request(Method::GET, "/users/42/actions/inspect"))
            .await
            .expect("the action runs");
        assert_eq!(response.status, StatusCode::SEE_OTHER);
        assert_eq!(response.headers.get(LOCATION).unwrap(), "/users/42");
    }

    #[tokio::test]
    async fn a_post_row_action_needs_the_post_method() {
        use crate::ext::RowAction;

        let panel = panel_with_table_config(
            AdminConfig::default().row_action(
                RowAction::new("users", "refund", "Refund", |ctx| async move {
                    Ok(ctx.redirect_to_list())
                })
                .post(),
            ),
        );
        let error = panel
            .handle(request(Method::GET, "/users/42/actions/refund"))
            .await
            .unwrap_err();
        assert!(
            matches!(&error, AdminError::MethodNotAllowed { allowed } if allowed.as_slice() == [Method::POST]),
            "{error:?}"
        );
    }

    #[tokio::test]
    async fn a_post_row_action_requires_csrf() {
        use crate::ext::RowAction;

        let panel = panel_with_table_config(
            AdminConfig::default().row_action(
                RowAction::new("users", "refund", "Refund", |ctx| async move {
                    Ok(ctx.redirect_to_list())
                })
                .post(),
            ),
        );
        let error = panel
            .handle(request(Method::POST, "/users/42/actions/refund"))
            .await
            .unwrap_err();
        assert!(matches!(error, AdminError::CsrfInvalid), "{error:?}");
    }

    #[tokio::test]
    async fn an_unregistered_row_action_is_404() {
        let error = panel_with_table()
            .handle(request(Method::GET, "/users/42/actions/nope"))
            .await
            .unwrap_err();
        assert!(matches!(error, AdminError::NotFound { .. }));
    }

    #[tokio::test]
    async fn a_row_action_on_an_unknown_table_is_404() {
        let response = panel()
            .handle(request(Method::GET, "/nope/42/actions/x"))
            .await
            .expect("the error page renders");
        assert_eq!(response.status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn dashboard_renders_the_empty_schema() {
        let response = panel()
            .handle(request(Method::GET, "/"))
            .await
            .expect("the dashboard renders");
        assert_eq!(response.status, StatusCode::OK);
        assert!(matches!(
            response.body,
            ResponseBody::Html(ref html) if html.contains("No tables in the allowed schemas.")
        ));
        assert!(matches!(
            parse_path("/"),
            Ok(ParsedPath::Route(Route::Dashboard))
        ));
    }

    #[tokio::test]
    async fn options_is_405_with_the_routes_allow_list() {
        let error = panel()
            .handle(request(Method::OPTIONS, "/"))
            .await
            .unwrap_err();
        assert!(matches!(error, AdminError::MethodNotAllowed { .. }));
        let response = error.into_response();
        assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(response.headers.get(ALLOW).unwrap(), "GET");
    }

    #[tokio::test]
    async fn schema_refresh_accepts_post() {
        for method in [Method::GET, Method::POST] {
            let response = panel()
                .handle(request(method, "/schema/refresh"))
                .await
                .expect("the refresh handler renders its error page");
            assert_eq!(response.status, StatusCode::INTERNAL_SERVER_ERROR);
            assert!(matches!(
                response.body,
                ResponseBody::Html(ref html) if html.contains("Schema refresh failed")
            ));
        }
    }

    #[tokio::test]
    async fn a_non_canonical_path_redirects() {
        let response = panel()
            .handle(request(Method::GET, "/users/"))
            .await
            .unwrap();
        assert_eq!(response.status, StatusCode::MOVED_PERMANENTLY);
        assert_eq!(response.headers.get(LOCATION).unwrap(), "/users");
        assert_eq!(response.body, ResponseBody::Empty);
    }

    #[tokio::test]
    async fn a_redirect_preserves_the_adapter_query_string() {
        let response = panel()
            .handle(request_with_query(Method::GET, "/users/", Some("page=2")))
            .await
            .unwrap();
        assert_eq!(response.status, StatusCode::MOVED_PERMANENTLY);
        assert_eq!(response.headers.get(LOCATION).unwrap(), "/users?page=2");
    }

    #[tokio::test]
    async fn a_redirect_renders_the_base_path_before_the_query() {
        let panel = AdminPanel::new(AdminConfig::default().base_path("/admin"));
        let response = panel
            .handle(request_with_query(Method::GET, "/users/", Some("page=2")))
            .await
            .unwrap();
        assert_eq!(response.status, StatusCode::MOVED_PERMANENTLY);
        assert_eq!(
            response.headers.get(LOCATION).unwrap(),
            "/admin/users?page=2"
        );
    }

    #[tokio::test]
    async fn an_inline_query_survives_a_redirect_without_a_query_string() {
        let response = panel()
            .handle(request_with_query(Method::GET, "/users/?page=2", None))
            .await
            .unwrap();
        assert_eq!(response.headers.get(LOCATION).unwrap(), "/users?page=2");
    }

    #[tokio::test]
    async fn an_inline_query_is_never_duplicated() {
        let response = panel()
            .handle(request_with_query(
                Method::GET,
                "/users/?page=2",
                Some("page=3"),
            ))
            .await
            .unwrap();
        assert_eq!(response.headers.get(LOCATION).unwrap(), "/users?page=2");
    }

    #[tokio::test]
    async fn an_empty_query_string_is_ignored() {
        let response = panel()
            .handle(request_with_query(Method::GET, "/users/", Some("")))
            .await
            .unwrap();
        assert_eq!(response.headers.get(LOCATION).unwrap(), "/users");
    }

    /// A valid `(cookie value, signed token)` pair for `panel`.
    fn csrf_pair(panel: &AdminPanel) -> (String, String) {
        let context = CsrfContext::from_request(panel.config(), &[]).expect("issues a token");
        let set_cookie = context
            .set_cookie()
            .expect("a fresh context sets the cookie");
        let value = set_cookie
            .strip_prefix("sqlx_admin_csrf=")
            .and_then(|rest| rest.split(';').next())
            .expect("the cookie carries its value")
            .to_owned();
        (value, context.token().to_owned())
    }

    /// A POST to `path` carrying a valid CSRF pair and `body` fields.
    fn bulk_request(panel: &AdminPanel, path: &str, body: &str) -> AdminRequest {
        let (cookie, token) = csrf_pair(panel);
        let mut request = request(Method::POST, path);
        request.cookies = vec![(CSRF_COOKIE.to_owned(), cookie)];
        request.headers.insert(
            CONTENT_TYPE,
            HeaderValue::from_static("application/x-www-form-urlencoded"),
        );
        request.body_bytes = if body.is_empty() {
            format!("_csrf={token}")
        } else {
            format!("_csrf={token}&{body}")
        }
        .into_bytes();
        request
    }

    /// An empty key recorder for a bulk handler.
    fn recorder() -> std::sync::Arc<std::sync::Mutex<Vec<String>>> {
        std::sync::Arc::new(std::sync::Mutex::new(Vec::new()))
    }

    /// A panel owning `public.users` with one `archive` bulk action that
    /// records the keys it received.
    fn bulk_panel(
        config: AdminConfig,
        seen: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    ) -> AdminPanel {
        use crate::ext::BulkAction;

        panel_with_table_config(config.bulk_action(BulkAction::new(
            "users",
            "archive",
            "Archive",
            move |ctx| {
                let seen = std::sync::Arc::clone(&seen);
                async move {
                    *seen.lock().expect("the recorder is not poisoned") = ctx
                        .keys()
                        .iter()
                        .map(crate::query::PrimaryKey::encode)
                        .collect();
                    Ok(ctx.redirect_to_list())
                }
            },
        )))
    }

    #[tokio::test]
    async fn bulk_action_without_csrf_is_rejected() {
        let seen = recorder();
        let panel = bulk_panel(AdminConfig::default(), std::sync::Arc::clone(&seen));
        let error = panel
            .handle(request(Method::POST, "/users/actions/archive"))
            .await
            .unwrap_err();
        assert!(matches!(error, AdminError::CsrfInvalid), "{error:?}");
        assert!(seen.lock().expect("not poisoned").is_empty());
    }

    #[tokio::test]
    async fn bulk_action_runs_with_every_selected_key_in_submission_order() {
        let seen = recorder();
        let panel = bulk_panel(AdminConfig::default(), std::sync::Arc::clone(&seen));
        let response = panel
            .handle(bulk_request(&panel, "/users/actions/archive", "pk=2&pk=1"))
            .await
            .expect("the action runs");
        assert_eq!(response.status, StatusCode::SEE_OTHER);
        assert_eq!(
            *seen.lock().expect("not poisoned"),
            ["2".to_owned(), "1".to_owned()]
        );
    }

    #[tokio::test]
    async fn bulk_action_dedupes_a_key_into_its_first_position() {
        let seen = recorder();
        let panel = bulk_panel(AdminConfig::default(), std::sync::Arc::clone(&seen));
        panel
            .handle(bulk_request(
                &panel,
                "/users/actions/archive",
                "pk=1&pk=2&pk=1",
            ))
            .await
            .expect("the action runs");
        assert_eq!(
            *seen.lock().expect("not poisoned"),
            ["1".to_owned(), "2".to_owned()]
        );
    }

    #[tokio::test]
    async fn bulk_action_is_rejected_in_read_only_mode() {
        let seen = recorder();
        let panel = bulk_panel(
            AdminConfig::default().read_only(true),
            std::sync::Arc::clone(&seen),
        );
        let error = panel
            .handle(bulk_request(&panel, "/users/actions/archive", "pk=1"))
            .await
            .unwrap_err();
        assert!(matches!(error, AdminError::ReadOnly), "{error:?}");
        assert!(seen.lock().expect("not poisoned").is_empty());
    }

    #[tokio::test]
    async fn bulk_action_route_rejects_get_with_allow_post() {
        let error = panel_with_table()
            .handle(request(Method::GET, "/users/actions/archive"))
            .await
            .unwrap_err();
        assert!(
            matches!(&error, AdminError::MethodNotAllowed { allowed } if allowed.as_slice() == [Method::POST]),
            "{error:?}"
        );
    }

    #[tokio::test]
    async fn an_unregistered_bulk_action_is_404() {
        let error = panel_with_table()
            .handle(request(Method::POST, "/users/actions/nope"))
            .await
            .unwrap_err();
        assert!(matches!(error, AdminError::NotFound { .. }), "{error:?}");
    }

    #[tokio::test]
    async fn a_bulk_action_on_an_unknown_table_renders_not_found() {
        let response = panel()
            .handle(request(Method::POST, "/nope/actions/archive"))
            .await
            .expect("the error page renders");
        assert_eq!(response.status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn an_undecodable_bulk_key_is_a_typed_400() {
        let panel = bulk_panel(AdminConfig::default(), recorder());
        let error = panel
            .handle(bulk_request(&panel, "/users/actions/archive", "pk=100%25"))
            .await
            .unwrap_err();
        assert!(matches!(error, AdminError::BadRequest { .. }), "{error:?}");
    }

    #[tokio::test]
    async fn an_arity_mismatch_is_a_typed_400_naming_the_expected_count() {
        let panel = bulk_panel(AdminConfig::default(), recorder());
        let error = panel
            .handle(bulk_request(&panel, "/users/actions/archive", "pk=1~2"))
            .await
            .unwrap_err();
        assert!(
            matches!(&error, AdminError::BadRequest { message } if message.contains("expects 1")),
            "{error:?}"
        );
    }

    #[tokio::test]
    async fn an_empty_bulk_selection_is_a_typed_400() {
        let panel = bulk_panel(AdminConfig::default(), recorder());
        let error = panel
            .handle(bulk_request(&panel, "/users/actions/archive", ""))
            .await
            .unwrap_err();
        assert!(
            matches!(&error, AdminError::BadRequest { message } if message == "select at least one row"),
            "{error:?}"
        );
    }

    #[tokio::test]
    async fn a_malformed_path_is_a_typed_400() {
        let error = panel()
            .handle(request(Method::GET, "/users/%ZZ"))
            .await
            .unwrap_err();
        assert!(matches!(&error, AdminError::BadRequest { .. }));
        assert_eq!(error.status_code(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn an_unknown_path_is_a_typed_404() {
        let error = panel()
            .handle(request(Method::GET, "/nope/x/y/z"))
            .await
            .unwrap_err();
        assert!(matches!(&error, AdminError::NotFound { .. }));
        let response = error.into_response();
        assert_eq!(response.status, StatusCode::NOT_FOUND);
        assert_eq!(
            response.headers.get(CONTENT_TYPE).unwrap(),
            "text/plain; charset=utf-8"
        );
        assert!(
            matches!(&response.body, ResponseBody::Html(body) if body.starts_with("404 not_found: ")),
            "expected a text body starting with the status and code, got {:?}",
            response.body
        );
    }
}
