//! Relational algebra operators for query execution.
//!
//! This module implements the core relational algebra operators used to build
//! and execute query plans.

pub mod iu;
pub mod join;
pub mod print;
pub mod scan;
pub mod select;

use enum_dispatch::enum_dispatch;

use std::{cell::RefCell, collections::HashSet, rc::Weak};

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
#[enum_dispatch]
pub enum Op {
    /// Join operator for combining data from two inputs
    Join(Join),
    /// Print operator for outputting query results
    Print(Print),
    /// Select operator for filtering rows
    Select(Select),
    /// TableScan operator for reading base table data
    TableScan(TableScan),
}

impl Op {
    pub fn set_parent(&mut self, parent: RefCell<Weak<Op>>) {
        match self {
            Op::Join(join) => join.parent = parent,
            Op::Print(print) => print.parent = parent,
            Op::Select(select) => select.parent = parent,
            Op::TableScan(table_scan) => table_scan.parent = parent,
        }
    }
}

/// Core trait for all relational algebra operators.
#[enum_dispatch(Op)]
pub trait Operator: std::fmt::Debug {
    /// Returns all IUs of this operator and its child operators.
    fn ius(&self) -> HashSet<IURef>;
}

/// Returns the structure of an operator tree, e.g., `Print(Join(Select(TableScan), TableScan))`, for tests.
#[cfg(test)]
pub(crate) fn shape(op: &Op) -> String {
    match op {
        Op::Join(j) => format!(
            "Join({}, {})",
            shape(&j.left_child.borrow()),
            shape(&j.right_child.borrow())
        ),
        Op::Print(p) => format!("Print({})", shape(&p.child.borrow())),
        Op::Select(s) => format!("Select({})", shape(&s.child.borrow())),
        Op::TableScan(_) => "TableScan".to_string(),
    }
}
