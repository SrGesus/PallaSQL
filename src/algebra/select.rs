//! Select operator for filtering rows based on predicates.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::{Rc, Weak};

use crate::algebra::{Op, Operator};
use crate::algebra::iu::IURef;

/// Selection operator that filters tuples based on a predicate.
#[derive(Debug)]
pub struct Select {
    /// Reference to parent operator
    pub parent: RefCell<Weak<Op>>,
    /// Child operator providing tuples
    pub child: RefCell<Rc<Op>>,
    // TODO: More fields, e.g., filter predicates (the WHERE condition)
}

impl Select {
    /// Creates a new Select operator with the specified child.
    pub fn new(child: Rc<Op>) -> Self {
        Self {
            parent: RefCell::new(Weak::new()),
            child: RefCell::new(child),
        }
    }
}

impl Operator for Select {
    fn ius(&self) -> HashSet<IURef> {
        todo!()
    }
}
