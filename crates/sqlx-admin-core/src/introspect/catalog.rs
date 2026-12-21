//! PostgreSQL catalog queries that assemble a [`SchemaGraph`](crate::introspect::SchemaGraph).
//!
//! Every parameter is bound; no identifier from a request is ever part of the
//! SQL text. The queries read `pg_catalog` only (the information schema cannot
//! see enum variants or partition flags).

use sqlx::{FromRow, PgPool, Row, postgres::PgRow};

use crate::{
    config::AdminConfig,
    error::AdminError,
    introspect::{RelationKind, SchemaGraph, TableId, TableInfo},
};

/// Relations the panel never exposes, whatever the allowed schemas say.
const EXCLUDED_RELATIONS: [&str; 2] = ["_sqlx_migrations", "_admin_audit_logs"];

/// Browsable relations: tables, partitioned parents, views, materialized views
/// and foreign tables the role can `SELECT`.
///
/// `$1` is the allowed schema list (`text[]`), `$2` the excluded relation names.
/// `NOT relispartition` hides partition children so their rows are not shown
/// twice; `has_table_privilege` hides relations the role cannot read.
const RELATIONS_SQL: &str = r"
SELECT n.nspname AS schema_name,
       c.relname AS table_name,
       c.relkind::text AS relkind,
       c.reltuples::bigint AS estimated_rows
FROM pg_class c
JOIN pg_namespace n ON n.oid = c.relnamespace
WHERE c.relkind IN ('r', 'p', 'v', 'm', 'f')
  AND NOT c.relispartition
  AND n.nspname = ANY ($1)
  AND NOT (c.relname = ANY ($2))
  AND has_table_privilege(c.oid, 'SELECT')
ORDER BY n.nspname, c.relname
";

/// One row of [`RELATIONS_SQL`].
#[derive(Debug)]
struct RelationRow {
    schema_name: String,
    table_name: String,
    relkind: String,
    estimated_rows: i64,
}

impl FromRow<'_, PgRow> for RelationRow {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            schema_name: row.try_get("schema_name")?,
            table_name: row.try_get("table_name")?,
            relkind: row.try_get("relkind")?,
            estimated_rows: row.try_get("estimated_rows")?,
        })
    }
}

/// Reads the catalog of `pool` and assembles the browsable schema graph.
///
/// Only relations in [`AdminConfig::allowed_schemas_value`], excluding the
/// internal relations and partition children, are returned. A failed query is
/// a typed error; no partial graph is produced.
pub async fn introspect(pool: &PgPool, config: &AdminConfig) -> Result<SchemaGraph, AdminError> {
    let schemas = config.allowed_schemas_value().to_vec();
    let excluded: Vec<String> = EXCLUDED_RELATIONS.map(str::to_owned).to_vec();
    let rows = sqlx::query_as::<_, RelationRow>(RELATIONS_SQL)
        .bind(schemas)
        .bind(excluded)
        .fetch_all(pool)
        .await?;

    let mut graph = SchemaGraph::new();
    for row in rows {
        let Some(kind) = relation_kind(&row.relkind) else {
            continue;
        };
        // `reltuples` is -1 for never-analyzed relations and views: no estimate.
        let estimated_rows = u64::try_from(row.estimated_rows).ok();
        graph.insert_table(TableInfo::new(
            TableId::new(row.schema_name, row.table_name),
            kind,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            estimated_rows,
        ));
    }
    Ok(graph)
}

/// Maps a `pg_class.relkind` to the browsable relation kind.
fn relation_kind(relkind: &str) -> Option<RelationKind> {
    match relkind {
        "r" | "p" => Some(RelationKind::Table),
        "v" => Some(RelationKind::View),
        "m" => Some(RelationKind::MaterializedView),
        "f" => Some(RelationKind::ForeignTable),
        _ => None,
    }
}
