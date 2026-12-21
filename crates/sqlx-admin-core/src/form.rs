//! Type-aware forms: the v0.1 widget matrix and the tri-state field model.
//!
//! Fields are always built from graph-owned [`TableInfo`] columns; a submitted
//! key that is not one of them is never looked at (no mass assignment).

use sqlx::PgPool;

use crate::{
    config::AdminConfig,
    error::AdminError,
    introspect::{ColumnInfo, SchemaGraph, TableInfo},
    query::{Cell, PrimaryKey, detail::fetch_record},
};

/// One field's submitted state (CRUD-03).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldValue {
    /// The field was absent: keep the current value or use the column default.
    Missing,
    /// The field was submitted as NULL.
    Null,
    /// The field carried a value.
    Value(String),
}

impl FieldValue {
    /// Reads one field out of the submitted pairs: `n_<name>` marks NULL,
    /// `f_<name>` carries a value, neither means missing. NULL wins when both
    /// are present.
    #[must_use]
    pub fn from_pairs(name: &str, pairs: &[(String, String)]) -> Self {
        let value_key = format!("f_{name}");
        let null_key = format!("n_{name}");
        if pairs.iter().any(|(key, _)| *key == null_key) {
            return Self::Null;
        }
        match pairs.iter().find(|(key, _)| *key == value_key) {
            Some((_, value)) => Self::Value(value.clone()),
            None => Self::Missing,
        }
    }
}

/// The HTML control one column gets (CRUD-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Widget {
    /// A single-line text input.
    Text,
    /// A number input.
    Number,
    /// A checkbox.
    Checkbox,
    /// A multi-line textarea.
    Textarea,
    /// A JSON textarea.
    Json,
    /// A date input.
    Date,
    /// A datetime-local input.
    DateTime,
    /// A select over the enum variants.
    Select,
}

impl Widget {
    /// The widget for one catalog column.
    #[must_use]
    pub fn for_column(column: &ColumnInfo, graph: &SchemaGraph) -> Self {
        if graph.enum_variants(column.udt_name()).is_some() {
            return Self::Select;
        }
        match column.udt_name() {
            "bool" => Self::Checkbox,
            "int2" | "int4" | "int8" | "float4" | "float8" | "numeric" => Self::Number,
            "json" | "jsonb" => Self::Json,
            "date" => Self::Date,
            "timestamp" | "timestamptz" => Self::DateTime,
            "text" if column.max_length().is_none() => Self::Textarea,
            _ => Self::Text,
        }
    }
}

/// One form field, built from the graph only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormField {
    name: String,
    data_type: String,
    udt_name: String,
    is_nullable: bool,
    widget: Widget,
    variants: Vec<String>,
    value: FieldValue,
    fk_parent: Option<String>,
}

impl FormField {
    /// Builds one field from a catalog column, its widget and its value.
    #[must_use]
    pub fn from_column(column: &ColumnInfo, graph: &SchemaGraph, value: FieldValue) -> Self {
        let widget = Widget::for_column(column, graph);
        let variants = graph
            .enum_variants(column.udt_name())
            .map(<[String]>::to_vec)
            .unwrap_or_default();
        Self {
            name: column.name().to_owned(),
            data_type: column.data_type().to_owned(),
            udt_name: column.udt_name().to_owned(),
            is_nullable: column.is_nullable(),
            widget,
            variants,
            value,
            fk_parent: None,
        }
    }

    /// Marks this field as the single column of a foreign key to `parent`.
    #[must_use]
    pub fn with_fk_parent(mut self, parent: Option<String>) -> Self {
        self.fk_parent = parent;
        self
    }

    /// The parent table of a single-column foreign key, when this field is one.
    #[must_use]
    pub fn fk_parent(&self) -> Option<&str> {
        self.fk_parent.as_deref()
    }

    /// The column name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The readable SQL type.
    #[must_use]
    pub fn data_type(&self) -> &str {
        &self.data_type
    }

    /// The underlying type name.
    #[must_use]
    pub fn udt_name(&self) -> &str {
        &self.udt_name
    }

    /// Whether the column accepts NULL.
    #[must_use]
    pub fn is_nullable(&self) -> bool {
        self.is_nullable
    }

    /// The control this field renders.
    #[must_use]
    pub fn widget(&self) -> Widget {
        self.widget
    }

    /// The enum variants for a select widget.
    #[must_use]
    pub fn variants(&self) -> &[String] {
        &self.variants
    }

    /// The field's current or submitted value.
    #[must_use]
    pub fn value(&self) -> &FieldValue {
        &self.value
    }

    /// The value as text; empty for missing and NULL.
    #[must_use]
    pub fn value_text(&self) -> &str {
        match &self.value {
            FieldValue::Value(text) => text,
            FieldValue::Missing | FieldValue::Null => "",
        }
    }

    /// A copy of this field carrying `value`.
    #[must_use]
    pub fn with_value(&self, value: FieldValue) -> Self {
        let mut next = self.clone();
        next.value = value;
        next
    }
}

/// One field-level message from a failed write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldMessage {
    /// The graph-owned column name.
    pub column: String,
    /// The client-safe message.
    pub message: String,
}

impl FieldMessage {
    /// Creates a message for `column`.
    #[must_use]
    pub fn new(column: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            column: column.into(),
            message: message.into(),
        }
    }
}

/// Applies the submitted values to the fields for re-rendering.
#[must_use]
pub fn apply_values(fields: &[FormField], values: &[FieldValue]) -> Vec<FormField> {
    fields
        .iter()
        .zip(values)
        .map(|(field, value)| field.with_value(value.clone()))
        .collect()
}

/// The empty create form of one relation.
#[must_use]
pub fn create_form(graph: &SchemaGraph, table: &TableInfo) -> Vec<FormField> {
    form_fields(graph, table, None)
}

/// One field per column, with the row's values when a record is shown.
fn form_fields(graph: &SchemaGraph, table: &TableInfo, cells: Option<&[Cell]>) -> Vec<FormField> {
    table
        .columns()
        .iter()
        .enumerate()
        .map(|(index, column)| {
            let value = match cells.and_then(|cells| cells.get(index)) {
                Some(Cell::Null) => FieldValue::Null,
                Some(other) => FieldValue::Value(other.to_string()),
                None => FieldValue::Missing,
            };
            FormField::from_column(column, graph, value).with_fk_parent(fk_parent(
                graph,
                table,
                column.name(),
            ))
        })
        .collect()
}

/// The FK parent table of one column, when it is the single column of a
/// single-column FK whose parent columns are the parent's primary key.
fn fk_parent(graph: &SchemaGraph, table: &TableInfo, column: &str) -> Option<String> {
    table
        .foreign_keys()
        .iter()
        .find(|foreign_key| {
            foreign_key.columns().len() == 1
                && foreign_key
                    .columns()
                    .first()
                    .is_some_and(|name| name == column)
                && foreign_key.parent_columns().len() == 1
        })
        .and_then(|foreign_key| {
            let parent = graph.table(foreign_key.parent().name())?;
            (parent.primary_key() == foreign_key.parent_columns())
                .then(|| parent.id().name().to_owned())
        })
}

/// The prefilled edit form of one record.
///
/// # Errors
///
/// Returns [`AdminError::BadRequest`] for a PK-less relation or a wrong key
/// arity, and [`AdminError::NotFound`] when the record does not exist.
pub async fn edit_form(
    pool: &PgPool,
    config: &AdminConfig,
    graph: &SchemaGraph,
    table: &TableInfo,
    pk_segment: &str,
) -> Result<Vec<FormField>, AdminError> {
    if table.primary_key().is_empty() {
        return Err(AdminError::BadRequest {
            message: "the relation has no primary key".to_owned(),
        });
    }
    let key = PrimaryKey::decode(pk_segment)?;
    if key.len() != table.primary_key().len() {
        return Err(AdminError::BadRequest {
            message: format!(
                "the primary key has {} components, expected {}",
                key.len(),
                table.primary_key().len()
            ),
        });
    }
    let Some(mut cells) = fetch_record(pool, table, &key).await? else {
        return Err(AdminError::NotFound {
            path: format!("{}/{pk_segment}", table.id().name()),
        });
    };
    crate::mask::mask_cells(table, &mut cells, config.masked_columns_value());
    Ok(table
        .columns()
        .iter()
        .zip(&cells)
        .map(|(column, cell)| {
            let value = match cell {
                Cell::Null => FieldValue::Null,
                other => FieldValue::Value(other.to_string()),
            };
            FormField::from_column(column, graph, value).with_fk_parent(fk_parent(
                graph,
                table,
                column.name(),
            ))
        })
        .collect())
}

/// Parses a submitted body into one tri-state value per field, in field order.
///
/// # Errors
///
/// Returns [`AdminError::BadRequest`] when the body is not UTF-8 or not a
/// urlencoded pair list.
pub fn parse_form(fields: &[FormField], body: &[u8]) -> Result<Vec<FieldValue>, AdminError> {
    let body = std::str::from_utf8(body).map_err(|_| AdminError::BadRequest {
        message: "the form body is not UTF-8".to_owned(),
    })?;
    let pairs = serde_urlencoded::from_str::<Vec<(String, String)>>(body).map_err(|error| {
        AdminError::BadRequest {
            message: format!("malformed form body: {error}"),
        }
    })?;
    Ok(fields
        .iter()
        .map(|field| {
            let value = FieldValue::from_pairs(&field.name, &pairs);
            // An empty control means "not submitted" for every type that is
            // not text: the column default (create) or the current value
            // (update) applies, and the NULL toggle stays the explicit way to
            // clear it.
            match value {
                FieldValue::Value(text)
                    if text.is_empty() && !crate::query::is_string_type(field.udt_name()) =>
                {
                    FieldValue::Missing
                },
                other => other,
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::{FieldValue, Widget, parse_form};
    use crate::{
        error::AdminError,
        form::FormField,
        introspect::{ColumnInfo, SchemaGraph},
    };

    fn column(name: &str, udt_name: &str, is_nullable: bool) -> ColumnInfo {
        ColumnInfo::new(name, udt_name, udt_name, is_nullable, None, false, None)
    }

    fn fields() -> Vec<FormField> {
        let graph = SchemaGraph::new();
        vec![
            FormField::from_column(&column("name", "text", false), &graph, FieldValue::Missing),
            FormField::from_column(&column("note", "text", true), &graph, FieldValue::Missing),
            FormField::from_column(
                &column("active", "bool", false),
                &graph,
                FieldValue::Missing,
            ),
        ]
    }

    #[test]
    fn absent_key_is_missing() {
        let values = parse_form(&fields(), b"other=1").expect("parses");
        assert_eq!(
            values,
            [
                FieldValue::Missing,
                FieldValue::Missing,
                FieldValue::Missing
            ]
        );
    }

    #[test]
    fn explicit_null_is_null() {
        let values = parse_form(&fields(), b"n_note=1").expect("parses");
        assert_eq!(values.get(1), Some(&FieldValue::Null));
    }

    #[test]
    fn a_value_is_carried_verbatim() {
        let values = parse_form(&fields(), b"f_name=abc&f_note=").expect("parses");
        assert_eq!(values.first(), Some(&FieldValue::Value("abc".to_owned())));
        assert_eq!(values.get(1), Some(&FieldValue::Value(String::new())));
    }

    #[test]
    fn null_wins_over_a_value() {
        let values = parse_form(&fields(), b"f_note=x&n_note=1").expect("parses");
        assert_eq!(values.get(1), Some(&FieldValue::Null));
    }

    #[test]
    fn a_checkbox_submits_on() {
        let values = parse_form(&fields(), b"f_active=on").expect("parses");
        assert_eq!(values.get(2), Some(&FieldValue::Value("on".to_owned())));
    }

    #[test]
    fn an_empty_non_text_control_is_missing() {
        let graph = SchemaGraph::new();
        let fields = vec![
            FormField::from_column(&column("id", "int8", false), &graph, FieldValue::Missing),
            FormField::from_column(&column("name", "text", true), &graph, FieldValue::Missing),
        ];
        let values = parse_form(&fields, b"f_id=&f_name=").expect("parses");
        assert_eq!(values.first(), Some(&FieldValue::Missing));
        assert_eq!(values.get(1), Some(&FieldValue::Value(String::new())));
    }

    #[test]
    fn a_malformed_body_is_a_typed_400() {
        assert!(matches!(
            parse_form(&fields(), &[0xFF, 0xFE]),
            Err(AdminError::BadRequest { .. })
        ));
    }

    #[test]
    fn the_widget_matrix_covers_the_v01_types() {
        let graph = SchemaGraph::new();
        let cases = [
            ("bool", Widget::Checkbox),
            ("int8", Widget::Number),
            ("numeric", Widget::Number),
            ("jsonb", Widget::Json),
            ("date", Widget::Date),
            ("timestamptz", Widget::DateTime),
            ("varchar", Widget::Text),
            ("uuid", Widget::Text),
        ];
        for (udt, expected) in cases {
            assert_eq!(
                Widget::for_column(&column("c", udt, true), &graph),
                expected,
                "{udt}"
            );
        }
    }

    #[test]
    fn an_enum_column_is_a_select() {
        let mut graph = SchemaGraph::new();
        graph.insert_enum("mood", vec!["happy".to_owned(), "sad".to_owned()]);
        let field =
            FormField::from_column(&column("mood", "mood", true), &graph, FieldValue::Missing);
        assert_eq!(field.widget(), Widget::Select);
        assert_eq!(field.variants(), ["happy", "sad"]);
    }
}
