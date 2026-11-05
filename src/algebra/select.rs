//! Select operator for filtering rows based on predicates.

use std::error::Error;
use std::ptr::NonNull;

use crate::algebra::Op;
use crate::algebra::iu::IURef;
use crate::codegen::Codegen;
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

impl From<Select> for Box<Op> {
    fn from(value: Select) -> Self {
        Op::Select(value).boxed()
    }
}

impl Select {
    pub fn prepare(&mut self, op: NonNull<Op>, required_ius: &Vec<IURef>) -> Result<(), Box<dyn Error>> {
        let child = self.child.as_mut().unwrap();

        child.set_parent(op);

        // TODO required_ius are required_ius + ius in select expression

        child.prepare(required_ius)?;
        Ok(())
    }

    fn produce(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        todo!()
    }

    fn consume(&self, codegen: &mut Codegen, caller: &Box<Op>) -> Result<(), Box<dyn Error>> {
        todo!()
    }
}
