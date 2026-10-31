//! TableScan operator for reading base table data.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::{Rc, Weak};

use crate::algebra::iu::{IU, IURef};
use crate::algebra::{Op, Operator};
use crate::db::Table;

/// Table scan operator that reads data from base tables.
///
/// As a leaf operator, TableScan has no children and serves as the starting
/// point for data flow in query execution. It accesses the underlying table
/// storage and produces tuples that flow up through the operator tree.
#[derive(Debug)]
pub struct TableScan {
    /// Reference to parent operator
    pub parent: RefCell<Weak<Op>>,
    // TODO: More fields, e.g., for IURefs of columns to produce
    pub table: String,
    pub iurefs: Vec<IURef>,
}

impl TableScan {
    /// Creates a new TableScan operator.
    pub fn new(table: &Table) -> Self {
        Self {
            parent: RefCell::new(Weak::new()),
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

impl Operator for TableScan {
    fn ius(&self) -> &Vec<IURef> {
        &self.iurefs
    }
}
