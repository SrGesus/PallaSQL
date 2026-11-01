//! Print operator for outputting query results.

use std::ptr::NonNull;

use crate::algebra::Op;
use crate::algebra::iu::IURef;
use crate::semana::scope::IUMap;

/// Print operator that outputs query results.
///
/// Serves as the root operator in our query tree, receiving the final result
/// tuples and formatting them for display.
#[derive(Debug)]
pub struct Print {
    /// Reference to parent operator
    pub parent: Option<NonNull<Op>>,
    /// Owned child operator providing tuples
    pub child: Option<Box<Op>>,
    // Final names of the columns to be printed, duplicates is fine here
    pub names: Vec<String>,
    // Their iurefs
    pub iurefs: Vec<IURef>,
}

impl Print {
    /// Creates a new Print operator with the specified child.
    pub fn new(child: Box<Op>, targets: Vec<IUMap>) -> Self {
        let (names, iurefs) = targets.into_iter().map(|i| (i.alias, i.iu)).unzip();
        Self {
            parent: None,
            child: Some(child),
            names,
            iurefs,
        }
    }
}

impl Into<Box<Op>> for Print {
    fn into(self) -> Box<Op> {
        Op::Print(self).boxed()
    }
}
