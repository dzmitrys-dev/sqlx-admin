//! Write paths: create, update and delete in one transaction each.
//!
//! Every identifier is graph-owned and quoted; every value is a typed bind or
//! the `NULL` keyword. A failed statement drops the transaction and rolls back.

use sqlx::{PgPool, Postgres, QueryBuilder};

use crate::{
    error::AdminError,
    form::{FieldValue, FormField},
    introspect::{ColumnInfo, TableInfo},
    query::{Cell, PrimaryKey, decode_row, parse_value},
};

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
) -> Result<PrimaryKey, AdminError> {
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
    let row = builder.build().fetch_one(&mut *transaction).await?;
    transaction.commit().await?;
    let cells = decode_row(&row)?;
    primary_key_of(table, &cells).ok_or_else(|| AdminError::Internal {
        message: "the written row carries no primary key".to_owned(),
    })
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
) -> Result<(), AdminError> {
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
        });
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
    builder.push(" RETURNING 1");

    let mut transaction = pool.begin().await?;
    let row = builder.build().fetch_optional(&mut *transaction).await?;
    if row.is_none() {
        return Err(AdminError::NotFound {
            path: format!("{}/{}", table.id().name(), key.encode()),
        });
    }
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
) -> Result<(), AdminError> {
    let mut builder = QueryBuilder::<Postgres>::new("DELETE FROM ");
    builder.push(table.id().quoted());
    push_key_where(&mut builder, table, key)?;
    builder.push(" RETURNING 1");

    let mut transaction = pool.begin().await?;
    let row = builder.build().fetch_optional(&mut *transaction).await?;
    if row.is_none() {
        return Err(AdminError::NotFound {
            path: format!("{}/{}", table.id().name(), key.encode()),
        });
    }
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

/// The primary key of one decoded row, when every key column is present and
/// non-NULL.
fn primary_key_of(table: &TableInfo, cells: &[Cell]) -> Option<PrimaryKey> {
    let mut parts = Vec::with_capacity(table.primary_key().len());
    for key in table.primary_key() {
        let index = table
            .columns()
            .iter()
            .position(|column| column.name() == key)?;
        let cell = cells.get(index)?;
        if matches!(cell, Cell::Null) {
            return None;
        }
        parts.push(cell.to_string());
    }
    Some(PrimaryKey::new(parts))
}
