//! TableScan operator for reading base table data.

use std::ptr::NonNull;
use std::rc::Rc;

use crate::algebra::Op;
use crate::algebra::iu::{IU, IURef};
use crate::db::Table;

/// Table scan operator that reads data from base tables.
///
/// As a leaf operator, TableScan has no children and serves as the starting
/// point for data flow in query execution. It accesses the underlying table
/// storage and produces tuples that flow up through the operator tree.
#[derive(Debug)]
pub struct TableScan {
    /// Reference to parent operator
    pub parent: Option<NonNull<Op>>,
    // Name of the table to be scanned
    pub table: String,
    // Table columns as IURefs
    pub iurefs: Vec<IURef>,
}

impl TableScan {
    /// Creates a new TableScan operator.
    pub fn new(table: &Table) -> Self {
        Self {
            parent: None,
            table: table.id.to_string(),
            iurefs: table
                .cols
                .iter()
                .map(|c| {
                    IURef(Rc::new(IU {
                        name: format!("{}.{}", table.id, c.id()),
                        r#type: c.r#type(),
                    }))
                })
                .collect(),
        }
    }
}

impl Into<Box<Op>> for TableScan {
    fn into(self) -> Box<Op> {
        Op::TableScan(self).boxed()
    }
}
