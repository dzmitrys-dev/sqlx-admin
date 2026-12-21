//! `sqlx-admin`: the umbrella facade.
//!
//! Re-exports the framework-agnostic engine and, behind features, the Axum and
//! Actix-web adapters and the `AdminResource` derive:
//!
//! - `axum`: [`AdminPanelAxumExt`] mounts the panel in Axum 0.8.
//! - `actix`: [`AdminPanelActixExt`] mounts it in Actix-web 4.
//! - `macros`: `#[derive(AdminResource)]`.
//! - `audit-log`: the audit trail (always compiled in core; kept for the
//!   documented surface).
//!
//! See <https://github.com/dzmitrys-dev/sqlx-admin>.
#![warn(missing_docs)]
// axum/tower use http 1.x while actix-web/actix-http still use http 0.2, and
// sqlx brings its own hashbrown/rand majors; the duplicates live in the
// dependency graph, not in this crate, and are documented skips in deny.toml.
#![allow(clippy::multiple_crate_versions)]

pub use sqlx_admin_core::*;

#[cfg(feature = "axum")]
pub use sqlx_admin_axum::AdminPanelAxumExt;

#[cfg(feature = "actix")]
pub use sqlx_admin_actix::AdminPanelActixExt;

#[cfg(feature = "macros")]
pub use sqlx_admin_macros::AdminResource;
