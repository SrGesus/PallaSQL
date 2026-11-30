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
pub struct Select {
    /// Reference to parent operator
    pub parent: Option<NonNull<Op>>,
    /// Pointer to self operator
    pub this: Option<NonNull<Op>>,
    /// Child operator providing tuples
    pub child: Option<Box<Op>>,
    // filter predicate (the entire WHERE condition)
    pub predicate: Option<Expression>,
}

impl Hash for Select {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.child.hash(state);
        self.predicate.hash(state);
    }
}

impl Select {
    /// Creates a new Select operator with the specified child.
    pub fn new(child: Box<Op>, predicate: Expression) -> Self {
        Self {
            parent: None,
            this: None,
            child: Some(child),
            predicate: Some(predicate),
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

        self.predicate.as_mut().unwrap().prepare()?;

        // required_ius are required_ius + ius in select predicate
        let mut req = self.predicate.as_ref().unwrap().required_ius();
        req.extend(required_ius);

        child.prepare(req.into_iter())?;
        Ok(())
    }

    pub fn produce(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        self.child.as_ref().unwrap().produce(codegen)?;
        Ok(())
    }

    pub fn consume(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        codegen.main.push("if !(*".to_string());

        self.predicate.as_ref().unwrap().produce(codegen)?;

        codegen.main.push(").value { return None; }\n".to_string());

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
                self.predicate = self
                    .child
                    .as_mut()
                    .unwrap()
                    .push_predicate(self.predicate.take().unwrap());

                self.child = Some(self.child.take().unwrap().optimize(pass));

                if self.predicate.is_some() {
                    None
                } else {
                    // Select Predicate expression has been pushed down somewhere,
                    // we must return child
                    Some(self.child.take().unwrap())
                }
            }
        }
    }

    pub fn push_predicate(&mut self, predicate: Expression) -> Option<Expression> {
        // If it fails do nothing, no benefit placing select above another select
        self.child.as_mut().unwrap().push_predicate(predicate)
    }
}
