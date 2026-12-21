//! Typed binding of submitted values, per catalog column type.
//!
//! Every value crosses the HTTP boundary as text; this module is the only place
//! it becomes a typed bind. A type outside the native matrix keeps its text form
//! and may only be compared as text.

use rust_decimal::Decimal;
use time::{
    Date, OffsetDateTime, PrimitiveDateTime, Time, format_description::well_known::Rfc3339,
    macros::format_description,
};
use uuid::Uuid;

use crate::{error::AdminError, introspect::ColumnInfo};

/// One value ready to be bound to a SQL parameter.
#[derive(Debug, Clone)]
pub enum Bind {
    /// A boolean.
    Bool(bool),
    /// A `smallint`.
    I16(i16),
    /// An `integer`.
    I32(i32),
    /// A `bigint`.
    I64(i64),
    /// A `real`.
    F32(f32),
    /// A `double precision`.
    F64(f64),
    /// A `numeric`.
    Numeric(Decimal),
    /// A `uuid`.
    Uuid(Uuid),
    /// Text, and the fallback of every type without a native bind.
    Text(String),
    /// A `date`.
    Date(Date),
    /// A `time`.
    Time(Time),
    /// A `timestamp`.
    Timestamp(PrimitiveDateTime),
    /// A `timestamptz`.
    TimestampTz(OffsetDateTime),
    /// A `json` or `jsonb` value.
    Json(serde_json::Value),
}

impl Bind {
    /// Whether this is the text fallback of a type with no native bind.
    #[must_use]
    pub fn is_text_fallback(&self) -> bool {
        matches!(self, Self::Text(_))
    }

    /// Pushes this value into `builder` as one bound parameter.
    pub(crate) fn push_into(self, builder: &mut sqlx::QueryBuilder<sqlx::Postgres>) {
        match self {
            Self::Bool(value) => {
                builder.push_bind(value);
            },
            Self::I16(value) => {
                builder.push_bind(value);
            },
            Self::I32(value) => {
                builder.push_bind(value);
            },
            Self::I64(value) => {
                builder.push_bind(value);
            },
            Self::F32(value) => {
                builder.push_bind(value);
            },
            Self::F64(value) => {
                builder.push_bind(value);
            },
            Self::Numeric(value) => {
                builder.push_bind(value);
            },
            Self::Uuid(value) => {
                builder.push_bind(value);
            },
            Self::Text(value) => {
                builder.push_bind(value);
            },
            Self::Date(value) => {
                builder.push_bind(value);
            },
            Self::Time(value) => {
                builder.push_bind(value);
            },
            Self::Timestamp(value) => {
                builder.push_bind(value);
            },
            Self::TimestampTz(value) => {
                builder.push_bind(value);
            },
            Self::Json(value) => {
                builder.push_bind(value);
            },
        }
    }
}

/// Whether the type is PostgreSQL's own string family.
#[must_use]
pub fn is_string_type(udt_name: &str) -> bool {
    matches!(udt_name, "text" | "varchar" | "bpchar" | "name" | "citext")
}

/// Parses one submitted value according to the column's underlying type.
///
/// Types outside the native matrix keep their text form; the caller decides
/// whether a text comparison is meaningful for them.
///
/// # Errors
///
/// Returns [`AdminError::BadRequest`] when the value does not parse as the
/// column's type; the message names the column, never the SQL.
pub fn parse_value(column: &ColumnInfo, raw: &str) -> Result<Bind, AdminError> {
    let invalid = |expected: &str| AdminError::BadRequest {
        message: format!("{} must be {expected}, got {raw:?}", column.name()),
    };
    match column.udt_name() {
        "bool" => match raw {
            "true" | "1" => Ok(Bind::Bool(true)),
            "false" | "0" => Ok(Bind::Bool(false)),
            _ => Err(invalid("true, false, 1 or 0")),
        },
        "int2" => raw
            .parse()
            .map(Bind::I16)
            .map_err(|_| invalid("a small integer")),
        "int4" => raw
            .parse()
            .map(Bind::I32)
            .map_err(|_| invalid("an integer")),
        "int8" => raw
            .parse()
            .map(Bind::I64)
            .map_err(|_| invalid("a big integer")),
        "float4" => raw.parse().map(Bind::F32).map_err(|_| invalid("a number")),
        "float8" => raw.parse().map(Bind::F64).map_err(|_| invalid("a number")),
        "numeric" => Decimal::from_str_exact(raw)
            .map(Bind::Numeric)
            .map_err(|_| invalid("a decimal number")),
        "uuid" => Uuid::parse_str(raw)
            .map(Bind::Uuid)
            .map_err(|_| invalid("a UUID")),
        "date" => Date::parse(raw, format_description!("[year]-[month]-[day]"))
            .map(Bind::Date)
            .map_err(|_| invalid("an ISO date (YYYY-MM-DD)")),
        "time" => Time::parse(raw, format_description!("[hour]:[minute]:[second]"))
            .map(Bind::Time)
            .map_err(|_| invalid("an ISO time (HH:MM:SS)")),
        "timestamp" => PrimitiveDateTime::parse(
            raw,
            format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]"),
        )
        .map(Bind::Timestamp)
        .map_err(|_| invalid("an ISO timestamp (YYYY-MM-DDTHH:MM:SS)")),
        "timestamptz" => OffsetDateTime::parse(raw, &Rfc3339)
            .or_else(|_| {
                PrimitiveDateTime::parse(
                    raw,
                    format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]"),
                )
                .map(PrimitiveDateTime::assume_utc)
            })
            .map(Bind::TimestampTz)
            .map_err(|_| invalid("an RFC 3339 timestamp or YYYY-MM-DDTHH:MM:SS (UTC)")),
        "json" | "jsonb" => serde_json::from_str(raw)
            .map(Bind::Json)
            .map_err(|_| invalid("valid JSON")),
        _ => Ok(Bind::Text(raw.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::Decimal;
    use time::{
        Date, OffsetDateTime, PrimitiveDateTime, Time, format_description::well_known::Rfc3339,
        macros::format_description,
    };
    use uuid::Uuid;

    use super::{Bind, is_string_type, parse_value};
    use crate::introspect::ColumnInfo;

    fn column(udt_name: &str) -> ColumnInfo {
        ColumnInfo::new("value", udt_name, udt_name, true, None, false, None)
    }

    fn parse(udt_name: &str, raw: &str) -> Result<Bind, crate::error::AdminError> {
        parse_value(&column(udt_name), raw)
    }

    #[test]
    fn integers_bind_to_their_exact_width() {
        assert!(matches!(parse("int2", "7"), Ok(Bind::I16(7))));
        assert!(matches!(parse("int4", "70000"), Ok(Bind::I32(70_000_i32))));
        assert!(matches!(
            parse("int8", "7000000000"),
            Ok(Bind::I64(7_000_000_000))
        ));
        assert!(parse("int8", "x").is_err());
    }

    #[test]
    fn booleans_accept_both_spellings() {
        for (raw, expected) in [("true", true), ("1", true), ("false", false), ("0", false)] {
            assert!(matches!(parse("bool", raw), Ok(Bind::Bool(value)) if value == expected));
        }
        assert!(parse("bool", "yes").is_err());
    }

    #[test]
    fn floats_numerics_and_uuids_parse() {
        assert!(matches!(parse("float4", "1.5"), Ok(Bind::F32(_))));
        assert!(matches!(parse("float8", "1.5"), Ok(Bind::F64(_))));
        assert!(matches!(
            parse("numeric", "10.25"),
            Ok(Bind::Numeric(value)) if value == Decimal::new(1025, 2)
        ));
        let uuid = Uuid::nil();
        assert!(matches!(
            parse("uuid", &uuid.to_string()),
            Ok(Bind::Uuid(value)) if value == uuid
        ));
        assert!(parse("uuid", "not-a-uuid").is_err());
    }

    #[test]
    fn date_and_time_types_parse_iso_forms() {
        assert!(matches!(
            parse("date", "2026-12-21"),
            Ok(Bind::Date(value)) if value == Date::from_calendar_date(2026, time::Month::December, 21).expect("valid date")
        ));
        assert!(matches!(
            parse("time", "09:35:00"),
            Ok(Bind::Time(value)) if value == Time::from_hms(9, 35, 0).expect("valid time")
        ));
        assert!(matches!(
            parse("timestamp", "2026-12-21T09:35:00"),
            Ok(Bind::Timestamp(_))
        ));
        let offset =
            OffsetDateTime::parse("2026-12-21T09:35:00Z", &Rfc3339).expect("valid rfc3339");
        assert!(matches!(
            parse("timestamptz", "2026-12-21T09:35:00Z"),
            Ok(Bind::TimestampTz(value)) if value == offset
        ));
        let naive = PrimitiveDateTime::new(
            Date::from_calendar_date(2026, time::Month::December, 21).expect("valid date"),
            Time::from_hms(9, 35, 0).expect("valid time"),
        );
        let formatted = naive
            .format(format_description!(
                "[year]-[month]-[day]T[hour]:[minute]:[second]"
            ))
            .expect("formats");
        assert!(
            matches!(parse("timestamp", &formatted), Ok(Bind::Timestamp(value)) if value == naive)
        );
        assert!(parse("date", "21.12.2026").is_err());
    }

    #[test]
    fn json_parses_and_strings_pass_through() {
        assert!(matches!(parse("jsonb", r#"{"a":1}"#), Ok(Bind::Json(_))));
        assert!(parse("jsonb", "{oops").is_err());
        assert!(matches!(parse("text", "plain"), Ok(Bind::Text(value)) if value == "plain"));
        assert!(matches!(parse("inet", "10.0.0.1"), Ok(Bind::Text(value)) if value == "10.0.0.1"));
    }

    #[test]
    fn string_family_is_recognized() {
        assert!(is_string_type("text"));
        assert!(is_string_type("citext"));
        assert!(!is_string_type("int8"));
        assert!(!is_string_type("order_status"));
    }
}
