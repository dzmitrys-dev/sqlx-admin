//! The transactional audit trail: one attributed row per mutation
//! (AUDIT-01/AUDIT-02).
//!
//! The row is inserted inside the mutation's transaction, so a rollback
//! removes data and audit together; masked columns are redacted when the row
//! is serialized.

use serde_json::Value;
use sqlx::{PgPool, Postgres, QueryBuilder, Row, Transaction};

use crate::{
    error::AdminError,
    introspect::TableInfo,
    query::{Cell, PrimaryKey},
    request::AdminActor,
};

/// The audit table every mutation appends to. It is excluded from the schema
/// graph, so it is never browsable.
pub const AUDIT_TABLE: &str = "_admin_audit_logs";

/// The audit table definition (idempotent DDL).
pub(crate) const AUDIT_DDL: &str = "
CREATE TABLE IF NOT EXISTS _admin_audit_logs (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    actor_id text,
    table_name text NOT NULL,
    record_pk text NOT NULL,
    action text NOT NULL,
    before_json jsonb,
    after_json jsonb,
    created_at timestamptz NOT NULL DEFAULT now()
)";

/// Creates the audit table when it does not exist.
///
/// # Errors
///
/// Returns [`AdminError::Database`] when the DDL fails.
pub(crate) async fn ensure_audit_table(pool: &PgPool) -> Result<(), AdminError> {
    sqlx::raw_sql(sqlx::AssertSqlSafe(AUDIT_DDL))
        .execute(pool)
        .await?;
    Ok(())
}

/// Who and what the audit trail records for one mutation.
pub struct AuditContext<'a> {
    /// The actor injected by the embedding app.
    pub actor: Option<&'a AdminActor>,
    /// Columns whose values are redacted in the stored JSON.
    pub masked: &'a [(String, String)],
}

/// One audit row about to be written inside the mutation's transaction.
pub(crate) struct AuditRecord<'a> {
    /// The mutated relation.
    pub(crate) table: &'a TableInfo,
    /// The primary key of the affected record.
    pub(crate) key: &'a PrimaryKey,
    /// `create`, `update` or `delete`.
    pub(crate) action: &'static str,
    /// The row before the mutation, when one existed.
    pub(crate) before: Option<Value>,
    /// The row after the mutation, when one exists.
    pub(crate) after: Option<Value>,
    /// The actor that made the change.
    pub(crate) actor: Option<&'a AdminActor>,
}

/// Inserts one audit row in `transaction`; it commits with the mutation.
///
/// # Errors
///
/// Returns the sqlx error of the INSERT (the caller's transaction then rolls
/// back, taking the data change with it).
pub(crate) async fn record_audit(
    transaction: &mut Transaction<'_, Postgres>,
    record: AuditRecord<'_>,
) -> Result<(), sqlx::Error> {
    let mut builder = QueryBuilder::<Postgres>::new("INSERT INTO ");
    builder.push(AUDIT_TABLE);
    builder.push(" (actor_id, table_name, record_pk, action, before_json, after_json) VALUES (");
    builder.push_bind(record.actor.map(|actor| actor.id().to_owned()));
    builder.push(", ");
    builder.push_bind(record.table.id().name().to_owned());
    builder.push(", ");
    builder.push_bind(record.key.encode());
    builder.push(", ");
    builder.push_bind(record.action);
    builder.push(", ");
    builder.push_bind(record.before);
    builder.push(", ");
    builder.push_bind(record.after);
    builder.push(")");
    builder.build().execute(&mut **transaction).await?;
    Ok(())
}

/// Inserts one audit row in `transaction` on behalf of an extension handler.
///
/// The actor and the masked columns come from `context` (the request and the
/// panel config), never from the handler's arguments, and masked columns are
/// redacted from the stored JSON.
///
/// # Errors
///
/// Returns [`AdminError::Database`] when the INSERT fails; the caller's
/// transaction then rolls back.
// The signature mirrors the documented extension API; every argument is a
// distinct fact a handler supplies.
#[allow(clippy::too_many_arguments)]
pub async fn record_audit_entry(
    transaction: &mut Transaction<'_, Postgres>,
    table: &TableInfo,
    key: &PrimaryKey,
    action: &'static str,
    before: Option<Value>,
    after: Option<Value>,
    context: &AuditContext<'_>,
) -> Result<(), AdminError> {
    record_audit(
        transaction,
        AuditRecord {
            table,
            key,
            action,
            before: redact_masked(before, table, context.masked),
            after: redact_masked(after, table, context.masked),
            actor: context.actor,
        },
    )
    .await?;
    Ok(())
}

/// Replaces every masked column of one JSON image with the mask placeholder.
fn redact_masked(
    image: Option<Value>,
    table: &TableInfo,
    masked: &[(String, String)],
) -> Option<Value> {
    let mut value = image?;
    if let Value::Object(object) = &mut value {
        for (masked_table, masked_column) in masked {
            if masked_table == table.id().name()
                && let Some(slot) = object.get_mut(masked_column)
            {
                *slot = Value::String(crate::mask::MASK.to_owned());
            }
        }
    }
    Some(value)
}

/// One audit row as the viewer shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    /// The row id (newest first).
    pub id: i64,
    /// The actor id, when the request carried one.
    pub actor: Option<String>,
    /// The mutated relation.
    pub table: String,
    /// The affected record's primary key.
    pub record_pk: String,
    /// `create`, `update` or `delete`.
    pub action: String,
    /// The before image as JSON text.
    pub before: Option<String>,
    /// The after image as JSON text.
    pub after: Option<String>,
    /// When the change was recorded.
    pub created_at: String,
}

/// Reads the newest audit entries, optionally filtered by table, actor or
/// action (all values bound).
///
/// # Errors
///
/// Returns [`AdminError::Database`] when the query fails (for example when the
/// panel was never connected and the audit table does not exist).
pub async fn audit_entries(
    pool: &PgPool,
    table: Option<&str>,
    actor: Option<&str>,
    action: Option<&str>,
) -> Result<Vec<AuditEntry>, AdminError> {
    let mut builder = QueryBuilder::<Postgres>::new(
        "SELECT id, actor_id, table_name, record_pk, action, \
         before_json::text AS before_json, after_json::text AS after_json, \
         created_at::text AS created_at FROM _admin_audit_logs WHERE TRUE",
    );
    if let Some(table) = table {
        builder
            .push(" AND table_name = ")
            .push_bind(table.to_owned());
    }
    if let Some(actor) = actor {
        builder.push(" AND actor_id = ").push_bind(actor.to_owned());
    }
    if let Some(action) = action {
        builder.push(" AND action = ").push_bind(action.to_owned());
    }
    builder.push(" ORDER BY id DESC LIMIT 100");
    let rows = builder.build().fetch_all(pool).await?;
    let mut entries = Vec::with_capacity(rows.len());
    for row in &rows {
        entries.push(AuditEntry {
            id: row.try_get("id")?,
            actor: row.try_get("actor_id")?,
            table: row.try_get("table_name")?,
            record_pk: row.try_get("record_pk")?,
            action: row.try_get("action")?,
            before: row.try_get("before_json")?,
            after: row.try_get("after_json")?,
            created_at: row.try_get("created_at")?,
        });
    }
    Ok(entries)
}

/// Canonical JSON of one row: catalog column order, masked columns redacted.
#[must_use]
pub(crate) fn row_json(table: &TableInfo, cells: &[Cell], masked: &[(String, String)]) -> Value {
    let mut object = serde_json::Map::new();
    for (column, cell) in table.columns().iter().zip(cells) {
        let is_masked = masked.iter().any(|(table_name, column_name)| {
            table_name == table.id().name() && column_name == column.name()
        });
        let value = if is_masked {
            Value::String(crate::mask::MASK.to_owned())
        } else {
            cell_json(cell)
        };
        object.insert(column.name().to_owned(), value);
    }
    Value::Object(object)
}

/// One cell as JSON: typed where possible, text otherwise.
fn cell_json(cell: &Cell) -> Value {
    match cell {
        Cell::Null => Value::Null,
        Cell::Bool(value) => Value::Bool(*value),
        Cell::Int(value) => Value::Number((*value).into()),
        Cell::Float(value) => {
            serde_json::Number::from_f64(*value).map_or(Value::Null, Value::Number)
        },
        Cell::Json(text) => {
            serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.clone()))
        },
        other => Value::String(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::{cell_json, row_json};
    use crate::{
        introspect::{ColumnInfo, RelationKind, TableId, TableInfo},
        query::Cell,
    };

    fn table() -> TableInfo {
        TableInfo::new(
            TableId::new("public", "users"),
            RelationKind::Table,
            vec![
                ColumnInfo::new("id", "bigint", "int8", false, None, true, None),
                ColumnInfo::new("secret", "text", "text", true, None, false, None),
            ],
            vec!["id".to_owned()],
            Vec::new(),
            None,
        )
    }

    #[test]
    fn masked_values_are_redacted() {
        let cells = [Cell::Int(1), Cell::Text("sentinel".to_owned())];
        let json = row_json(
            &table(),
            &cells,
            &[("users".to_owned(), "secret".to_owned())],
        );
        assert_eq!(
            json.get("secret"),
            Some(&serde_json::Value::String(crate::mask::MASK.to_owned()))
        );
        assert_eq!(json.get("id"), Some(&serde_json::json!(1_i64)));
    }

    #[test]
    fn typed_cells_become_typed_json() {
        assert_eq!(cell_json(&Cell::Bool(true)), serde_json::json!(true));
        assert_eq!(cell_json(&Cell::Int(7)), serde_json::json!(7_i64));
        assert_eq!(cell_json(&Cell::Null), serde_json::Value::Null);
        assert_eq!(
            cell_json(&Cell::Json("{\"a\":1}".to_owned())),
            serde_json::json!({"a": 1_i64})
        );
    }
}
