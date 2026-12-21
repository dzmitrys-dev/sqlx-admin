//! PostgreSQL catalog queries that assemble a [`SchemaGraph`](crate::introspect::SchemaGraph).
//!
//! Every parameter is bound; no identifier from a request is ever part of the
//! SQL text. The queries read `pg_catalog` only (the information schema cannot
//! see enum variants or partition flags).

use std::collections::BTreeMap;

use sqlx::{FromRow, PgPool, Row, postgres::PgRow};

use crate::{
    config::AdminConfig,
    error::AdminError,
    introspect::{ColumnInfo, ForeignKey, RelationKind, SchemaGraph, TableId, TableInfo},
};

/// Relations the panel never exposes, whatever the allowed schemas say.
const EXCLUDED_RELATIONS: [&str; 2] = ["_sqlx_migrations", "_admin_audit_logs"];

/// Browsable relations: tables, partitioned parents, views, materialized views
/// and foreign tables the role can `SELECT`.
///
/// `$1` is the allowed schema list (`text[]`), `$2` the excluded relation names
/// and `$3` the include list (empty = every relation).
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
  AND (cardinality($3::text[]) = 0 OR c.relname = ANY ($3))
  AND has_table_privilege(c.oid, 'SELECT')
ORDER BY n.nspname, c.relname
";

/// Columns of every browsable relation, in attribute order.
///
/// `format_type` is the readable type, `typname` the underlying type name,
/// `atttypmod - 4` the declared length for `varchar`/`bpchar`.
const COLUMNS_SQL: &str = r"
SELECT n.nspname AS schema_name, c.relname AS table_name, a.attname AS column_name,
       a.attnum::int AS ordinal,
       format_type(a.atttypid, a.atttypmod) AS data_type,
       t.typname AS udt_name,
       t.typtype::text AS type_kind,
       NOT a.attnotnull AS is_nullable,
       pg_get_expr(d.adbin, d.adrelid) AS column_default,
       CASE WHEN a.atttypmod > 0 AND t.typname IN ('bpchar', 'varchar')
            THEN a.atttypmod - 4 END AS max_length
FROM pg_attribute a
JOIN pg_class c ON c.oid = a.attrelid
JOIN pg_namespace n ON n.oid = c.relnamespace
JOIN pg_type t ON t.oid = a.atttypid
LEFT JOIN pg_attrdef d ON d.adrelid = a.attrelid AND d.adnum = a.attnum
WHERE a.attnum > 0 AND NOT a.attisdropped
  AND c.relkind IN ('r', 'p', 'v', 'm', 'f')
  AND NOT c.relispartition
  AND n.nspname = ANY ($1)
  AND NOT (c.relname = ANY ($2))
ORDER BY n.nspname, c.relname, a.attnum
";

/// Primary-key columns, in the declared key order (composite keys included).
const PRIMARY_KEYS_SQL: &str = r"
SELECT n.nspname AS schema_name, c.relname AS table_name, a.attname AS column_name,
       k.ord::int AS ordinal
FROM pg_constraint con
JOIN pg_class c ON c.oid = con.conrelid
JOIN pg_namespace n ON n.oid = c.relnamespace
CROSS JOIN LATERAL unnest(con.conkey) WITH ORDINALITY AS k(attnum, ord)
JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum = k.attnum
WHERE con.contype = 'p'
  AND n.nspname = ANY ($1)
  AND NOT (c.relname = ANY ($2))
ORDER BY n.nspname, c.relname, k.ord
";

/// Foreign-key column pairs, one row per constituent column.
///
/// The two-array `unnest(conkey, confkey)` aligns child and parent columns by
/// position, so composite keys need no array indexing in Rust.
const FOREIGN_KEYS_SQL: &str = r"
SELECT n.nspname AS schema_name, c.relname AS table_name, a.attname AS column_name,
       parent_ns.nspname AS parent_schema, pc.relname AS parent_table,
       pa.attname AS parent_column, con.conname AS constraint_name,
       k.ord::int AS ordinal
FROM pg_constraint con
JOIN pg_class c ON c.oid = con.conrelid
JOIN pg_namespace n ON n.oid = c.relnamespace
JOIN pg_class pc ON pc.oid = con.confrelid
JOIN pg_namespace parent_ns ON parent_ns.oid = pc.relnamespace
CROSS JOIN LATERAL unnest(con.conkey, con.confkey) WITH ORDINALITY
     AS k(attnum, parent_attnum, ord)
JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum = k.attnum
JOIN pg_attribute pa ON pa.attrelid = pc.oid AND pa.attnum = k.parent_attnum
WHERE con.contype = 'f'
  AND n.nspname = ANY ($1)
  AND NOT (c.relname = ANY ($2))
ORDER BY n.nspname, c.relname, con.conname, k.ord
";

/// Enum variants used by browsable columns, in `enumsortorder`.
///
/// Joining `pg_enum` against the browsable columns keeps the hundreds of
/// `pg_catalog` enums out of the graph.
const ENUMS_SQL: &str = r"
SELECT DISTINCT t.typname AS enum_name, e.enumlabel AS variant,
       e.enumsortorder::float8 AS sort_order
FROM pg_attribute a
JOIN pg_class c ON c.oid = a.attrelid
JOIN pg_namespace n ON n.oid = c.relnamespace
JOIN pg_type t ON t.oid = a.atttypid
JOIN pg_enum e ON e.enumtypid = t.oid
WHERE a.attnum > 0 AND NOT a.attisdropped
  AND c.relkind IN ('r', 'p', 'v', 'm', 'f')
  AND NOT c.relispartition
  AND n.nspname = ANY ($1)
  AND NOT (c.relname = ANY ($2))
ORDER BY enum_name, sort_order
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

/// One row of [`COLUMNS_SQL`].
#[derive(Debug)]
struct ColumnRow {
    schema_name: String,
    table_name: String,
    column_name: String,
    _ordinal: i32,
    data_type: String,
    udt_name: String,
    _type_kind: String,
    is_nullable: bool,
    column_default: Option<String>,
    max_length: Option<i32>,
}

impl FromRow<'_, PgRow> for ColumnRow {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            schema_name: row.try_get("schema_name")?,
            table_name: row.try_get("table_name")?,
            column_name: row.try_get("column_name")?,
            _ordinal: row.try_get("ordinal")?,
            data_type: row.try_get("data_type")?,
            udt_name: row.try_get("udt_name")?,
            _type_kind: row.try_get("type_kind")?,
            is_nullable: row.try_get("is_nullable")?,
            column_default: row.try_get("column_default")?,
            max_length: row.try_get("max_length")?,
        })
    }
}

/// One row of [`PRIMARY_KEYS_SQL`].
#[derive(Debug)]
struct PkRow {
    schema_name: String,
    table_name: String,
    column_name: String,
    _ordinal: i32,
}

impl FromRow<'_, PgRow> for PkRow {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            schema_name: row.try_get("schema_name")?,
            table_name: row.try_get("table_name")?,
            column_name: row.try_get("column_name")?,
            _ordinal: row.try_get("ordinal")?,
        })
    }
}

/// One row of [`FOREIGN_KEYS_SQL`].
#[derive(Debug)]
struct FkRow {
    schema_name: String,
    table_name: String,
    column_name: String,
    parent_schema: String,
    parent_table: String,
    parent_column: String,
    constraint_name: String,
    _ordinal: i32,
}

impl FromRow<'_, PgRow> for FkRow {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            schema_name: row.try_get("schema_name")?,
            table_name: row.try_get("table_name")?,
            column_name: row.try_get("column_name")?,
            parent_schema: row.try_get("parent_schema")?,
            parent_table: row.try_get("parent_table")?,
            parent_column: row.try_get("parent_column")?,
            constraint_name: row.try_get("constraint_name")?,
            _ordinal: row.try_get("ordinal")?,
        })
    }
}

/// One row of [`ENUMS_SQL`].
#[derive(Debug)]
struct EnumRow {
    enum_name: String,
    variant: String,
    _sort_order: f64,
}

impl FromRow<'_, PgRow> for EnumRow {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            enum_name: row.try_get("enum_name")?,
            variant: row.try_get("variant")?,
            _sort_order: row.try_get("sort_order")?,
        })
    }
}

/// Reads the catalog of `pool` and assembles the browsable schema graph.
///
/// Only relations in [`AdminConfig::allowed_schemas_value`], excluding the
/// internal relations and partition children, are returned. Columns, primary
/// keys, foreign keys and the enums they use come from one query per concern.
/// A failed query is a typed error; no partial graph is produced.
pub async fn introspect(pool: &PgPool, config: &AdminConfig) -> Result<SchemaGraph, AdminError> {
    let schemas = config.allowed_schemas_value().to_vec();
    let mut excluded: Vec<String> = EXCLUDED_RELATIONS.map(str::to_owned).to_vec();
    excluded.extend(config.excluded_tables_value().iter().cloned());
    let included = config.included_tables_value().to_vec();

    let relations = sqlx::query_as::<_, RelationRow>(RELATIONS_SQL)
        .bind(schemas.clone())
        .bind(excluded.clone())
        .bind(included)
        .fetch_all(pool)
        .await?;
    let columns = sqlx::query_as::<_, ColumnRow>(COLUMNS_SQL)
        .bind(schemas.clone())
        .bind(excluded.clone())
        .fetch_all(pool)
        .await?;
    let primary_keys = sqlx::query_as::<_, PkRow>(PRIMARY_KEYS_SQL)
        .bind(schemas.clone())
        .bind(excluded.clone())
        .fetch_all(pool)
        .await?;
    let foreign_keys = sqlx::query_as::<_, FkRow>(FOREIGN_KEYS_SQL)
        .bind(schemas.clone())
        .bind(excluded.clone())
        .fetch_all(pool)
        .await?;
    let enums = sqlx::query_as::<_, EnumRow>(ENUMS_SQL)
        .bind(schemas)
        .bind(excluded)
        .fetch_all(pool)
        .await?;

    Ok(assemble(
        relations,
        columns,
        primary_keys,
        foreign_keys,
        enums,
    ))
}

/// Assembles fetched catalog rows into the graph.
fn assemble(
    relations: Vec<RelationRow>,
    column_rows: Vec<ColumnRow>,
    primary_key_rows: Vec<PkRow>,
    foreign_key_rows: Vec<FkRow>,
    enum_rows: Vec<EnumRow>,
) -> SchemaGraph {
    let mut drafts: BTreeMap<TableId, (RelationKind, Option<u64>)> = BTreeMap::new();
    for row in relations {
        let Some(kind) = relation_kind(&row.relkind) else {
            continue;
        };
        // `reltuples` is -1 for never-analyzed relations and views: no estimate.
        let estimated_rows = u64::try_from(row.estimated_rows).ok();
        drafts.insert(
            TableId::new(row.schema_name, row.table_name),
            (kind, estimated_rows),
        );
    }

    let mut primary_keys: BTreeMap<TableId, Vec<String>> = BTreeMap::new();
    for row in primary_key_rows {
        primary_keys
            .entry(TableId::new(row.schema_name, row.table_name))
            .or_default()
            .push(row.column_name);
    }

    let mut columns: BTreeMap<TableId, Vec<ColumnInfo>> = BTreeMap::new();
    for row in column_rows {
        let id = TableId::new(row.schema_name, row.table_name);
        let is_primary_key = primary_keys
            .get(&id)
            .is_some_and(|keys| keys.contains(&row.column_name));
        columns.entry(id).or_default().push(ColumnInfo::new(
            row.column_name,
            row.data_type,
            row.udt_name,
            row.is_nullable,
            row.column_default,
            is_primary_key,
            row.max_length,
        ));
    }

    // One constraint spans several rows: group by (child relation, name) first.
    let mut fk_drafts: BTreeMap<(TableId, String), FkDraft> = BTreeMap::new();
    for row in foreign_key_rows {
        let draft = fk_drafts
            .entry((
                TableId::new(row.schema_name, row.table_name),
                row.constraint_name,
            ))
            .or_insert_with(|| FkDraft {
                columns: Vec::new(),
                parent: TableId::new(row.parent_schema, row.parent_table),
                parent_columns: Vec::new(),
            });
        draft.columns.push(row.column_name);
        draft.parent_columns.push(row.parent_column);
    }
    let mut foreign_keys: BTreeMap<TableId, Vec<ForeignKey>> = BTreeMap::new();
    for ((id, constraint_name), draft) in fk_drafts {
        foreign_keys.entry(id).or_default().push(ForeignKey::new(
            draft.columns,
            draft.parent,
            draft.parent_columns,
            constraint_name,
        ));
    }

    let mut enums: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for row in enum_rows {
        enums.entry(row.enum_name).or_default().push(row.variant);
    }

    let mut graph = SchemaGraph::new();
    for (id, (kind, estimated_rows)) in drafts {
        let table_columns = columns.remove(&id).unwrap_or_default();
        let primary_key = primary_keys.remove(&id).unwrap_or_default();
        let table_foreign_keys = foreign_keys.remove(&id).unwrap_or_default();
        graph.insert_table(TableInfo::new(
            id,
            kind,
            table_columns,
            primary_key,
            table_foreign_keys,
            estimated_rows,
        ));
    }
    for (name, variants) in enums {
        graph.insert_enum(name, variants);
    }
    graph
}

/// Accumulates one foreign-key constraint while its rows are grouped.
struct FkDraft {
    columns: Vec<String>,
    parent: TableId,
    parent_columns: Vec<String>,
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
