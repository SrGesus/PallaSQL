//! Select operator for filtering rows based on predicates.

use std::ptr::NonNull;

use crate::algebra::Op;
use crate::parser::expr::Expression;

/// Selection operator that filters tuples based on a predicate.
#[derive(Debug)]
pub struct Select {
    /// Reference to parent operator
    pub parent: Option<NonNull<Op>>,
    /// Child operator providing tuples
    pub child: Option<Box<Op>>,
    // filter predicate (the entire WHERE condition)
    pub predicate: Expression,
}

impl Select {
    /// Creates a new Select operator with the specified child.
    pub fn new(child: Box<Op>, predicate: Expression) -> Self {
        Self {
            parent: None,
            child: Some(child),
            predicate,
        }
    }
}

impl Into<Box<Op>> for Select {
    fn into(self) -> Box<Op> {
        Op::Select(self).boxed()
    }
}
