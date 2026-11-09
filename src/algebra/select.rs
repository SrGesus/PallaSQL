//! Select operator for filtering rows based on predicates.

use std::error::Error;
use std::ptr::NonNull;

use crate::algebra::{Op, OptimizerPass};
use crate::algebra::iu::IURef;
use crate::codegen::Codegen;
use crate::parser::expr::Expression;

/// Selection operator that filters tuples based on a predicate.
#[derive(Debug, PartialEq)]
pub struct Select {
    /// Reference to parent operator
    pub parent: Option<NonNull<Op>>,
    /// Pointer to self operator
    pub this: Option<NonNull<Op>>,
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
            this: None,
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
    pub fn prepare<'a>(
        &'a mut self,
        op: NonNull<Op>,
        required_ius: impl Iterator<Item = &'a IURef> + Clone,
    ) -> Result<(), Box<dyn Error>> {
        let child = self.child.as_mut().unwrap();

        child.set_parent(op);
        self.this = Some(op);

        // required_ius are required_ius + ius in select predicate
        let mut req = self.predicate.required_ius();
        req.extend(required_ius);

        child.prepare(req.into_iter())?;
        Ok(())
    }

    pub fn produce(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        self.child.as_ref().unwrap().produce(codegen)
    }

    pub fn consume(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        codegen.frags.push(format!("if (*"));

        self.predicate.produce(codegen)?;

        codegen.frags.push(").into() {".to_string());

        unsafe {
            self.parent
                .unwrap()
                .as_ref()
                .consume(codegen, self.this.unwrap())
        }?;

        codegen.frags.push("}".to_string());

        Ok(())
    }

    fn optimize(&self, op: &Box<Op>, pass: OptimizerPass) -> Box<Op> {
        todo!()
    }
}
