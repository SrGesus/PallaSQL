//! Relational algebra operators for query execution.
//!
//! This module implements the core relational algebra operators used to build
//! and execute query plans.

pub mod calculate;
pub mod iu;
pub mod join;
pub mod limit;
pub mod print;
pub mod scan;
pub mod select;
pub mod sort;
pub mod to_expr;

use std::{error::Error, ptr::NonNull};

pub mod prelude {
    pub use crate::algebra::{
        calculate::Calculate, iu::IURef, join::Join, limit::Limit, print::Print, scan::TableScan,
        select::Select, to_expr::ToExpr,
    };
}

use crate::{algebra::sort::Sort, codegen::Codegen, parser::expr::Expression};
use pallasql_core::debug_unreachable;
use prelude::*;

/// Enumeration of all relational algebra operators.
#[derive(Debug, PartialEq, Hash)]
pub enum Op {
    /// Join operator for combining data from two inputs
    Join(Join),
    /// Print operator for outputting query results
    Print(Print),
    /// Select operator for filtering rows
    Select(Select),
    /// TableScan operator for reading base table data
    TableScan(TableScan),
    /// Calculate operator that evaluates an expression
    Calculate(Calculate),
    /// Operator that evaluates child into a single expression
    ToExpr(ToExpr),
    /// Operator that sorts child
    Sort(Sort),
    /// Operator that takes N tuples from child
    Limit(Limit),
}

#[derive(PartialEq, Clone)]
pub enum OptimizerPass {
    PredicatePushdown,
}

impl Op {
    pub fn boxed(self) -> Box<Self> {
        // let mut op = Box::new(self);
        // op.update_children();
        // op
        Box::new(self)
    }

    pub fn set_parent(&mut self, parent: NonNull<Op>) {
        match self {
            Op::Join(join) => join.parent = Some(parent),
            Op::Print(print) => print.parent = Some(parent),
            Op::Select(select) => select.parent = Some(parent),
            Op::TableScan(table_scan) => table_scan.parent = Some(parent),
            Op::Calculate(calculate) => calculate.parent = Some(parent),
            Op::Sort(sort) => sort.parent = Some(parent),
            Op::Limit(limit) => limit.parent = Some(parent),
            Op::ToExpr(_) => unreachable!(),
        }
    }

    pub fn as_non_null(self: &mut Box<Self>) -> NonNull<Op> {
        NonNull::from_mut(Box::as_mut(self))
    }

    pub fn update_children(self: &mut Box<Self>) {
        // Pointer to boxed self
        let parent = NonNull::from_mut(Box::as_mut(self));

        match self.as_mut() {
            Op::Join(join) => {
                join.left_child.as_mut().unwrap().set_parent(parent);
                join.right_child.as_mut().unwrap().set_parent(parent);
            }
            Op::Print(print) => print.child.as_mut().unwrap().set_parent(parent),
            Op::Select(select) => select.child.as_mut().unwrap().set_parent(parent),
            Op::TableScan(_) => (),
            Op::Calculate(calculate) => calculate.child.as_mut().unwrap().set_parent(parent),
            Op::Limit(limit) => limit.child.as_mut().unwrap().set_parent(parent),
            Op::ToExpr(to_expr) => to_expr.child.as_mut().unwrap().set_parent(parent),
            Op::Sort(sort) => sort.child.as_mut().unwrap().set_parent(parent),
        }
    }

    pub fn ius(&self) -> &[IURef] {
        match self {
            Op::Join(join) => &join.iurefs,
            Op::Print(print) => &print.iurefs,
            Op::Select(select) => select.child.as_ref().unwrap().ius(),
            Op::TableScan(table_scan) => &table_scan.iurefs,
            Op::Calculate(calculate) => &calculate.iurefs,
            Op::Sort(sort) => sort.child.as_ref().unwrap().ius(),
            Op::Limit(limit) => limit.child.as_ref().unwrap().ius(),
            Op::ToExpr(_) => &[],
        }
    }

    /// Prepares the operator for execution. `op` is the operator itself.
    pub fn prepare<'a>(
        self: &'a mut Box<Self>,
        required_ius: impl Iterator<Item = &'a IURef> + Clone,
    ) -> Result<(), Box<dyn Error>> {
        let self_ptr = self.as_non_null();
        match &mut **self {
            Op::Join(op) => op.prepare(self_ptr, required_ius),
            Op::Print(op) => op.prepare(self_ptr, required_ius),
            Op::Select(op) => op.prepare(self_ptr, required_ius),
            Op::TableScan(op) => op.prepare(self_ptr, required_ius),
            Op::Calculate(op) => op.prepare(self_ptr, required_ius),
            Op::Sort(op) => op.prepare(self_ptr, required_ius),
            Op::Limit(op) => op.prepare(self_ptr, required_ius),
            Op::ToExpr(to_expr) => to_expr.prepare(self_ptr, required_ius),
        }
    }

    /// Generates code to produce tuples.
    pub fn produce(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        match self {
            Op::Join(op) => op.produce(codegen),
            Op::Print(op) => op.produce(codegen),
            Op::Select(op) => op.produce(codegen),
            Op::TableScan(op) => op.produce(codegen),
            Op::Calculate(op) => op.produce(codegen),
            Op::Sort(op) => op.produce(codegen),
            Op::Limit(op) => op.produce(codegen),
            Op::ToExpr(op) => op.produce(codegen),
        }
    }

    /// Generates code to consume tuples from a child operator.
    /// Producer is to be used for pointer equality, transforming it into a &mut is UB
    pub fn consume(
        &self,
        codegen: &mut Codegen,
        producer: NonNull<Op>,
    ) -> Result<(), Box<dyn Error>> {
        match self {
            Op::Join(op) => op.consume(codegen, producer),
            Op::Print(op) => op.consume(codegen),
            Op::Select(op) => op.consume(codegen),
            Op::TableScan(_) => debug_unreachable!(),
            Op::Calculate(op) => op.consume(codegen),
            Op::Sort(op) => op.consume(codegen),
            Op::Limit(op) => op.consume(codegen),
            Op::ToExpr(op) => op.consume(codegen),
        }
    }

    /// Optimizes this operator and its child operators. `op` is the operator itself.
    ///
    /// Returns the root of the optimized subtree, which replaces `op` in its parent, e.g., the child of a select that
    /// was pushed down. Optimization runs before `prepare()`, so parent references are not set yet, and `prepare()`
    /// computes the required IUs on the optimized tree.
    pub fn optimize(mut self: Box<Self>, pass: OptimizerPass) -> Box<Op> {
        // Safety, make sure that functions don't actually *use* the Box<Self>
        match &mut *self {
            Op::Join(join) => join.optimize(pass),
            Op::Print(print) => print.optimize(pass),
            Op::Select(select) => select.optimize(pass),
            Op::TableScan(table_scan) => table_scan.optimize(pass),
            Op::Calculate(calculate) => calculate.optimize(pass),
            Op::Sort(sort) => sort.optimize(pass),
            Op::Limit(limit) => limit.optimize(pass),
            Op::ToExpr(to_expr) => to_expr.optimize(pass),
        }
        .unwrap_or(self)
    }

    /// Attempts to push given predicate down to self, if fails returns expression
    pub fn push_predicate(&mut self, predicate: Expression) -> Option<Expression> {
        match self {
            Op::Print(_) => unreachable!(),
            Op::Join(join) => join.push_predicate(predicate),
            Op::Select(select) => select.push_predicate(predicate),
            Op::TableScan(_) => Some(predicate),
            Op::Calculate(calculate) => calculate.push_predicate(predicate),
            Op::Sort(sort) => sort.push_predicate(predicate),
            Op::Limit(limit) => limit.push_predicate(predicate),
            Op::ToExpr(_) => unreachable!(),
        }
    }
}

/// Returns the structure of an operator tree, e.g., `Print(Join(Select(TableScan), TableScan))`, for tests.
pub fn shape(op: &Op) -> String {
    match op {
        Op::Join(j) => format!(
            "Join({}, {})",
            shape(&j.left_child.as_ref().unwrap()),
            shape(&j.right_child.as_ref().unwrap())
        ),
        Op::Print(p) => format!("Print({})", shape(&p.child.as_ref().unwrap())),
        Op::Select(s) => format!("Select({})", shape(&s.child.as_ref().unwrap())),
        Op::TableScan(_) => "TableScan".to_string(),
        Op::Calculate(c) => format!("Calculate({})", shape(&c.child.as_ref().unwrap())),
        Op::Sort(c) => format!("Sort({})", shape(&c.child.as_ref().unwrap())),
        Op::Limit(c) => format!("Limit({})", shape(&c.child.as_ref().unwrap())),
        Op::ToExpr(e) => format!("ToExpr({})", shape(&e.child.as_ref().unwrap())),
    }
}
