//! Write paths: create, update and delete in one transaction each.
//!
//! Every identifier is graph-owned and quoted; every value is a typed bind or
//! the `NULL` keyword. Each mutation records its audit row inside the same
//! transaction, so a failure rolls data and audit back together.

use sqlx::{PgPool, Postgres, QueryBuilder};

use crate::{
    error::AdminError,
    form::{FieldMessage, FieldValue, FormField},
    introspect::{ColumnInfo, TableInfo},
    query::{
        PrimaryKey,
        audit::{AuditContext, AuditRecord, record_audit, row_json},
        decode_row, parse_value,
        primary_key::row_primary_key,
    },
};

/// A write failure: a typed admin error or field-level constraint messages.
#[derive(Debug)]
pub enum WriteError {
    /// A typed admin error (database, not found, bad input).
    Admin(AdminError),
    /// Constraint violations mapped to fields.
    Constraint(Vec<FieldMessage>),
}

impl From<AdminError> for WriteError {
    fn from(error: AdminError) -> Self {
        Self::Admin(error)
    }
}

impl From<sqlx::Error> for WriteError {
    fn from(error: sqlx::Error) -> Self {
        Self::Admin(AdminError::from(error))
    }
}

/// Maps a statement error to constraint messages when PostgreSQL named one.
fn write_error(error: sqlx::Error, table: &TableInfo) -> WriteError {
    match constraint_messages(&error, table) {
        Some(messages) => WriteError::Constraint(messages),
        None => WriteError::Admin(AdminError::from(error)),
    }
}

/// The field messages of a PostgreSQL constraint error, when recognizable.
fn constraint_messages(error: &sqlx::Error, table: &TableInfo) -> Option<Vec<FieldMessage>> {
    let sqlx::Error::Database(database) = error else {
        return None;
    };
    let code = database.code()?;
    match code.as_ref() {
        "23502" => {
            let column = error_column(database.as_ref())?;
            Some(vec![FieldMessage::new(column, "This field is required.")])
        },
        "23503" => {
            let name = database.constraint()?;
            let foreign_key = table
                .foreign_keys()
                .iter()
                .find(|foreign_key| foreign_key.constraint_name() == name)?;
            Some(
                foreign_key
                    .columns()
                    .iter()
                    .map(|column| FieldMessage::new(column.clone(), "No matching parent record."))
                    .collect(),
            )
        },
        "23505" => {
            let name = database.constraint()?;
            let columns = unique_columns(table, name);
            if columns.is_empty() {
                return None;
            }
            Some(
                columns
                    .into_iter()
                    .map(|column| FieldMessage::new(column, "This value is already taken."))
                    .collect(),
            )
        },
        _ => None,
    }
}

/// The column a PostgreSQL error names, when it is a Postgres error.
fn error_column(database: &dyn sqlx::error::DatabaseError) -> Option<&str> {
    database
        .as_error()
        .downcast_ref::<sqlx::postgres::PgDatabaseError>()
        .and_then(sqlx::postgres::PgDatabaseError::column)
}

/// The columns a unique constraint covers: the PK for `_pkey`, else every
/// column whose name the constraint contains.
fn unique_columns(table: &TableInfo, constraint: &str) -> Vec<String> {
    if constraint.ends_with("_pkey") {
        return table.primary_key().to_vec();
    }
    table
        .columns()
        .iter()
        .filter(|column| constraint.contains(column.name()))
        .map(|column| column.name().to_owned())
        .collect()
}

/// Inserts one record and returns its primary key.
///
/// Fields set to [`FieldValue::Missing`] are omitted (the column default
/// applies); [`FieldValue::Null`] writes SQL NULL.
///
/// # Errors
///
/// Returns [`AdminError::BadRequest`] when a submitted value does not parse as
/// its column type, and [`AdminError::Database`] when the insert fails (the
/// transaction is rolled back).
pub async fn create_record(
    pool: &PgPool,
    table: &TableInfo,
    fields: &[FormField],
    values: &[FieldValue],
    audit: &AuditContext<'_>,
) -> Result<PrimaryKey, WriteError> {
    let mut binds = Vec::new();
    for (field, value) in fields.iter().zip(values) {
        if matches!(value, FieldValue::Missing) {
            continue;
        }
        let column = table
            .column(field.name())
            .ok_or_else(|| AdminError::Internal {
                message: format!("the form field {:?} is not in the graph", field.name()),
            })?;
        binds.push((column, value));
    }

    let mut builder = QueryBuilder::<Postgres>::new("INSERT INTO ");
    builder.push(table.id().quoted());
    if binds.is_empty() {
        builder.push(" DEFAULT VALUES");
    } else {
        builder.push(" (");
        for (index, (column, _)) in binds.iter().enumerate() {
            if index > 0 {
                builder.push(", ");
            }
            builder.push(column.quoted_name());
        }
        builder.push(") VALUES (");
        for (index, (column, value)) in binds.iter().enumerate() {
            if index > 0 {
                builder.push(", ");
            }
            bind_value(&mut builder, column, value)?;
        }
        builder.push(")");
    }
    builder.push(" RETURNING *");

    let mut transaction = pool.begin().await?;
    let row = builder
        .build()
        .fetch_one(&mut *transaction)
        .await
        .map_err(|error| write_error(error, table))?;
    let cells = decode_row(&row)?;
    let key = row_primary_key(table, &cells).ok_or_else(|| {
        WriteError::Admin(AdminError::Internal {
            message: "the written row carries no primary key".to_owned(),
        })
    })?;
    record_audit(
        &mut transaction,
        AuditRecord {
            table,
            key: &key,
            action: "create",
            before: None,
            after: Some(row_json(table, &cells, audit.masked)),
            actor: audit.actor,
        },
    )
    .await?;
    transaction.commit().await?;
    Ok(key)
}

/// Updates one record by primary key.
///
/// # Errors
///
/// Returns [`AdminError::BadRequest`] when no field to set was submitted or a
/// value does not parse, [`AdminError::NotFound`] when no record matches, and
/// [`AdminError::Database`] when the update fails (rolled back).
pub async fn update_record(
    pool: &PgPool,
    table: &TableInfo,
    key: &PrimaryKey,
    fields: &[FormField],
    values: &[FieldValue],
    audit: &AuditContext<'_>,
) -> Result<(), WriteError> {
    let mut binds = Vec::new();
    for (field, value) in fields.iter().zip(values) {
        if matches!(value, FieldValue::Missing) {
            continue;
        }
        let column = table
            .column(field.name())
            .ok_or_else(|| AdminError::Internal {
                message: format!("the form field {:?} is not in the graph", field.name()),
            })?;
        binds.push((column, value));
    }
    if binds.is_empty() {
        return Err(AdminError::BadRequest {
            message: "no fields to update".to_owned(),
        }
        .into());
    }

    let mut builder = QueryBuilder::<Postgres>::new("UPDATE ");
    builder.push(table.id().quoted()).push(" SET ");
    for (index, (column, value)) in binds.iter().enumerate() {
        if index > 0 {
            builder.push(", ");
        }
        builder.push(column.quoted_name()).push(" = ");
        bind_value(&mut builder, column, value)?;
    }
    push_key_where(&mut builder, table, key)?;
    builder.push(" RETURNING *");

    let mut transaction = pool.begin().await?;
    // The before image, locked for the rest of the transaction.
    let mut before_builder = QueryBuilder::<Postgres>::new("SELECT * FROM ");
    before_builder.push(table.id().quoted());
    push_key_where(&mut before_builder, table, key)?;
    before_builder.push(" FOR UPDATE");
    let before_row = before_builder
        .build()
        .fetch_optional(&mut *transaction)
        .await?;
    let Some(before_row) = before_row else {
        return Err(AdminError::NotFound {
            path: format!("{}/{}", table.id().name(), key.encode()),
        }
        .into());
    };
    let before_cells = decode_row(&before_row)?;

    let row = builder
        .build()
        .fetch_optional(&mut *transaction)
        .await
        .map_err(|error| write_error(error, table))?;
    let Some(row) = row else {
        return Err(AdminError::NotFound {
            path: format!("{}/{}", table.id().name(), key.encode()),
        }
        .into());
    };
    let after_cells = decode_row(&row)?;
    record_audit(
        &mut transaction,
        AuditRecord {
            table,
            key,
            action: "update",
            before: Some(row_json(table, &before_cells, audit.masked)),
            after: Some(row_json(table, &after_cells, audit.masked)),
            actor: audit.actor,
        },
    )
    .await?;
    transaction.commit().await?;
    Ok(())
}

/// Deletes one record by primary key.
///
/// # Errors
///
/// Returns [`AdminError::NotFound`] when no record matches, and
/// [`AdminError::Database`] when the delete fails (rolled back).
pub async fn delete_record(
    pool: &PgPool,
    table: &TableInfo,
    key: &PrimaryKey,
    audit: &AuditContext<'_>,
) -> Result<(), AdminError> {
    let mut builder = QueryBuilder::<Postgres>::new("DELETE FROM ");
    builder.push(table.id().quoted());
    push_key_where(&mut builder, table, key)?;
    builder.push(" RETURNING *");

    let mut transaction = pool.begin().await?;
    let row = builder.build().fetch_optional(&mut *transaction).await?;
    let Some(row) = row else {
        return Err(AdminError::NotFound {
            path: format!("{}/{}", table.id().name(), key.encode()),
        });
    };
    let cells = decode_row(&row)?;
    record_audit(
        &mut transaction,
        AuditRecord {
            table,
            key,
            action: "delete",
            before: Some(row_json(table, &cells, audit.masked)),
            after: None,
            actor: audit.actor,
        },
    )
    .await?;
    transaction.commit().await?;
    Ok(())
}

/// Pushes `column = <value>`'s bind (or the `NULL` keyword).
fn bind_value(
    builder: &mut QueryBuilder<Postgres>,
    column: &ColumnInfo,
    value: &FieldValue,
) -> Result<(), AdminError> {
    match value {
        FieldValue::Null => {
            builder.push("NULL");
        },
        FieldValue::Value(text) => {
            parse_value(column, text)?.push_into(builder);
        },
        FieldValue::Missing => {
            return Err(AdminError::Internal {
                message: "a missing field reached the SQL writer".to_owned(),
            });
        },
    }
    Ok(())
}

/// Pushes `WHERE pk1 = $1 AND pk2 = $2 ...` in key order.
fn push_key_where(
    builder: &mut QueryBuilder<Postgres>,
    table: &TableInfo,
    key: &PrimaryKey,
) -> Result<(), AdminError> {
    if key.len() != table.primary_key().len() {
        return Err(AdminError::BadRequest {
            message: format!(
                "the primary key has {} components, expected {}",
                key.len(),
                table.primary_key().len()
            ),
        });
    }
    builder.push(" WHERE ");
    for (index, (name, raw)) in table.primary_key().iter().zip(key.parts()).enumerate() {
        if index > 0 {
            builder.push(" AND ");
        }
        let column = table.column(name).ok_or_else(|| AdminError::Internal {
            message: format!("the primary-key column {name:?} is not in the graph"),
        })?;
        builder.push(column.quoted_name()).push(" = ");
        parse_value(column, raw)?.push_into(builder);
    }
    Ok(())
}
