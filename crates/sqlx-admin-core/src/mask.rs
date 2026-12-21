//! Column masking at render time (SEC-04).
//!
//! One helper runs on decoded cells before any view model sees them, so a
//! masked value never reaches a template, a lookup label or a form control.

use crate::{introspect::TableInfo, query::Cell};

/// The placeholder rendered instead of a masked value.
pub const MASK: &str = "********";

/// Replaces every masked column of `table` with [`MASK`].
pub fn mask_cells(table: &TableInfo, cells: &mut [Cell], masked: &[(String, String)]) {
    for (index, column) in table.columns().iter().enumerate() {
        let is_masked = masked.iter().any(|(table_name, column_name)| {
            table_name == table.id().name() && column_name == column.name()
        });
        if !is_masked {
            continue;
        }
        if let Some(cell) = cells.get_mut(index) {
            *cell = Cell::Text(MASK.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MASK, mask_cells};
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
    fn only_the_masked_column_is_replaced() {
        let mut cells = vec![Cell::Int(1), Cell::Text("sentinel".to_owned())];
        mask_cells(
            &table(),
            &mut cells,
            &[("users".to_owned(), "secret".to_owned())],
        );
        assert_eq!(cells, [Cell::Int(1), Cell::Text(MASK.to_owned())]);
    }

    #[test]
    fn another_table_is_not_masked() {
        let mut cells = vec![Cell::Int(1), Cell::Text("sentinel".to_owned())];
        mask_cells(
            &table(),
            &mut cells,
            &[("other".to_owned(), "secret".to_owned())],
        );
        assert_eq!(cells.get(1), Some(&Cell::Text("sentinel".to_owned())));
    }
}
