//! PostgreSQL schema introspection: catalog queries and the immutable
//! [`SchemaGraph`] allowlist.

pub mod catalog;
pub mod refresh;
mod schema_graph;

pub use schema_graph::{
    ColumnInfo, ForeignKey, RelationKind, SchemaGraph, TableId, TableInfo, quote_ident,
};
