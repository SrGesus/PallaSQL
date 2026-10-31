//! Join operator for combining data from two input streams.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::{Rc, Weak};

use crate::algebra::iu::IURef;
use crate::algebra::{Op, Operator};

/// Join operator that combines tuples from two child operators.
#[derive(Debug)]
pub struct Join {
    /// Reference to parent operator
    pub parent: RefCell<Weak<Op>>,
    /// Left child operator (build side for hash joins)
    pub left_child: RefCell<Rc<Op>>,
    /// Right child operator (probe side for hash joins)
    pub right_child: RefCell<Rc<Op>>,
    // TODO: More fields, e.g., for join condition or join type (cross product vs inner join)
}

impl Join {
    /// Creates a new Join operator with the specified children.
    pub fn new(left_child: Rc<Op>, right_child: Rc<Op>) -> Self {
        Self {
            parent: RefCell::new(Weak::new()),
            left_child: RefCell::new(left_child),
            right_child: RefCell::new(right_child),
        }
    }
}

impl Operator for Join {
    fn ius(&self) -> HashSet<IURef> {
        todo!()
    }
}
