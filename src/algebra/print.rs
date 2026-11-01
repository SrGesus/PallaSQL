//! Print operator for outputting query results.

use std::ptr::NonNull;

use crate::algebra::Op;
use crate::algebra::iu::IURef;

/// Print operator that outputs query results.
///
/// Serves as the root operator in our query tree, receiving the final result
/// tuples and formatting them for display.
#[derive(Debug)]
pub struct Print {
    /// Reference to parent operator
    pub parent: Option<NonNull<Op>>,
    /// Owned child operator providing tuples
    pub child: Box<Op>,
    // TODO: More fields, e.g., for IURefs of output columns
    pub names: Vec<String>,
    pub iurefs: Vec<IURef>,
}

impl Print {
    /// Creates a new Print operator with the specified child.
    pub fn new(child: Box<Op>) -> Self {
        Self {
            parent: None,
            child: child,
            names: todo!(),
            iurefs: todo!(),
        }
    }
}

impl Into<Box<Op>> for Print {
    fn into(self) -> Box<Op> {
        Op::Print(self).boxed()
    }
}
