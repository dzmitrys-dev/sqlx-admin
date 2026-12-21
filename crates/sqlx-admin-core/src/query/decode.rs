//! Typed decoding of result rows.
//!
//! The builder casts every column outside the decode matrix to `::text`, so a
//! row always decodes: known types into their variant, everything else into
//! [`Cell::Text`].

use std::fmt;

use sqlx::{Column, Row, TypeInfo, ValueRef, postgres::PgRow};

use crate::error::AdminError;
use time::macros::format_description;

/// One decoded cell, ready for rendering.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    /// Text, and every value selected through a `::text` cast.
    Text(String),
    /// An integer (smaller widths widened).
    Int(i64),
    /// A floating-point number.
    Float(f64),
    /// A boolean.
    Bool(bool),
    /// An exact decimal, kept as its textual form.
    Numeric(String),
    /// A UUID, kept as its textual form.
    Uuid(String),
    /// A timestamp, kept as its textual form.
    Timestamp(String),
    /// JSON, kept as its textual form.
    Json(String),
    /// SQL NULL.
    Null,
}

impl fmt::Display for Cell {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(value)
            | Self::Numeric(value)
            | Self::Uuid(value)
            | Self::Timestamp(value)
            | Self::Json(value) => formatter.write_str(value),
            Self::Int(value) => write!(formatter, "{value}"),
            Self::Float(value) => write!(formatter, "{value}"),
            Self::Bool(value) => write!(formatter, "{value}"),
            Self::Null => formatter.write_str("NULL"),
        }
    }
}

/// Whether `udt_name` decodes natively, without a `::text` cast in the SELECT.
#[must_use]
pub fn is_decodable(udt_name: &str) -> bool {
    matches!(
        udt_name,
        "bool"
            | "int2"
            | "int4"
            | "int8"
            | "float4"
            | "float8"
            | "numeric"
            | "uuid"
            | "timestamp"
            | "timestamptz"
            | "json"
            | "jsonb"
    )
}

/// Decodes one row into typed cells, in column order.
///
/// `NULL` is checked before the type match, so a nullable column of any type
/// decodes to [`Cell::Null`].
///
/// # Errors
///
/// Returns [`AdminError::Database`] when a column does not match the decode
/// matrix - which can only happen if it was selected without the `::text` cast.
pub fn decode_row(row: &PgRow) -> Result<Vec<Cell>, AdminError> {
    let mut cells = Vec::with_capacity(row.len());
    for (index, column) in row.columns().iter().enumerate() {
        if row.try_get_raw(index)?.is_null() {
            cells.push(Cell::Null);
            continue;
        }
        let cell = match column.type_info().name() {
            "BOOL" => Cell::Bool(row.try_get(index)?),
            "INT2" => Cell::Int(i64::from(row.try_get::<i16, _>(index)?)),
            "INT4" => Cell::Int(i64::from(row.try_get::<i32, _>(index)?)),
            "INT8" => Cell::Int(row.try_get(index)?),
            "FLOAT4" => Cell::Float(f64::from(row.try_get::<f32, _>(index)?)),
            "FLOAT8" => Cell::Float(row.try_get(index)?),
            "NUMERIC" => Cell::Numeric(row.try_get::<rust_decimal::Decimal, _>(index)?.to_string()),
            "UUID" => Cell::Uuid(row.try_get::<uuid::Uuid, _>(index)?.to_string()),
            "TIMESTAMP" => {
                let value = row.try_get::<time::PrimitiveDateTime, _>(index)?;
                Cell::Timestamp(
                    value
                        .format(format_description!(
                            "[year]-[month]-[day]T[hour]:[minute]:[second]"
                        ))
                        .map_err(|_| AdminError::Internal {
                            message: "a timestamp could not be formatted".to_owned(),
                        })?,
                )
            },
            "TIMESTAMPTZ" => {
                let value = row.try_get::<time::OffsetDateTime, _>(index)?;
                Cell::Timestamp(
                    value
                        .format(&time::format_description::well_known::Rfc3339)
                        .map_err(|_| AdminError::Internal {
                            message: "a timestamptz could not be formatted".to_owned(),
                        })?,
                )
            },
            "JSON" | "JSONB" => Cell::Json(row.try_get::<serde_json::Value, _>(index)?.to_string()),
            _ => Cell::Text(row.try_get(index)?),
        };
        cells.push(cell);
    }
    Ok(cells)
}
