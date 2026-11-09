//! Operator that evaluates child into a single expression

use std::error::Error;
use std::ptr::NonNull;

use crate::algebra::Op;
use crate::algebra::iu::IURef;
use crate::codegen::Codegen;
use crate::parser::expr::Expression;

/// Calculate operator that evaluates an expression
#[derive(Debug, PartialEq)]
pub struct ToExpr {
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

impl ToExpr {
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

// impl From<ToExpr> for Box<Op> {
//     fn from(value: ToExpr) -> Self {
//         Op::Calculate(value).boxed()
//     }
// }

impl ToExpr {
    pub fn prepare<'a>(
        &'a mut self,
        op: NonNull<Op>,
        required_ius: impl Iterator<Item = &'a IURef> + Clone,
    ) -> Result<(), Box<dyn Error>> {
        let child = self.child.as_mut().unwrap();

        child.set_parent(op);
        self.this = Some(op);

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
        codegen
            .frags
            .push(format!("let {} = ", self.iuref.as_var()));

        self.expr.produce(codegen)?;

        codegen.frags.push(";\n".to_string());

        unsafe {
            self.parent
                .unwrap()
                .as_ref()
                .consume(codegen, self.this.unwrap())
        }?;

        Ok(())
    }
}
