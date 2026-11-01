//! Relational algebra operators for query execution.
//!
//! This module implements the core relational algebra operators used to build
//! and execute query plans.

pub mod iu;
pub mod join;
pub mod print;
pub mod scan;
pub mod select;

use std::ptr::NonNull;

pub mod prelude {
    pub use crate::algebra::iu::IURef;
    pub use crate::algebra::join::Join;
    pub use crate::algebra::print::Print;
    pub use crate::algebra::scan::TableScan;
    pub use crate::algebra::select::Select;
}

use prelude::*;

/// Enumeration of all relational algebra operators.
#[derive(Debug)]
pub enum Op {
    /// Join operator for combining data from two inputs
    Join(Join),
    /// Print operator for outputting query results
    Print(Print),
    /// Select operator for filtering rows
    Select(Select),
    /// TableScan operator for reading base table data
    TableScan(TableScan),
    /// Default value to make manipulating tree easier
    Null,
}

impl Op {
    pub fn boxed(self) -> Box<Self> {
        let mut op = Box::new(self);
        op.update_children();
        op
    }

    pub fn set_parent(&mut self, parent: NonNull<Op>) {
        match self {
            Op::Join(join) => join.parent = Some(parent),
            Op::Print(print) => print.parent = Some(parent),
            Op::Select(select) => select.parent = Some(parent),
            Op::TableScan(table_scan) => table_scan.parent = Some(parent),
            Op::Null => panic!("Null Operator observed"),
        }
    }

    pub fn update_children(self: &mut Box<Self>) {
        // Pointer to boxed self
        let parent = NonNull::from_mut(Box::as_mut(self));

        match self.as_mut() {
            Op::Join(join) => {
                join.left_child.as_mut().unwrap().set_parent(parent);
                join.right_child.as_mut().unwrap().set_parent(parent);
            }
            Op::Print(print) => print.child.as_mut().unwrap().set_parent(parent),
            Op::Select(select) => select.child.as_mut().unwrap().set_parent(parent),
            Op::TableScan(_) => (),
            Op::Null => panic!("Null Operator observed"),
        }
    }

    pub fn ius(&self) -> &Vec<IURef> {
        match self {
            Op::Join(join) => &join.iurefs,
            Op::Print(print) => &print.iurefs,
            Op::Select(select) => select.child.as_ref().unwrap().ius(),
            Op::TableScan(table_scan) => &table_scan.iurefs,
            Op::Null => panic!("Null Operator observed"),
        }
    }
}

impl Default for Op {
    fn default() -> Self {
        Op::Null
    }
}

/// Returns the structure of an operator tree, e.g., `Print(Join(Select(TableScan), TableScan))`, for tests.
#[cfg(test)]
pub(crate) fn shape(op: &Op) -> String {
    match op {
        Op::Join(j) => format!(
            "Join({}, {})",
            shape(&j.left_child.as_ref().unwrap()),
            shape(&j.right_child.as_ref().unwrap())
        ),
        Op::Print(p) => format!("Print({})", shape(&p.child.as_ref().unwrap())),
        Op::Select(s) => format!("Select({})", shape(&s.child.as_ref().unwrap())),
        Op::TableScan(_) => "TableScan".to_string(),
        Op::Null => panic!("Null Operator observed"),
    }
}
