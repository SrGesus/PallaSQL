//! TableScan operator for reading base table data.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Weak;

use crate::algebra::{Op, Operator};
use crate::algebra::iu::IURef;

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
}

impl TableScan {
    /// Creates a new TableScan operator.
    pub fn new() -> Self {
        Self {
            parent: RefCell::new(Weak::new()),
        }
    }
}

impl Operator for TableScan {
    fn ius(&self) -> HashSet<IURef> {
        todo!()
    }
}
