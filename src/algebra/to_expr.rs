//! Operator that evaluates child into a single expression

use std::error::Error;
use std::ptr::NonNull;

use crate::algebra::{Op, OptimizerPass};
use crate::algebra::iu::IURef;
use crate::codegen::Codegen;

// Operator that evaluates child into a single expression
#[derive(Debug, PartialEq)]
pub struct ToExpr {
    /// Reference to parent operator
    pub parent: Option<NonNull<Op>>,
    /// Pointer to self operator
    pub this: Option<NonNull<Op>>,
    /// Child operator providing tuples
    pub child: Option<Box<Op>>,
    /// desired IURef
    pub iuref: IURef,
}

impl std::hash::Hash for ToExpr {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.child.hash(state);
    }
}

impl From<ToExpr> for Box<Op> {
    fn from(value: ToExpr) -> Self {
        Op::ToExpr(value).boxed()
    }
}

impl ToExpr {
    /// Creates a new Select operator with the specified child.
    pub fn new(child: Box<Op>, iuref: IURef) -> Self {
        Self {
            parent: None,
            this: None,
            child: Some(child),
            iuref,
        }
    }

    pub fn prepare<'a>(
        &'a mut self,
        op: NonNull<Op>,
        _: impl Iterator<Item = &'a IURef> + Clone,
    ) -> Result<(), Box<dyn Error>> {
        let child = self.child.as_mut().unwrap();

        child.set_parent(op);
        self.this = Some(op);

        child.prepare(std::iter::once(&self.iuref))?;
        Ok(())
    }

    pub fn produce(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        codegen.main.push("{\nlet results = ".to_string());
        self.child.as_ref().unwrap().produce(codegen)?;
        codegen.main.push(
            ".take_any(2).collect::<Vec<_>>();
            &match results.as_slice() {
                [value] => value.clone(),
                _ => panic!(\"More than one row returned by a subquery used as an expression\"),
            }}"
            .to_string(),
        );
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

    pub fn consume(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        codegen.main.push(self.iuref.as_var());

        // ToExpr shouldn't have a parent

        Ok(())
    }
}
