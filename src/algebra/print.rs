//! Print operator for outputting query results.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::{Rc, Weak};

use crate::algebra::iu::IURef;
use crate::algebra::{Op, Operator};

/// Print operator that outputs query results.
///
/// Serves as the root operator in our query tree, receiving the final result
/// tuples and formatting them for display.
#[derive(Debug)]
pub struct Print {
    /// Reference to parent operator (itself for root nodes)
    pub parent: RefCell<Weak<Op>>,
    /// Child operator providing tuples
    pub child: RefCell<Rc<Op>>,
    // TODO: More fields, e.g., for IURefs of output columns
}

impl Print {
    /// Creates a new Print operator with the specified child.
    pub fn new(child: Rc<Op>) -> Self {
        Self {
            parent: RefCell::new(Weak::new()),
            child: RefCell::new(child),
        }
    }
}

impl Operator for Print {
    fn ius(&self) -> HashSet<IURef> {
        todo!()
    }
}
