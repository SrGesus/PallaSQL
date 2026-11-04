//! Print operator for outputting query results.

use std::error::Error;
use std::ptr::NonNull;

use crate::algebra::Op;
use crate::algebra::iu::IURef;
use crate::codegen::Codegen;
use crate::semana::scope::IUMap;

/// Print operator that outputs query results.
///
/// Serves as the root operator in our query tree, receiving the final result
/// tuples and formatting them for display: the first line contains the names of
/// the output columns, followed by one line per tuple with the values separated
/// by `, `, e.g., `1, foo, 12.34`.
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

    fn prepare(&mut self, op: NonNull<Op>, required_ius: &Vec<IURef>) -> Result<(), Box<dyn Error>> {
        // todo: for each child call set_parent using op
        //       then prepare the children passing their own Box

        todo!()
    }

    fn produce(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        todo!()
    }

    fn consume(&self, codegen: &mut Codegen, caller: &Box<Op>) -> Result<(), Box<dyn Error>> {
        todo!()
    }

    fn parent(&self) -> &Box<Op> {
        todo!()
    }

    fn set_parent(&self, parent: &Box<Op>) {
        todo!()
    }

    fn child(&self, child: &Box<Op>) -> Box<Op> {
        todo!()
    }

    fn replace_child(&self, child: &Box<Op>, new: Box<Op>) {
        todo!()
    }
}

impl From<Print> for Box<Op> {
    fn from(value: Print) -> Self {
        Op::Print(value).boxed()
    }
}
