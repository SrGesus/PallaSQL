//! Select operator for filtering rows based on predicates.

use std::error::Error;
use std::hash::Hash;
use std::ptr::NonNull;

use crate::algebra::iu::IURef;
use crate::algebra::{Op, OptimizerPass};
use crate::codegen::Codegen;
use crate::parser::expr::Expression;

/// Selection operator that filters tuples based on a predicate.
#[derive(Debug, PartialEq)]
pub struct Limit {
    /// Reference to parent operator
    pub parent: Option<NonNull<Op>>,
    /// Pointer to self operator
    pub this: Option<NonNull<Op>>,
    /// Child operator providing tuples
    pub child: Option<Box<Op>>,
    /// How many rows to take
    pub limit: u64,
}

impl Hash for Limit {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.child.hash(state);
        self.limit.hash(state);
    }
}

impl Limit {
    /// Creates a new Select operator with the specified child.
    pub fn new(child: Box<Op>, limit: u64) -> Self {
        Self {
            parent: None,
            this: None,
            child: Some(child),
            limit,
        }
    }
}

impl From<Limit> for Box<Op> {
    fn from(value: Limit) -> Self {
        Op::Limit(value).boxed()
    }
}

impl Limit {
    pub fn prepare<'a>(
        &'a mut self,
        op: NonNull<Op>,
        required_ius: impl Iterator<Item = &'a IURef> + Clone,
    ) -> Result<(), Box<dyn Error>> {
        let child = self.child.as_mut().unwrap();

        child.set_parent(op);
        self.this = Some(op);

        child.prepare(required_ius)?;
        Ok(())
    }

    pub fn produce(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        self.child.as_ref().unwrap().produce(codegen)?;
        codegen.main.push(format!(".take_any({})", self.limit));
        Ok(())
    }

    pub fn consume(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        unsafe {
            self.parent
                .unwrap()
                .as_ref()
                .consume(codegen, self.this.unwrap())
        }?;

        Ok(())
    }

    pub fn optimize(&mut self, pass: OptimizerPass) -> Option<Box<Op>> {
        match pass {
            OptimizerPass::PredicatePushdown => {
                self.child = Some(self.child.take().unwrap().optimize(pass));

                None
            }
        }
    }

    pub fn push_predicate(&mut self, predicate: Expression) -> Option<Expression> {
        // If it fails do nothing, no benefit placing select above another select
        self.child.as_mut().unwrap().push_predicate(predicate)
    }
}
