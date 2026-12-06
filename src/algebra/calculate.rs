//! Calculate operator for evaluating an expression

use std::error::Error;
use std::hash::Hash;
use std::ptr::NonNull;

use crate::algebra::iu::IURef;
use crate::algebra::select::Select;
use crate::algebra::{Op, OptimizerPass};
use crate::codegen::Codegen;
use crate::parser::expr::Expression;

/// Calculate operator that evaluates an expression
#[derive(Debug, PartialEq)]
pub struct Calculate {
    /// Reference to parent operator
    pub parent: Option<NonNull<Op>>,
    /// Pointer to self operator
    pub this: Option<NonNull<Op>>,
    /// Child operator providing tuples
    pub child: Option<Box<Op>>,
    /// expression to be calculated
    pub expr: Expression,
    /// IURef of this expression
    pub iuref: IURef,
    /// child iurefs + iuref
    pub iurefs: Vec<IURef>,
}

impl Hash for Calculate {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.child.hash(state);
        self.expr.hash(state);
    }
}

impl Calculate {
    /// Creates a new Select operator with the specified child.
    pub fn new(child: Box<Op>, expr: Expression, iuref: IURef) -> Self {
        Self {
            parent: None,
            this: None,
            iurefs: child
                .ius()
                .iter()
                .chain(std::iter::once(&iuref))
                .cloned()
                .collect(),
            child: Some(child),
            expr,
            iuref,
        }
    }
}

impl From<Calculate> for Box<Op> {
    fn from(value: Calculate) -> Self {
        Op::Calculate(value).boxed()
    }
}

impl Calculate {
    pub fn prepare<'a>(
        &'a mut self,
        op: NonNull<Op>,
        required_ius: impl Iterator<Item = &'a IURef> + Clone,
    ) -> Result<(), Box<dyn Error>> {
        let child = self.child.as_mut().unwrap();

        child.set_parent(op);
        self.this = Some(op);

        self.expr.prepare()?;

        // required_ius are required_ius + ius in select predicate
        let mut req = self.expr.required_ius();
        req.extend(required_ius);

        child.prepare(req.into_iter())?;
        Ok(())
    }

    pub fn produce(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        self.child.as_ref().unwrap().produce(codegen)
    }

    pub fn consume(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        codegen.main.push(format!("let {} = ", self.iuref.as_var()));

        if self.expr.temporary() {
            codegen.main.push("*".to_string());
            codegen.mat_iurefs.push(self.iuref.clone());
        }

        self.expr.produce(codegen)?;

        codegen.main.push(";\n".to_string());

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
        // If predicate uses calculated expression, it cannot be pushed down
        if predicate.required_ius().contains(&&self.iuref) {
            Some(predicate)
        } else {
            // If predicate fails to be pushed down, create a select below
            if let Some(predicate) = self.child.as_mut().unwrap().push_predicate(predicate) {
                self.child = Some(Select::new(self.child.take().unwrap(), predicate).into());
            }
            None
        }
    }
}
