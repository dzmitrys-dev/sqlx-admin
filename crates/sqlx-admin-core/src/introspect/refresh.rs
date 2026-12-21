//! Atomic schema refresh: rebuild outside the lock, swap inside it.

use std::sync::{Arc, RwLock};

use sqlx::PgPool;

use crate::{
    config::AdminConfig,
    error::AdminError,
    introspect::{SchemaGraph, catalog},
};

/// Rebuilds the schema graph from the live catalog and swaps it in atomically.
///
/// Introspection runs before any lock is taken; the write lock only covers the
/// swap of the fully built graph. A failed rebuild returns the typed error and
/// leaves the previous graph active - no partial or empty graph replaces it.
pub async fn refresh_schema(
    pool: &PgPool,
    config: &AdminConfig,
    schema: &Arc<RwLock<SchemaGraph>>,
) -> Result<usize, AdminError> {
    let graph = catalog::introspect(pool, config).await?;
    let table_count = graph.tables().count();
    let mut guard = schema.write().map_err(|_| AdminError::Internal {
        message: "the schema graph lock is poisoned".to_owned(),
    })?;
    *guard = graph;
    Ok(table_count)
}
