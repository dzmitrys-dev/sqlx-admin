//! `sqlx-admin-core` - the framework-agnostic engine behind `sqlx-admin`.
//!
//! It owns the HTTP contract every adapter shares: owned request and response
//! DTOs, the typed admin route grammar, the [`AdminError`] taxonomy and the
//! [`AdminPanel`] dispatcher. PostgreSQL schema introspection, the safe dynamic
//! query builder, Askama templates, embedded assets, CSRF, masking and
//! transactional audit logging grow on top of that contract. It never depends
//! on Axum or Actix-web. See <https://github.com/dzmitrys-dev/sqlx-admin>.

// sqlx 0.9 itself depends on two hashbrown majors (hashlink -> 0.16,
// indexmap -> 0.17). The duplicate is inside sqlx's graph, cannot be unified
// from here, and is tracked as a documented skip in deny.toml.
#![allow(clippy::multiple_crate_versions)]

pub mod config;
pub mod csrf;
pub mod error;
pub mod ext;
pub mod form;
pub mod introspect;
pub mod mask;
pub mod panel;
pub mod query;
pub mod request;
pub mod response;
pub mod route;
pub mod ui;

pub use config::AdminConfig;
pub use error::AdminError;
pub use ext::{ActionContext, ActionMethod, ActionStyle, CustomView, RowAction, ViewContext};
pub use panel::AdminPanel;
pub use request::{AdminActor, AdminRequest};
pub use response::{AdminResponse, ResponseBody};
pub use route::{ParseError, ParsedPath, Route};
