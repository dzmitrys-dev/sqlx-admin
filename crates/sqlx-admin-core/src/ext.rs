//! Extension points: custom views, dashboards and row actions.
//!
//! Every registration takes an async closure, so an extension needs no trait
//! impl and no new type per page:
//!
//! ```rust
//! use http::StatusCode;
//! use sqlx_admin_core::{AdminConfig, AdminResponse, ext::CustomView};
//!
//! let config = AdminConfig::default().custom_view(CustomView::new(
//!     "reports",
//!     "Reports",
//!     |_ctx| async move { Ok(AdminResponse::html(StatusCode::OK, "<h1>Reports</h1>")) },
//! ));
//! ```
//!
//! A registered view is reachable at `{base_path}/views/{name}` and appears in
//! the sidebar unless it is hidden. [`AdminConfig::home_view`] turns one into
//! the dashboard at `/`.
//!
//! Row actions attach to a table and render as buttons in the last column of
//! its list page and next to the record actions on its detail page:
//!
//! ```rust
//! use http::StatusCode;
//! use sqlx_admin_core::{AdminConfig, ext::RowAction};
//!
//! let config = AdminConfig::default().row_action(
//!     RowAction::new("orders", "refund", "Refund", |ctx| async move {
//!         Ok(ctx.redirect_to_row())
//!     })
//!     .post()
//!     .danger()
//!     .confirm("Refund this order?"),
//! );
//! ```
//!
//! [`AdminConfig::home_view`]: crate::AdminConfig::home_view

pub mod chart;
pub mod kit;
pub mod registry;
pub mod widget;

use std::{fmt, future::Future, ops::Deref, pin::Pin, sync::Arc};

use http::Method;
use sqlx::PgPool;

use crate::{
    config::AdminConfig,
    error::AdminError,
    form::{FieldValue, FormField},
    introspect::{SchemaGraph, TableInfo},
    query::{PrimaryKey, write::WriteError},
    request::{AdminActor, AdminRequest},
    response::AdminResponse,
    ui::templates::NavItem,
};

pub use chart::{ChartData, ChartKind, DataPoint};
pub use kit::Html;
pub use registry::{RenderContext, TemplateEntry};
pub use widget::{Widget, WidgetContext, WidgetOutput, WidgetSize, WidgetSlot};

/// A boxed, owned future returned by an extension handler.
pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// A boxed future borrowing for `'a`: the closure form [`ActionContext::write`]
/// accepts.
///
/// `sqlx::Transaction` is not `'static` in the closure argument, so the
/// closure's future must borrow from it; this alias names that lifetime.
pub type BoxedFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

type ViewFn = dyn Fn(ViewContext) -> BoxFuture<Result<AdminResponse, AdminError>> + Send + Sync;
type ActionFn = dyn Fn(ActionContext) -> BoxFuture<Result<AdminResponse, AdminError>> + Send + Sync;
type BulkActionFn =
    dyn Fn(BulkActionContext) -> BoxFuture<Result<AdminResponse, AdminError>> + Send + Sync;
type FieldRenderFn = dyn Fn(&crate::query::Cell, &TableInfo) -> Html + Send + Sync;

/// A shared handler behind an extension registration.
///
/// Equality is pointer identity: a clone of a registration equals the
/// original, and two separately registered handlers are never equal. That
/// keeps [`AdminConfig`] comparable without trying to compare closures.
pub(crate) struct Handler<T: ?Sized>(Arc<T>);

impl<T: ?Sized> Handler<T> {
    fn new(value: Arc<T>) -> Self {
        Self(value)
    }
}

impl<T: ?Sized> Clone for Handler<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T: ?Sized> PartialEq for Handler<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl<T: ?Sized> Eq for Handler<T> {}

impl<T: ?Sized> fmt::Debug for Handler<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<handler>")
    }
}

impl<T: ?Sized> Deref for Handler<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// A custom page rendered by the panel.
///
/// The handler receives an owned [`ViewContext`]; return
/// [`ViewContext::page`] to render content inside the standard admin shell, or
/// build any [`AdminResponse`] yourself for full control.
#[derive(Clone, PartialEq, Eq)]
pub struct CustomView {
    name: String,
    title: String,
    in_nav: bool,
    handler: Handler<ViewFn>,
}

impl fmt::Debug for CustomView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CustomView")
            .field("name", &self.name)
            .field("title", &self.title)
            .field("in_nav", &self.in_nav)
            .finish_non_exhaustive()
    }
}

impl CustomView {
    /// Registers a view named `name` (one URL segment) with a nav title.
    ///
    /// `handler` runs for every request to `{base_path}/views/{name}`.
    #[must_use]
    pub fn new<F, Fut>(name: impl Into<String>, title: impl Into<String>, handler: F) -> Self
    where
        F: Fn(ViewContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<AdminResponse, AdminError>> + Send + 'static,
    {
        Self {
            name: name.into(),
            title: title.into(),
            in_nav: true,
            handler: Handler::new(Arc::new(move |ctx| Box::pin(handler(ctx)))),
        }
    }

    /// Keeps this view out of the sidebar; it stays reachable by URL.
    #[must_use]
    pub fn hide_from_nav(mut self) -> Self {
        self.in_nav = false;
        self
    }

    /// The URL segment this view is registered under.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The nav and page title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Whether the sidebar lists this view.
    #[must_use]
    pub fn is_in_nav(&self) -> bool {
        self.in_nav
    }

    /// The path of this view relative to the mount point.
    #[must_use]
    pub fn path(&self) -> String {
        format!("/views/{}", self.name)
    }

    /// Runs the handler.
    pub(crate) async fn run(&self, ctx: ViewContext) -> Result<AdminResponse, AdminError> {
        (self.handler)(ctx).await
    }
}

/// Everything a custom view handler receives.
///
/// The context owns its data, so a handler can freely move it into an
/// `async move` block.
pub struct ViewContext {
    /// The request that reached the view.
    request: AdminRequest,
    /// The database pool, when the panel is connected.
    pool: Option<PgPool>,
    /// The mount prefix.
    base_path: String,
    /// The signed CSRF token of this request.
    csrf_token: String,
    /// Sidebar entries, with this view already marked active.
    nav_items: Vec<NavItem>,
    /// Whether the sidebar has no entries at all.
    nav_is_empty: bool,
    /// The registered title of this view.
    title: String,
    /// The panel configuration at dispatch time.
    config: AdminConfig,
    /// A snapshot of the schema graph (cloned, never a held lock).
    graph: SchemaGraph,
}

impl ViewContext {
    /// Builds the context from already-resolved panel state.
    #[allow(clippy::too_many_arguments)] // one call site; a builder would add noise
    pub(crate) fn new(
        request: AdminRequest,
        pool: Option<PgPool>,
        base_path: String,
        csrf_token: String,
        nav_items: Vec<NavItem>,
        nav_is_empty: bool,
        title: String,
        config: AdminConfig,
        graph: SchemaGraph,
    ) -> Self {
        Self {
            request,
            pool,
            base_path,
            csrf_token,
            nav_items,
            nav_is_empty,
            title,
            config,
            graph,
        }
    }

    /// The request that reached the view.
    #[must_use]
    pub fn request(&self) -> &AdminRequest {
        &self.request
    }

    /// The authenticated principal, when the embedding app provided one.
    #[must_use]
    pub fn actor(&self) -> Option<&AdminActor> {
        self.request.actor.as_ref()
    }

    /// The database pool, when the panel is connected.
    #[must_use]
    pub fn pool(&self) -> Option<&PgPool> {
        self.pool.as_ref()
    }

    /// The mount prefix, for building links.
    #[must_use]
    pub fn base_path(&self) -> &str {
        &self.base_path
    }

    /// The signed CSRF token, for forms rendered by the view.
    #[must_use]
    pub fn csrf_token(&self) -> &str {
        &self.csrf_token
    }

    /// The registered title of this view.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The panel configuration at dispatch time.
    #[must_use]
    pub fn config(&self) -> &AdminConfig {
        &self.config
    }

    /// The schema graph snapshot the view may render.
    #[must_use]
    pub fn graph(&self) -> &SchemaGraph {
        &self.graph
    }

    /// Renders [`Html`] content inside the standard admin shell (sidebar
    /// included).
    ///
    /// Unlike [`ViewContext::page`], the content arrives escaped by
    /// construction (or explicitly raw), so an untrusted value cannot slip in
    /// unescaped.
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::Internal`] when the template cannot render.
    pub fn page_html(&self, content: Html) -> Result<AdminResponse, AdminError> {
        self.page(&String::from(content))
    }

    /// Renders one titled section inside the standard admin shell.
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::Internal`] when the template cannot render.
    pub fn section(
        &self,
        title: impl fmt::Display,
        body: Html,
    ) -> Result<AdminResponse, AdminError> {
        self.page_html(kit::Page::new().section(title, body).render())
    }

    /// Renders the Askama template registered under `name` inside the admin
    /// shell.
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::Internal`] when no template is registered under
    /// `name` or the template cannot render.
    pub fn render_template(&self, name: &str) -> Result<AdminResponse, AdminError> {
        let entry = self
            .config
            .template_named(name)
            .ok_or_else(|| AdminError::Internal {
                message: format!("no template registered under {name:?}"),
            })?;
        let context = RenderContext::from(self);
        self.page(&entry.run(&context)?)
    }

    /// Renders `content` inside the standard admin shell (sidebar included).
    ///
    /// `content` is developer-authored HTML and is inserted as-is; never build
    /// it from unescaped user input.
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::Internal`] when the template cannot render.
    pub fn page(&self, content: &str) -> Result<AdminResponse, AdminError> {
        crate::ui::templates::custom_page(
            &self.base_path,
            &self.csrf_token,
            self.nav_items.clone(),
            self.nav_is_empty,
            &self.title,
            content,
        )
    }
}

/// The HTTP method a row action answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActionMethod {
    /// A plain link; it never changes data.
    #[default]
    Get,
    /// A CSRF-checked form post; use it for mutations.
    Post,
}

impl ActionMethod {
    /// The method as an uppercase HTTP name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
        }
    }

    /// The method in lowercase, as the HTML templates compare it.
    #[must_use]
    pub(crate) fn as_lower(self) -> &'static str {
        match self {
            Self::Get => "get",
            Self::Post => "post",
        }
    }
}

/// How prominent a row action renders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActionStyle {
    /// A neutral button.
    #[default]
    Neutral,
    /// A destructive button in the danger color.
    Danger,
}

/// One custom action attached to a table's rows.
///
/// Actions render in the last column of the list page and beside the record
/// actions on the detail page. A `GET` action is a link; a `POST` action is a
/// form carrying the CSRF token, so it works without JavaScript.
#[derive(Clone, PartialEq, Eq)]
pub struct RowAction {
    table: String,
    name: String,
    label: String,
    method: ActionMethod,
    style: ActionStyle,
    confirm: Option<String>,
    handler: Handler<ActionFn>,
}

impl fmt::Debug for RowAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RowAction")
            .field("table", &self.table)
            .field("name", &self.name)
            .field("label", &self.label)
            .field("method", &self.method)
            .field("style", &self.style)
            .field("confirm", &self.confirm)
            .finish_non_exhaustive()
    }
}

impl RowAction {
    /// Registers an action named `name` (one URL segment) on `table`.
    ///
    /// The default is a `GET` link; call [`RowAction::post`] for a mutation.
    #[must_use]
    pub fn new<F, Fut>(
        table: impl Into<String>,
        name: impl Into<String>,
        label: impl Into<String>,
        handler: F,
    ) -> Self
    where
        F: Fn(ActionContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<AdminResponse, AdminError>> + Send + 'static,
    {
        Self {
            table: table.into(),
            name: name.into(),
            label: label.into(),
            method: ActionMethod::Get,
            style: ActionStyle::Neutral,
            confirm: None,
            handler: Handler::new(Arc::new(move |ctx| Box::pin(handler(ctx)))),
        }
    }

    /// Makes the action a CSRF-checked `POST` mutation.
    #[must_use]
    pub fn post(mut self) -> Self {
        self.method = ActionMethod::Post;
        self
    }

    /// Renders the action in the danger color.
    #[must_use]
    pub fn danger(mut self) -> Self {
        self.style = ActionStyle::Danger;
        self
    }

    /// Asks the browser to confirm before the action runs.
    #[must_use]
    pub fn confirm(mut self, message: impl Into<String>) -> Self {
        self.confirm = Some(message.into());
        self
    }

    /// The table this action belongs to.
    #[must_use]
    pub fn table(&self) -> &str {
        &self.table
    }

    /// The URL segment this action is registered under.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The button label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The HTTP method the action answers.
    #[must_use]
    pub fn method(&self) -> ActionMethod {
        self.method
    }

    /// The button style.
    #[must_use]
    pub fn style(&self) -> ActionStyle {
        self.style
    }

    /// The confirmation message, when one was configured.
    #[must_use]
    pub fn confirm_message(&self) -> Option<&str> {
        self.confirm.as_deref()
    }

    /// Runs the handler.
    pub(crate) async fn run(&self, ctx: ActionContext) -> Result<AdminResponse, AdminError> {
        (self.handler)(ctx).await
    }
}

/// Everything a row action handler receives.
///
/// The context owns its data (the pool is a cheap handle clone), so a handler
/// can move it into an `async move` block without lifetime parameters. It is
/// [`Clone`] so a handler can keep the context while handing a copy to
/// [`ActionContext::write`]'s closure to write an audit row inside the
/// transaction.
#[derive(Clone)]
pub struct ActionContext {
    /// The panel configuration at dispatch time.
    config: AdminConfig,
    /// The database pool, when the panel is connected.
    pool: Option<PgPool>,
    /// The relation the acted-on row belongs to.
    table: TableInfo,
    /// The decoded primary key of the row.
    key: PrimaryKey,
    /// The raw primary-key segment from the path.
    pk_segment: String,
    /// The registered action name.
    action: String,
    /// The signed CSRF token of this request.
    csrf_token: String,
    /// The request that reached the action.
    request: AdminRequest,
    /// A snapshot of the schema graph (cloned, never a held lock).
    graph: SchemaGraph,
}

impl ActionContext {
    /// Builds the context from already-resolved panel state.
    #[allow(clippy::too_many_arguments)] // one call site; a builder would add noise
    pub(crate) fn new(
        config: AdminConfig,
        pool: Option<PgPool>,
        table: TableInfo,
        key: PrimaryKey,
        pk_segment: String,
        action: String,
        csrf_token: String,
        request: AdminRequest,
        graph: SchemaGraph,
    ) -> Self {
        Self {
            config,
            pool,
            table,
            key,
            pk_segment,
            action,
            csrf_token,
            request,
            graph,
        }
    }

    /// The panel configuration.
    #[must_use]
    pub fn config(&self) -> &AdminConfig {
        &self.config
    }

    /// The schema graph snapshot the action may read.
    #[must_use]
    pub fn graph(&self) -> &SchemaGraph {
        &self.graph
    }

    /// The database pool, when the panel is connected.
    #[must_use]
    pub fn pool(&self) -> Option<&PgPool> {
        self.pool.as_ref()
    }

    /// The relation the row belongs to.
    #[must_use]
    pub fn table(&self) -> &TableInfo {
        &self.table
    }

    /// The decoded primary key of the row.
    #[must_use]
    pub fn primary_key(&self) -> &PrimaryKey {
        &self.key
    }

    /// The raw primary-key segment from the path.
    #[must_use]
    pub fn pk_segment(&self) -> &str {
        &self.pk_segment
    }

    /// The registered action name.
    #[must_use]
    pub fn action(&self) -> &str {
        &self.action
    }

    /// The request that reached the action.
    #[must_use]
    pub fn request(&self) -> &AdminRequest {
        &self.request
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

    /// The signed CSRF token, for forms rendered by the handler.
    #[must_use]
    pub fn csrf_token(&self) -> &str {
        &self.csrf_token
    }

    /// Runs `f` in one managed transaction: commits on `Ok`, rolls back on
    /// `Err` (the error is returned unchanged).
    ///
    /// The closure must box its future because it borrows the transaction:
    /// `ctx.write(|tx| Box::pin(async move { ... })).await?`.
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::ReadOnly`] in read-only mode,
    /// [`AdminError::MethodNotAllowed`] when the action is not a `POST`,
    /// [`AdminError::Internal`] when the panel has no database pool, and the
    /// closure's error (after the rollback) or a commit error.
    pub async fn write<T, F>(&self, f: F) -> Result<T, AdminError>
    where
        F: for<'c> FnOnce(
                &'c mut sqlx::Transaction<'static, sqlx::Postgres>,
            ) -> BoxedFuture<'c, Result<T, AdminError>>
            + Send,
        T: Send,
    {
        self.authorize_write()?;
        write_in_transaction(&self.config, self.pool.as_ref(), f).await
    }

    /// Runs `f` with an owned transaction, leaving commit and rollback to the
    /// closure.
    ///
    /// This is the manual-commit escape hatch: a closure that returns `Ok`
    /// without committing still rolls back when the transaction drops.
    ///
    /// # Errors
    ///
    /// Returns the same gate errors as [`ActionContext::write`], plus
    /// whatever the closure returns.
    pub async fn write_owned<T, F, Fut>(&self, f: F) -> Result<T, AdminError>
    where
        F: FnOnce(sqlx::Transaction<'static, sqlx::Postgres>) -> Fut + Send,
        Fut: Future<Output = Result<T, AdminError>> + Send,
    {
        self.authorize_write()?;
        write_owned_in_transaction(&self.config, self.pool.as_ref(), f).await
    }

    /// Writes one audit row for `action` inside the caller's transaction.
    ///
    /// The actor comes from the request and masked columns are redacted from
    /// `before`/`after`, so a handler can neither forge the actor nor leak a
    /// masked value into the audit trail.
    ///
    /// # Errors
    ///
    /// Returns the same gate errors as [`ActionContext::write`], plus the
    /// database error of the insert.
    pub async fn audit(
        &self,
        transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        action: &'static str,
        before: Option<serde_json::Value>,
        after: Option<serde_json::Value>,
    ) -> Result<(), AdminError> {
        self.authorize_write()?;
        audit_in_transaction(
            transaction,
            &self.table,
            &self.key,
            action,
            before,
            after,
            self.actor(),
            self.config.masked_columns_value(),
        )
        .await
    }

    /// The write gate: read-only first, then the `POST` method.
    ///
    /// A `GET` action never passed the dispatcher's CSRF gate, so it must
    /// never reach a mutation helper. The raw [`ActionContext::pool`] stays
    /// the documented escape hatch for developers who own their SQL.
    fn authorize_write(&self) -> Result<(), AdminError> {
        if self.config.read_only_value() {
            return Err(AdminError::ReadOnly);
        }
        if self.request.method != Method::POST {
            return Err(AdminError::MethodNotAllowed {
                allowed: vec![Method::POST],
            });
        }
        Ok(())
    }

    /// Creates one record and returns its primary key.
    ///
    /// Runs the same gates as [`ActionContext::write`] and the built-in
    /// masked-column rule, then delegates to the audited write path, so the
    /// audit row commits with the insert.
    ///
    /// # Errors
    ///
    /// Returns the gate errors as [`WriteError::Admin`], plus the insert's
    /// constraint messages as [`WriteError::Constraint`].
    pub async fn create(
        &self,
        fields: &[FormField],
        values: &[FieldValue],
    ) -> Result<PrimaryKey, WriteError> {
        self.authorize_write()?;
        reject_masked_write(&self.config, &self.table, fields, values)?;
        let pool = self.required_pool()?;
        let audit = self.audit_context();
        crate::query::write::create_record(pool, &self.table, fields, values, &audit).await
    }

    /// Updates one record by primary key, auditing in the same transaction.
    ///
    /// # Errors
    ///
    /// Returns the gate errors as [`WriteError::Admin`],
    /// [`AdminError::NotFound`] when the record does not exist, and the
    /// update's constraint messages as [`WriteError::Constraint`].
    pub async fn update(
        &self,
        key: &PrimaryKey,
        fields: &[FormField],
        values: &[FieldValue],
    ) -> Result<(), WriteError> {
        self.authorize_write()?;
        reject_masked_write(&self.config, &self.table, fields, values)?;
        let pool = self.required_pool()?;
        let audit = self.audit_context();
        crate::query::write::update_record(pool, &self.table, key, fields, values, &audit).await
    }

    /// Deletes one record by primary key, auditing in the same transaction.
    ///
    /// # Errors
    ///
    /// Returns the gate errors, [`AdminError::NotFound`] when the record does
    /// not exist, and the delete's database error.
    pub async fn delete(&self, key: &PrimaryKey) -> Result<(), AdminError> {
        self.authorize_write()?;
        let pool = self.required_pool()?;
        let audit = self.audit_context();
        crate::query::write::delete_record(pool, &self.table, key, &audit).await
    }

    /// The empty create form of the acted-on relation.
    #[must_use]
    pub fn form_fields(&self) -> Vec<FormField> {
        crate::form::create_form(&self.graph, &self.table)
    }

    /// The prefilled edit form of the acted-on record.
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::Internal`] when the panel has no database pool,
    /// and the typed errors of [`crate::form::edit_form`] (a bad key or a
    /// missing record).
    pub async fn record_fields(&self) -> Result<Vec<FormField>, AdminError> {
        let pool = self.required_pool()?;
        crate::form::edit_form(
            pool,
            &self.config,
            &self.graph,
            &self.table,
            &self.pk_segment,
        )
        .await
    }

    /// Parses the submitted body into one tri-state value per field.
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::BadRequest`] when the body is not a urlencoded
    /// pair list.
    pub fn parse_form(&self, fields: &[FormField]) -> Result<Vec<FieldValue>, AdminError> {
        crate::form::parse_form(fields, &self.request.body_bytes)
    }

    /// The pool a helper needs, with the documented no-database message.
    fn required_pool(&self) -> Result<&PgPool, AdminError> {
        self.pool.as_ref().ok_or_else(no_database)
    }

    /// The audit inputs every typed write shares.
    fn audit_context(&self) -> crate::query::audit::AuditContext<'_> {
        crate::query::audit::AuditContext {
            actor: self.actor(),
            masked: self.config.masked_columns_value(),
        }
    }

    /// A `303 See Other` back to the table's list page.
    #[must_use]
    pub fn redirect_to_list(&self) -> AdminResponse {
        self.see_other(&format!(
            "{}/{}",
            self.config.base_path_value(),
            self.table.id().name()
        ))
    }

    /// A `303 See Other` back to the row's detail page.
    #[must_use]
    pub fn redirect_to_row(&self) -> AdminResponse {
        self.see_other(
            &self
                .key
                .href(self.config.base_path_value(), self.table.id().name()),
        )
    }

    /// A `303 See Other` to an arbitrary panel-relative or absolute location.
    #[must_use]
    pub fn see_other(&self, location: &str) -> AdminResponse {
        let mut response = AdminResponse::redirect(location);
        response.status = http::StatusCode::SEE_OTHER;
        response
    }
}

/// One custom action over the rows selected on a table's list page.
///
/// A bulk action is always a `POST` mutation: the list page submits every
/// selected primary key through its CSRF-checked bulk form, and read-only mode
/// both hides it from the UI and rejects it in the dispatcher.
#[derive(Clone, PartialEq, Eq)]
pub struct BulkAction {
    table: String,
    name: String,
    label: String,
    style: ActionStyle,
    confirm: Option<String>,
    handler: Handler<BulkActionFn>,
}

impl fmt::Debug for BulkAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BulkAction")
            .field("table", &self.table)
            .field("name", &self.name)
            .field("label", &self.label)
            .field("style", &self.style)
            .field("confirm", &self.confirm)
            .finish_non_exhaustive()
    }
}

impl BulkAction {
    /// Registers a bulk action named `name` (one URL segment) on `table`.
    ///
    /// `handler` runs for every `POST` to `{base_path}/{table}/actions/{name}`
    /// and receives the selected rows' decoded primary keys.
    #[must_use]
    pub fn new<F, Fut>(
        table: impl Into<String>,
        name: impl Into<String>,
        label: impl Into<String>,
        handler: F,
    ) -> Self
    where
        F: Fn(BulkActionContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<AdminResponse, AdminError>> + Send + 'static,
    {
        Self {
            table: table.into(),
            name: name.into(),
            label: label.into(),
            style: ActionStyle::Neutral,
            confirm: None,
            handler: Handler::new(Arc::new(move |ctx| Box::pin(handler(ctx)))),
        }
    }

    /// Renders the action in the danger color.
    #[must_use]
    pub fn danger(mut self) -> Self {
        self.style = ActionStyle::Danger;
        self
    }

    /// Asks the browser to confirm before the action runs.
    #[must_use]
    pub fn confirm(mut self, message: impl Into<String>) -> Self {
        self.confirm = Some(message.into());
        self
    }

    /// The table this action belongs to.
    #[must_use]
    pub fn table(&self) -> &str {
        &self.table
    }

    /// The URL segment this action is registered under.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The button label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The button style.
    #[must_use]
    pub fn style(&self) -> ActionStyle {
        self.style
    }

    /// The confirmation message, when one was configured.
    #[must_use]
    pub fn confirm_message(&self) -> Option<&str> {
        self.confirm.as_deref()
    }

    /// Runs the handler.
    pub(crate) async fn run(&self, ctx: BulkActionContext) -> Result<AdminResponse, AdminError> {
        (self.handler)(ctx).await
    }
}

/// Everything a bulk action handler receives.
///
/// The context owns its data (the pool is a cheap handle clone) and carries
/// every selected primary key already decoded and arity-checked against the
/// table, in submission order with duplicates removed. It is [`Clone`] for the
/// same reason [`ActionContext`] is: a handler can keep the context while
/// handing a copy's data to [`BulkActionContext::write`]'s closure.
#[derive(Clone)]
pub struct BulkActionContext {
    /// The panel configuration at dispatch time.
    config: AdminConfig,
    /// A snapshot of the schema graph (cloned, never a held guard).
    graph: SchemaGraph,
    /// The database pool, when the panel is connected.
    pool: Option<PgPool>,
    /// The relation the selected rows belong to.
    table: TableInfo,
    /// The selected primary keys, decoded and in submission order.
    keys: Vec<PrimaryKey>,
    /// The registered action name.
    action: String,
    /// The signed CSRF token of this request.
    csrf_token: String,
    /// The request that reached the action.
    request: AdminRequest,
}

impl BulkActionContext {
    /// Builds the context from already-resolved panel state.
    #[allow(clippy::too_many_arguments)] // one call site; a builder would add noise
    pub(crate) fn new(
        config: AdminConfig,
        graph: SchemaGraph,
        pool: Option<PgPool>,
        table: TableInfo,
        keys: Vec<PrimaryKey>,
        action: String,
        csrf_token: String,
        request: AdminRequest,
    ) -> Self {
        Self {
            config,
            graph,
            pool,
            table,
            keys,
            action,
            csrf_token,
            request,
        }
    }

    /// The panel configuration.
    #[must_use]
    pub fn config(&self) -> &AdminConfig {
        &self.config
    }

    /// The schema graph snapshot the action may read.
    #[must_use]
    pub fn graph(&self) -> &SchemaGraph {
        &self.graph
    }

    /// The database pool, when the panel is connected.
    #[must_use]
    pub fn pool(&self) -> Option<&PgPool> {
        self.pool.as_ref()
    }

    /// The relation the selected rows belong to.
    #[must_use]
    pub fn table(&self) -> &TableInfo {
        &self.table
    }

    /// The selected primary keys, decoded, arity-checked and in submission
    /// order.
    #[must_use]
    pub fn keys(&self) -> &[PrimaryKey] {
        &self.keys
    }

    /// The registered action name.
    #[must_use]
    pub fn action(&self) -> &str {
        &self.action
    }

    /// The signed CSRF token of this request.
    #[must_use]
    pub fn csrf_token(&self) -> &str {
        &self.csrf_token
    }

    /// The request that reached the action.
    #[must_use]
    pub fn request(&self) -> &AdminRequest {
        &self.request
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

    /// Runs `f` in one managed transaction: commits on `Ok`, rolls back on
    /// `Err` (the error is returned unchanged).
    ///
    /// The closure must box its future because it borrows the transaction:
    /// `ctx.write(|tx| Box::pin(async move { ... })).await?`.
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::ReadOnly`] in read-only mode,
    /// [`AdminError::MethodNotAllowed`] when the request is not a `POST`,
    /// [`AdminError::Internal`] when the panel has no database pool, and the
    /// closure's error (after the rollback) or a commit error.
    pub async fn write<T, F>(&self, f: F) -> Result<T, AdminError>
    where
        F: for<'c> FnOnce(
                &'c mut sqlx::Transaction<'static, sqlx::Postgres>,
            ) -> BoxedFuture<'c, Result<T, AdminError>>
            + Send,
        T: Send,
    {
        self.authorize_write()?;
        write_in_transaction(&self.config, self.pool.as_ref(), f).await
    }

    /// Runs `f` with an owned transaction, leaving commit and rollback to the
    /// closure.
    ///
    /// # Errors
    ///
    /// Returns the same gate errors as [`BulkActionContext::write`], plus
    /// whatever the closure returns.
    pub async fn write_owned<T, F, Fut>(&self, f: F) -> Result<T, AdminError>
    where
        F: FnOnce(sqlx::Transaction<'static, sqlx::Postgres>) -> Fut + Send,
        Fut: Future<Output = Result<T, AdminError>> + Send,
    {
        self.authorize_write()?;
        write_owned_in_transaction(&self.config, self.pool.as_ref(), f).await
    }

    /// Writes one audit row for `action` about `key` inside the caller's
    /// transaction.
    ///
    /// The actor comes from the request and masked columns are redacted from
    /// `before`/`after`, so a handler can neither forge the actor nor leak a
    /// masked value into the audit trail.
    ///
    /// # Errors
    ///
    /// Returns the same gate errors as [`BulkActionContext::write`], plus the
    /// database error of the insert.
    pub async fn audit(
        &self,
        transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        key: &PrimaryKey,
        action: &'static str,
        before: Option<serde_json::Value>,
        after: Option<serde_json::Value>,
    ) -> Result<(), AdminError> {
        self.authorize_write()?;
        audit_in_transaction(
            transaction,
            &self.table,
            key,
            action,
            before,
            after,
            self.actor(),
            self.config.masked_columns_value(),
        )
        .await
    }

    /// Creates one record and returns its primary key.
    ///
    /// Runs the same gates as [`BulkActionContext::write`] and the built-in
    /// masked-column rule, then delegates to the audited write path, so the
    /// audit row commits with the insert.
    ///
    /// # Errors
    ///
    /// Returns the gate errors as [`WriteError::Admin`], plus the insert's
    /// constraint messages as [`WriteError::Constraint`].
    pub async fn create(
        &self,
        fields: &[FormField],
        values: &[FieldValue],
    ) -> Result<PrimaryKey, WriteError> {
        self.authorize_write()?;
        reject_masked_write(&self.config, &self.table, fields, values)?;
        let pool = self.required_pool()?;
        let audit = self.audit_context();
        crate::query::write::create_record(pool, &self.table, fields, values, &audit).await
    }

    /// Updates one record by primary key, auditing in the same transaction.
    ///
    /// # Errors
    ///
    /// Returns the gate errors as [`WriteError::Admin`],
    /// [`AdminError::NotFound`] when the record does not exist, and the
    /// update's constraint messages as [`WriteError::Constraint`].
    pub async fn update(
        &self,
        key: &PrimaryKey,
        fields: &[FormField],
        values: &[FieldValue],
    ) -> Result<(), WriteError> {
        self.authorize_write()?;
        reject_masked_write(&self.config, &self.table, fields, values)?;
        let pool = self.required_pool()?;
        let audit = self.audit_context();
        crate::query::write::update_record(pool, &self.table, key, fields, values, &audit).await
    }

    /// Deletes one record by primary key, auditing in the same transaction.
    ///
    /// # Errors
    ///
    /// Returns the gate errors, [`AdminError::NotFound`] when the record does
    /// not exist, and the delete's database error.
    pub async fn delete(&self, key: &PrimaryKey) -> Result<(), AdminError> {
        self.authorize_write()?;
        let pool = self.required_pool()?;
        let audit = self.audit_context();
        crate::query::write::delete_record(pool, &self.table, key, &audit).await
    }

    /// The empty create form of the acted-on relation.
    #[must_use]
    pub fn form_fields(&self) -> Vec<FormField> {
        crate::form::create_form(&self.graph, &self.table)
    }

    /// Parses the submitted body into one tri-state value per field.
    ///
    /// # Errors
    ///
    /// Returns [`AdminError::BadRequest`] when the body is not a urlencoded
    /// pair list.
    pub fn parse_form(&self, fields: &[FormField]) -> Result<Vec<FieldValue>, AdminError> {
        crate::form::parse_form(fields, &self.request.body_bytes)
    }

    /// A `303 See Other` back to the table's list page.
    #[must_use]
    pub fn redirect_to_list(&self) -> AdminResponse {
        self.see_other(&format!(
            "{}/{}",
            self.config.base_path_value(),
            self.table.id().name()
        ))
    }

    /// A `303 See Other` to an arbitrary panel-relative or absolute location.
    #[must_use]
    pub fn see_other(&self, location: &str) -> AdminResponse {
        let mut response = AdminResponse::redirect(location);
        response.status = http::StatusCode::SEE_OTHER;
        response
    }

    /// The write gate: read-only first, then the `POST` method.
    fn authorize_write(&self) -> Result<(), AdminError> {
        if self.config.read_only_value() {
            return Err(AdminError::ReadOnly);
        }
        if self.request.method != Method::POST {
            return Err(AdminError::MethodNotAllowed {
                allowed: vec![Method::POST],
            });
        }
        Ok(())
    }

    /// The pool a helper needs, with the documented no-database message.
    fn required_pool(&self) -> Result<&PgPool, AdminError> {
        self.pool.as_ref().ok_or_else(no_database)
    }

    /// The audit inputs every typed write shares.
    fn audit_context(&self) -> crate::query::audit::AuditContext<'_> {
        crate::query::audit::AuditContext {
            actor: self.actor(),
            masked: self.config.masked_columns_value(),
        }
    }
}

/// A per-column cell renderer: changes how one `(table, column)` renders on
/// the list and detail pages without forking the templates.
///
/// The handler receives the decoded cell (already masked, so it never sees a
/// masked column's real value) and the owning [`TableInfo`], and returns
/// [`Html`]: text is escaped by the kit unless the renderer explicitly opts
/// into raw markup. Every other column keeps the default rendering.
#[derive(Clone, PartialEq, Eq)]
pub struct FieldRenderer {
    table: String,
    column: String,
    handler: Handler<FieldRenderFn>,
}

impl fmt::Debug for FieldRenderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FieldRenderer")
            .field("table", &self.table)
            .field("column", &self.column)
            .finish_non_exhaustive()
    }
}

impl FieldRenderer {
    /// Registers a renderer for one column of one table.
    #[must_use]
    pub fn new<F>(table: impl Into<String>, column: impl Into<String>, handler: F) -> Self
    where
        F: Fn(&crate::query::Cell, &TableInfo) -> Html + Send + Sync + 'static,
    {
        Self {
            table: table.into(),
            column: column.into(),
            handler: Handler::new(Arc::new(handler)),
        }
    }

    /// The table this renderer applies to.
    #[must_use]
    pub fn table(&self) -> &str {
        &self.table
    }

    /// The column this renderer applies to.
    #[must_use]
    pub fn column(&self) -> &str {
        &self.column
    }

    /// Renders one cell of the owning table.
    #[allow(dead_code)] // RED scaffold: called by CellView::for_cell in the GREEN commit
    pub(crate) fn run(&self, cell: &crate::query::Cell, table: &TableInfo) -> Html {
        (self.handler)(cell, table)
    }
}

/// The no-database error every connection-requiring helper returns.
fn no_database() -> AdminError {
    AdminError::Internal {
        message: "the panel is not connected to a database".to_owned(),
    }
}

/// Rejects a submitted write to a masked column before any SQL.
///
/// The single rule shared by the built-in CRUD pages and the extension write
/// API: a [`FieldValue::Missing`] field is not a write, everything else to a
/// masked column is [`AdminError::MaskedColumn`].
pub(crate) fn reject_masked_write(
    config: &AdminConfig,
    table: &TableInfo,
    fields: &[FormField],
    values: &[FieldValue],
) -> Result<(), AdminError> {
    for (field, value) in fields.iter().zip(values) {
        if matches!(value, FieldValue::Missing) {
            continue;
        }
        let masked = config
            .masked_columns_value()
            .iter()
            .any(|(masked_table, masked_column)| {
                masked_table == table.id().name() && masked_column == field.name()
            });
        if masked {
            return Err(AdminError::MaskedColumn);
        }
    }
    Ok(())
}

/// Runs `f` in one transaction: commits on `Ok`, rolls back on `Err`.
///
/// The read-only gate runs before anything else, so no transaction is ever
/// opened on a read-only panel.
pub(crate) async fn write_in_transaction<T, F>(
    config: &AdminConfig,
    pool: Option<&PgPool>,
    f: F,
) -> Result<T, AdminError>
where
    F: for<'c> FnOnce(
            &'c mut sqlx::Transaction<'static, sqlx::Postgres>,
        ) -> BoxedFuture<'c, Result<T, AdminError>>
        + Send,
    T: Send,
{
    if config.read_only_value() {
        return Err(AdminError::ReadOnly);
    }
    let pool = pool.ok_or_else(no_database)?;
    let mut transaction = pool.begin().await?;
    match f(&mut transaction).await {
        Ok(value) => {
            transaction.commit().await?;
            Ok(value)
        },
        Err(error) => {
            transaction.rollback().await?;
            Err(error)
        },
    }
}

/// Runs `f` with an owned transaction and the same gates as
/// [`write_in_transaction`], leaving commit and rollback to the closure.
pub(crate) async fn write_owned_in_transaction<T, F, Fut>(
    config: &AdminConfig,
    pool: Option<&PgPool>,
    f: F,
) -> Result<T, AdminError>
where
    F: FnOnce(sqlx::Transaction<'static, sqlx::Postgres>) -> Fut + Send,
    Fut: Future<Output = Result<T, AdminError>> + Send,
{
    if config.read_only_value() {
        return Err(AdminError::ReadOnly);
    }
    let pool = pool.ok_or_else(no_database)?;
    let transaction = pool.begin().await?;
    f(transaction).await
}

/// Writes one attributed audit row inside `transaction`.
// The signature is the documented extension API; bundling it would hide the
// inputs a handler must supply.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn audit_in_transaction(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    table: &TableInfo,
    key: &PrimaryKey,
    action: &'static str,
    before: Option<serde_json::Value>,
    after: Option<serde_json::Value>,
    actor: Option<&AdminActor>,
    masked: &[(String, String)],
) -> Result<(), AdminError> {
    let context = crate::query::audit::AuditContext { actor, masked };
    crate::query::audit::record_audit_entry(
        transaction,
        table,
        key,
        action,
        before,
        after,
        &context,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::{ActionContext, ActionMethod, ActionStyle, BulkAction, CustomView, RowAction};
    use crate::config::AdminConfig;
    use crate::error::AdminError;
    use crate::request::AdminRequest;
    use crate::response::AdminResponse;
    use http::{Method, StatusCode};

    fn request(path: &str) -> AdminRequest {
        AdminRequest::new(
            Method::GET,
            path,
            None,
            http::HeaderMap::new(),
            Vec::new(),
            None,
        )
    }

    #[test]
    fn a_custom_view_defaults_to_the_nav() {
        let view = CustomView::new(
            "reports",
            "Reports",
            |ctx| async move { ctx.page("<p>hi</p>") },
        );
        assert_eq!(view.name(), "reports");
        assert_eq!(view.title(), "Reports");
        assert!(view.is_in_nav());
        assert_eq!(view.path(), "/views/reports");
        assert!(!view.clone().hide_from_nav().is_in_nav());
    }

    #[test]
    fn a_row_action_defaults_to_a_neutral_get() {
        let action = RowAction::new("orders", "refund", "Refund", |ctx| async move {
            Ok(ctx.redirect_to_list())
        });
        assert_eq!(action.table(), "orders");
        assert_eq!(action.name(), "refund");
        assert_eq!(action.label(), "Refund");
        assert_eq!(action.method(), ActionMethod::Get);
        assert_eq!(action.style(), ActionStyle::Neutral);
        assert_eq!(action.confirm_message(), None);

        let armed = action.post().danger().confirm("Sure?");
        assert_eq!(armed.method(), ActionMethod::Post);
        assert_eq!(armed.style(), ActionStyle::Danger);
        assert_eq!(armed.confirm_message(), Some("Sure?"));
    }

    #[test]
    fn a_bulk_action_defaults_to_a_neutral_action() {
        let action = BulkAction::new("orders", "archive", "Archive", |ctx| async move {
            Ok(ctx.redirect_to_list())
        });
        assert_eq!(action.table(), "orders");
        assert_eq!(action.name(), "archive");
        assert_eq!(action.label(), "Archive");
        assert_eq!(action.style(), ActionStyle::Neutral);
        assert_eq!(action.confirm_message(), None);

        let armed = action.danger().confirm("Archive the selected orders?");
        assert_eq!(armed.style(), ActionStyle::Danger);
        assert_eq!(
            armed.confirm_message(),
            Some("Archive the selected orders?")
        );
    }

    #[test]
    fn method_names_render_in_both_cases() {
        assert_eq!(ActionMethod::Get.as_str(), "GET");
        assert_eq!(ActionMethod::Post.as_str(), "POST");
        assert_eq!(ActionMethod::Post.as_lower(), "post");
    }

    #[tokio::test]
    async fn a_view_handler_runs_with_its_context() {
        let view = CustomView::new("reports", "Reports", |ctx| async move {
            assert_eq!(ctx.title(), "Reports");
            assert_eq!(ctx.base_path(), "/admin");
            assert!(ctx.pool().is_none());
            assert_eq!(ctx.request().path, "/views/reports");
            Ok(AdminResponse::html(StatusCode::OK, "<p>custom</p>"))
        });
        let config = AdminConfig::default().base_path("/admin");
        let ctx = super::ViewContext::new(
            request("/views/reports"),
            None,
            config.base_path_value().to_owned(),
            "token".to_owned(),
            Vec::new(),
            true,
            "Reports".to_owned(),
            config,
            crate::introspect::SchemaGraph::new(),
        );
        let response = view.run(ctx).await.expect("the handler succeeds");
        assert_eq!(response.status, StatusCode::OK);
    }

    #[test]
    fn a_kit_section_renders_a_card() {
        let config = AdminConfig::default().base_path("/admin");
        let ctx = super::ViewContext::new(
            request("/views/reports"),
            None,
            "/admin".to_owned(),
            "token".to_owned(),
            Vec::new(),
            true,
            "Reports".to_owned(),
            config,
            crate::introspect::SchemaGraph::new(),
        );
        let response = ctx
            .section("Metrics", super::Html::raw("<p>42</p>"))
            .expect("the section renders");
        let html = match response.body {
            crate::response::ResponseBody::Html(html) => html,
            other => format!("{other:?}"),
        };
        assert!(
            html.contains(r#"<section class="card"><h2>Metrics</h2><p>42</p></section>"#),
            "{html}"
        );
    }

    #[test]
    fn handler_identity_is_the_registration_not_the_closure() {
        let make = || {
            CustomView::new("x", "X", |_ctx| async move {
                Err(AdminError::Internal {
                    message: "unused".to_owned(),
                })
            })
        };
        let one = make();
        assert_eq!(one, one.clone());
        assert_ne!(one, make());
    }

    /// The acted-on relation: one primary key and a maskable column.
    fn gadgets_table() -> crate::introspect::TableInfo {
        crate::introspect::TableInfo::new(
            crate::introspect::TableId::new("public", "gadgets"),
            crate::introspect::RelationKind::Table,
            vec![
                crate::introspect::ColumnInfo::new("id", "bigint", "int8", false, None, true, None),
                crate::introspect::ColumnInfo::new(
                    "name", "text", "text", false, None, false, None,
                ),
                crate::introspect::ColumnInfo::new(
                    "secret", "text", "text", true, None, false, None,
                ),
            ],
            vec!["id".to_owned()],
            Vec::new(),
            None,
        )
    }

    /// An action context over `gadgets` reached by `method`.
    fn action_context(config: AdminConfig, method: Method) -> ActionContext {
        action_context_with_body(config, method, b"")
    }

    /// An action context over `gadgets` reached by `method` with `body`.
    fn action_context_with_body(config: AdminConfig, method: Method, body: &[u8]) -> ActionContext {
        let table = gadgets_table();
        let mut graph = crate::introspect::SchemaGraph::new();
        graph.insert_table(table.clone());
        ActionContext::new(
            config,
            None,
            table,
            crate::query::PrimaryKey::new(vec!["1".to_owned()]),
            "1".to_owned(),
            "write".to_owned(),
            "token".to_owned(),
            AdminRequest::new(
                method,
                "/gadgets/1/actions/write",
                None,
                http::HeaderMap::new(),
                body.to_vec(),
                None,
            ),
            graph,
        )
    }

    /// A submission setting the masked `secret` column.
    fn secret_submission(fields: &[crate::form::FormField]) -> Vec<crate::form::FieldValue> {
        fields
            .iter()
            .map(|field| match field.name() {
                "secret" => crate::form::FieldValue::Value("leak".to_owned()),
                _ => crate::form::FieldValue::Missing,
            })
            .collect()
    }

    #[tokio::test]
    async fn write_is_read_only_before_it_needs_a_pool() {
        let context = action_context(AdminConfig::default().read_only(true), Method::POST);
        let result: Result<(), AdminError> =
            context.write(|_tx| Box::pin(async move { Ok(()) })).await;
        assert!(matches!(&result, Err(AdminError::ReadOnly)), "{result:?}");
    }

    #[tokio::test]
    async fn write_refuses_a_get_action() {
        let context = action_context(AdminConfig::default(), Method::GET);
        let result: Result<(), AdminError> =
            context.write(|_tx| Box::pin(async move { Ok(()) })).await;
        assert!(
            matches!(&result, Err(AdminError::MethodNotAllowed { allowed }) if allowed.as_slice() == [Method::POST]),
            "{result:?}"
        );
    }

    #[tokio::test]
    async fn read_only_wins_over_the_method_gate() {
        let context = action_context(AdminConfig::default().read_only(true), Method::GET);
        let result: Result<(), AdminError> =
            context.write(|_tx| Box::pin(async move { Ok(()) })).await;
        assert!(matches!(&result, Err(AdminError::ReadOnly)), "{result:?}");
    }

    #[tokio::test]
    async fn write_without_a_pool_is_the_documented_internal_error() {
        let context = action_context(AdminConfig::default(), Method::POST);
        let result: Result<(), AdminError> =
            context.write(|_tx| Box::pin(async move { Ok(()) })).await;
        assert!(
            matches!(&result, Err(AdminError::Internal { message }) if message == "the panel is not connected to a database"),
            "{result:?}"
        );
    }

    #[tokio::test]
    async fn write_owned_shares_the_gates() {
        let context = action_context(AdminConfig::default(), Method::GET);
        let result: Result<(), AdminError> = context.write_owned(|_tx| async move { Ok(()) }).await;
        assert!(
            matches!(&result, Err(AdminError::MethodNotAllowed { .. })),
            "{result:?}"
        );

        let context = action_context(AdminConfig::default().read_only(true), Method::POST);
        let result: Result<(), AdminError> = context.write_owned(|_tx| async move { Ok(()) }).await;
        assert!(matches!(&result, Err(AdminError::ReadOnly)), "{result:?}");

        let context = action_context(AdminConfig::default(), Method::POST);
        let result: Result<(), AdminError> = context.write_owned(|_tx| async move { Ok(()) }).await;
        assert!(
            matches!(&result, Err(AdminError::Internal { message }) if message == "the panel is not connected to a database"),
            "{result:?}"
        );
    }

    #[test]
    fn the_action_context_carries_the_schema_snapshot() {
        let context = action_context(AdminConfig::default(), Method::POST);
        assert!(context.graph().table("gadgets").is_some());
    }

    #[tokio::test]
    async fn a_masked_column_write_is_rejected() {
        let config =
            AdminConfig::default().mask_columns(vec![("gadgets".to_owned(), "secret".to_owned())]);
        let context = action_context(config, Method::POST);
        let fields = context.form_fields();
        let result = context.create(&fields, &secret_submission(&fields)).await;
        assert!(
            matches!(
                &result,
                Err(crate::query::write::WriteError::Admin(
                    AdminError::MaskedColumn
                ))
            ),
            "{result:?}"
        );
        // A missing masked field is not a write: the masked rule passes and
        // the missing pool is the next error.
        let missing = fields
            .iter()
            .map(|_| crate::form::FieldValue::Missing)
            .collect::<Vec<_>>();
        let result = context.create(&fields, &missing).await;
        assert!(
            matches!(
                &result,
                Err(crate::query::write::WriteError::Admin(
                    AdminError::Internal { .. }
                ))
            ),
            "{result:?}"
        );
    }

    #[tokio::test]
    async fn read_only_wins_over_the_masked_gate() {
        let config = AdminConfig::default()
            .read_only(true)
            .mask_columns(vec![("gadgets".to_owned(), "secret".to_owned())]);
        let context = action_context(config, Method::POST);
        let fields = context.form_fields();
        let result = context.create(&fields, &secret_submission(&fields)).await;
        assert!(
            matches!(
                &result,
                Err(crate::query::write::WriteError::Admin(AdminError::ReadOnly))
            ),
            "{result:?}"
        );
    }

    #[tokio::test]
    async fn a_get_action_cannot_create_before_the_masked_gate() {
        let config =
            AdminConfig::default().mask_columns(vec![("gadgets".to_owned(), "secret".to_owned())]);
        let context = action_context(config, Method::GET);
        let fields = context.form_fields();
        let result = context.create(&fields, &secret_submission(&fields)).await;
        assert!(
            matches!(
                &result,
                Err(crate::query::write::WriteError::Admin(
                    AdminError::MethodNotAllowed { .. }
                ))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn form_fields_names_every_column_of_the_relation() {
        let context = action_context(AdminConfig::default(), Method::POST);
        let names: Vec<String> = context
            .form_fields()
            .iter()
            .map(|field| field.name().to_owned())
            .collect();
        assert_eq!(names, ["id", "name", "secret"]);
    }

    #[test]
    fn parse_form_reads_the_tri_state_values() {
        let context =
            action_context_with_body(AdminConfig::default(), Method::POST, b"f_name=x&n_secret=1");
        let fields = context.form_fields();
        let values = context.parse_form(&fields).expect("the body parses");
        assert_eq!(values.first(), Some(&crate::form::FieldValue::Missing));
        assert_eq!(
            values.get(1),
            Some(&crate::form::FieldValue::Value("x".to_owned()))
        );
        assert_eq!(values.get(2), Some(&crate::form::FieldValue::Null));
    }

    #[test]
    fn field_renderer_receives_the_decoded_cell_and_the_table() {
        let renderer = super::FieldRenderer::new("gadgets", "name", |cell, table| {
            assert_eq!(cell, &crate::query::Cell::Text("ada".to_owned()));
            assert_eq!(table.id().name(), "gadgets");
            super::Html::text("rendered")
        });
        assert_eq!(renderer.table(), "gadgets");
        assert_eq!(renderer.column(), "name");
        let html = renderer.run(
            &crate::query::Cell::Text("ada".to_owned()),
            &gadgets_table(),
        );
        assert_eq!(html.to_string(), "rendered");
    }
}
