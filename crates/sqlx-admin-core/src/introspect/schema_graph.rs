//! Schema graph domain model: the allowlist of tables, columns, keys and enums
//! every admin query is validated against.
//!
//! [`TableId`] and [`quote_ident`] are the only path from a name that came out of
//! an HTTP request to SQL text: a name is first resolved to a graph-owned
//! [`TableInfo`] and then quoted, so a hostile identifier can never escape its
//! role as one inert identifier.

use std::collections::BTreeMap;
use std::fmt;

/// Quote one SQL identifier.
///
/// Wraps the value in double quotes and doubles every internal double quote, so
/// the result is always exactly one identifier - whatever the input contained.
///
/// # Examples
///
/// ```
/// use sqlx_admin_core::introspect::quote_ident;
///
/// assert_eq!(quote_ident("users"), "\"users\"");
/// assert_eq!(quote_ident("a\"b"), "\"a\"\"b\"");
/// ```
#[must_use]
pub fn quote_ident(raw: &str) -> String {
    format!("\"{}\"", raw.replace('"', "\"\""))
}

/// A schema-qualified relation name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TableId {
    schema: String,
    name: String,
}

impl TableId {
    /// Creates an id from a schema and a relation name.
    #[must_use]
    pub fn new(schema: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            schema: schema.into(),
            name: name.into(),
        }
    }

    /// The schema the relation lives in.
    #[must_use]
    pub fn schema(&self) -> &str {
        &self.schema
    }

    /// The relation name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The quoted, dot-joined form SQL is allowed to see.
    #[must_use]
    pub fn quoted(&self) -> String {
        format!("{}.{}", quote_ident(&self.schema), quote_ident(&self.name))
    }
}

impl fmt::Display for TableId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}", self.schema, self.name)
    }
}

/// Metadata for one column of a relation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnInfo {
    name: String,
    data_type: String,
    udt_name: String,
    is_nullable: bool,
    column_default: Option<String>,
    is_primary_key: bool,
    max_length: Option<i32>,
}

impl ColumnInfo {
    /// Creates column metadata exactly as the catalog reports it.
    ///
    /// The seven parameters mirror the catalog columns one-to-one; grouping them
    /// into a struct would only duplicate the catalog row shape.
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        data_type: impl Into<String>,
        udt_name: impl Into<String>,
        is_nullable: bool,
        column_default: Option<String>,
        is_primary_key: bool,
        max_length: Option<i32>,
    ) -> Self {
        Self {
            name: name.into(),
            data_type: data_type.into(),
            udt_name: udt_name.into(),
            is_nullable,
            column_default,
            is_primary_key,
            max_length,
        }
    }

    /// The column name as the catalog reports it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The formatted SQL data type (for example `character varying(255)`).
    #[must_use]
    pub fn data_type(&self) -> &str {
        &self.data_type
    }

    /// The underlying type name (for example `varchar` or an enum type name).
    #[must_use]
    pub fn udt_name(&self) -> &str {
        &self.udt_name
    }

    /// Whether the column accepts `NULL`.
    #[must_use]
    pub fn is_nullable(&self) -> bool {
        self.is_nullable
    }

    /// The column default expression, when one exists.
    #[must_use]
    pub fn column_default(&self) -> Option<&str> {
        self.column_default.as_deref()
    }

    /// Whether the column participates in the primary key.
    #[must_use]
    pub fn is_primary_key(&self) -> bool {
        self.is_primary_key
    }

    /// The declared maximum length, when the type has one.
    #[must_use]
    pub fn max_length(&self) -> Option<i32> {
        self.max_length
    }

    /// The quoted column name.
    #[must_use]
    pub fn quoted_name(&self) -> String {
        quote_ident(&self.name)
    }
}

/// What kind of relation a [`TableInfo`] describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelationKind {
    /// An ordinary or partitioned table.
    Table,
    /// A view.
    View,
    /// A materialized view.
    MaterializedView,
    /// A foreign table.
    ForeignTable,
}

impl RelationKind {
    /// The human-readable badge text.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Table => "table",
            Self::View => "view",
            Self::MaterializedView => "materialized view",
            Self::ForeignTable => "foreign table",
        }
    }
}

/// A foreign-key constraint: child columns referencing a parent relation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForeignKey {
    columns: Vec<String>,
    parent: TableId,
    parent_columns: Vec<String>,
    constraint_name: String,
}

impl ForeignKey {
    /// Creates a foreign-key description.
    #[must_use]
    pub fn new(
        columns: Vec<String>,
        parent: TableId,
        parent_columns: Vec<String>,
        constraint_name: impl Into<String>,
    ) -> Self {
        Self {
            columns,
            parent,
            parent_columns,
            constraint_name: constraint_name.into(),
        }
    }

    /// The child columns, in constraint order.
    #[must_use]
    pub fn columns(&self) -> &[String] {
        &self.columns
    }

    /// The referenced parent relation.
    #[must_use]
    pub fn parent(&self) -> &TableId {
        &self.parent
    }

    /// The referenced parent columns, in constraint order.
    #[must_use]
    pub fn parent_columns(&self) -> &[String] {
        &self.parent_columns
    }

    /// The constraint name as PostgreSQL reports it.
    #[must_use]
    pub fn constraint_name(&self) -> &str {
        &self.constraint_name
    }
}

/// Everything the admin knows about one browsable relation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableInfo {
    id: TableId,
    kind: RelationKind,
    columns: Vec<ColumnInfo>,
    primary_key: Vec<String>,
    foreign_keys: Vec<ForeignKey>,
    estimated_rows: Option<u64>,
}

impl TableInfo {
    /// Creates relation metadata.
    #[must_use]
    pub fn new(
        id: TableId,
        kind: RelationKind,
        columns: Vec<ColumnInfo>,
        primary_key: Vec<String>,
        foreign_keys: Vec<ForeignKey>,
        estimated_rows: Option<u64>,
    ) -> Self {
        Self {
            id,
            kind,
            columns,
            primary_key,
            foreign_keys,
            estimated_rows,
        }
    }

    /// The schema-qualified relation id.
    #[must_use]
    pub fn id(&self) -> &TableId {
        &self.id
    }

    /// What kind of relation this is.
    #[must_use]
    pub fn kind(&self) -> RelationKind {
        self.kind
    }

    /// Every column, in catalog order.
    #[must_use]
    pub fn columns(&self) -> &[ColumnInfo] {
        &self.columns
    }

    /// The primary-key columns in ordinal order.
    #[must_use]
    pub fn primary_key(&self) -> &[String] {
        &self.primary_key
    }

    /// The foreign keys declared on this relation.
    #[must_use]
    pub fn foreign_keys(&self) -> &[ForeignKey] {
        &self.foreign_keys
    }

    /// The planner's row estimate, when the catalog has one.
    #[must_use]
    pub fn estimated_rows(&self) -> Option<u64> {
        self.estimated_rows
    }

    /// Looks a column up by its exact catalog name.
    #[must_use]
    pub fn column(&self, name: &str) -> Option<&ColumnInfo> {
        self.columns.iter().find(|column| column.name() == name)
    }

    /// The human-readable column used when this relation is referenced by a
    /// foreign key.
    ///
    /// Prefers `name`, `title`, `email`, `slug`, then the first primary-key
    /// column, then the first column (relations without a primary key, such as
    /// views).
    #[must_use]
    pub fn display_column(&self) -> Option<&ColumnInfo> {
        const PREFERRED: [&str; 4] = ["name", "title", "email", "slug"];
        PREFERRED
            .iter()
            .find_map(|preferred| self.column(preferred))
            .or_else(|| self.primary_key.iter().find_map(|pk| self.column(pk)))
            .or_else(|| self.columns.first())
    }
}

/// The immutable allowlist of browsable relations and enum types.
///
/// `BTreeMap` keeps iteration order deterministic (sidebar order, first-match
/// lookup across schemas).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SchemaGraph {
    tables: BTreeMap<TableId, TableInfo>,
    enums: BTreeMap<String, Vec<String>>,
}

impl SchemaGraph {
    /// Creates an empty graph.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Resolves a URL-supplied relation name to a graph-owned table.
    ///
    /// When two schemas hold the same relation name, the first in `BTreeMap`
    /// order wins, deterministically.
    #[must_use]
    pub fn table(&self, name: &str) -> Option<&TableInfo> {
        self.tables.values().find(|table| table.id().name() == name)
    }

    /// The catalog-ordered variants of an enum type, by `udt_name`.
    #[must_use]
    pub fn enum_variants(&self, name: &str) -> Option<&[String]> {
        self.enums.get(name).map(Vec::as_slice)
    }

    /// Every browsable relation, in deterministic order.
    pub fn tables(&self) -> impl Iterator<Item = &TableInfo> {
        self.tables.values()
    }

    /// Whether the graph knows no relations.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tables.is_empty()
    }

    /// Adds or replaces one relation.
    pub fn insert_table(&mut self, table: TableInfo) {
        self.tables.insert(table.id().clone(), table);
    }

    /// Adds or replaces one enum type.
    pub fn insert_enum(&mut self, name: impl Into<String>, variants: Vec<String>) {
        self.enums.insert(name.into(), variants);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn column(name: &str) -> ColumnInfo {
        ColumnInfo::new(name, "text", "text", true, None, false, None)
    }

    fn table(schema: &str, name: &str, columns: &[&str], primary_key: &[&str]) -> TableInfo {
        TableInfo::new(
            TableId::new(schema, name),
            RelationKind::Table,
            columns.iter().map(|c| column(c)).collect(),
            primary_key.iter().map(|c| (*c).to_owned()).collect(),
            Vec::new(),
            None,
        )
    }

    #[test]
    fn quote_ident_wraps_and_doubles() {
        assert_eq!(quote_ident("users"), "\"users\"");
        assert_eq!(quote_ident("weird table"), "\"weird table\"");
        assert_eq!(quote_ident("col\"quote"), "\"col\"\"quote\"");
        assert_eq!(quote_ident(""), "\"\"");
    }

    #[test]
    fn quote_ident_keeps_hostile_input_inert() {
        let hostile = "users\"; DROP TABLE users; --";
        let quoted = quote_ident(hostile);
        assert_eq!(quoted, "\"users\"\"; DROP TABLE users; --\"");
        assert!(quoted.starts_with('"'));
        assert!(quoted.ends_with('"'));
        // Unwrapping the outer quotes and undoing the doubling yields the
        // original name: the hostile text never escaped its identifier role.
        let round_trip = quoted
            .strip_prefix('"')
            .and_then(|inner| inner.strip_suffix('"'))
            .map(|inner| inner.replace("\"\"", "\""));
        assert_eq!(round_trip.as_deref(), Some(hostile));
    }

    #[test]
    fn table_id_quotes_both_parts() {
        let id = TableId::new("public", "users");
        assert_eq!(id.quoted(), "\"public\".\"users\"");
    }

    #[test]
    fn table_id_display_is_schema_dot_name() {
        assert_eq!(TableId::new("public", "users").to_string(), "public.users");
    }

    #[test]
    fn graph_resolves_known_table_and_rejects_unknown() {
        let mut graph = SchemaGraph::new();
        graph.insert_table(table("public", "users", &["id"], &["id"]));
        assert!(graph.table("users").is_some());
        assert!(graph.table("nope").is_none());
    }

    #[test]
    fn graph_is_deterministic_across_schemas() {
        let mut graph = SchemaGraph::new();
        graph.insert_table(table("b_schema", "users", &["id"], &["id"]));
        graph.insert_table(table("a_schema", "users", &["id"], &["id"]));
        let first = graph.table("users").map(|t| t.id().schema().to_owned());
        let second = graph.table("users").map(|t| t.id().schema().to_owned());
        assert_eq!(first.as_deref(), Some("a_schema"));
        assert_eq!(first, second);
    }

    #[test]
    fn table_column_lookup_is_exact() {
        let info = table("public", "users", &["id", "email"], &["id"]);
        assert!(info.column("email").is_some());
        assert!(info.column("nope").is_none());
    }

    #[test]
    fn column_exposes_catalog_metadata() {
        let info = ColumnInfo::new(
            "email",
            "character varying(255)",
            "varchar",
            false,
            Some("'x'::text".to_owned()),
            true,
            Some(255_i32),
        );
        assert_eq!(info.name(), "email");
        assert_eq!(info.data_type(), "character varying(255)");
        assert_eq!(info.udt_name(), "varchar");
        assert!(!info.is_nullable());
        assert_eq!(info.column_default(), Some("'x'::text"));
        assert!(info.is_primary_key());
        assert_eq!(info.max_length(), Some(255_i32));
        assert_eq!(info.quoted_name(), "\"email\"");
    }

    #[test]
    fn composite_primary_key_keeps_ordinal_order() {
        let info = table(
            "public",
            "orders",
            &["org_id", "order_no"],
            &["org_id", "order_no"],
        );
        assert_eq!(
            info.primary_key(),
            &["org_id".to_owned(), "order_no".to_owned()]
        );
    }

    #[test]
    fn display_column_prefers_well_known_names() {
        let info = table(
            "public",
            "users",
            &["id", "email", "name", "title", "slug"],
            &["id"],
        );
        assert_eq!(info.display_column().map(ColumnInfo::name), Some("name"));

        let without_name = table(
            "public",
            "users",
            &["id", "email", "title", "slug"],
            &["id"],
        );
        assert_eq!(
            without_name.display_column().map(ColumnInfo::name),
            Some("title")
        );
    }

    #[test]
    fn display_column_falls_back_to_primary_key_then_first_column() {
        let with_pk = table("public", "orders", &["order_no", "total"], &["order_no"]);
        assert_eq!(
            with_pk.display_column().map(ColumnInfo::name),
            Some("order_no")
        );

        let view = TableInfo::new(
            TableId::new("public", "recent_orders"),
            RelationKind::View,
            vec![column("created_at"), column("total")],
            Vec::new(),
            Vec::new(),
            None,
        );
        assert_eq!(
            view.display_column().map(ColumnInfo::name),
            Some("created_at")
        );
    }

    #[test]
    fn enum_variants_keep_catalog_order() {
        let mut graph = SchemaGraph::new();
        graph.insert_enum(
            "order_status",
            vec![
                "pending".to_owned(),
                "paid".to_owned(),
                "shipped".to_owned(),
            ],
        );
        assert_eq!(
            graph.enum_variants("order_status"),
            Some(
                [
                    "pending".to_owned(),
                    "paid".to_owned(),
                    "shipped".to_owned()
                ]
                .as_slice()
            )
        );
        assert!(graph.enum_variants("nope").is_none());
    }
}
