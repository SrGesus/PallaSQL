//! Select operator for filtering rows based on predicates.

use std::error::Error;
use std::hash::Hash;
use std::ptr::NonNull;

use crate::algebra::iu::IURef;
use crate::algebra::{Op, OptimizerPass};
use crate::codegen::Codegen;
use crate::parser::ast::Order;
use crate::parser::expr::Expression;

/// Selection operator that filters tuples based on a predicate.
#[derive(Debug, PartialEq)]
pub struct Sort {
    /// Reference to parent operator
    pub parent: Option<NonNull<Op>>,
    /// Pointer to self operator
    pub this: Option<NonNull<Op>>,
    /// Child operator providing tuples
    pub child: Option<Box<Op>>,
    /// Order
    pub order: Vec<(IURef, Order)>,
    /// Ius Required by parent
    pub iurefs: Vec<IURef>,
    /// Sorting strategy
    sort: SortingStrategy,
}

#[derive(Debug, PartialEq)]
enum SortingStrategy {
    /// Default rayon par_sort implementation
    Rayon,
    /// Implemented Parallel Multiway Merge Sort
    PMMS,
    /// Sample-based Range Partitioning
    RangePart,
    /// Serial merge sort
    Serial,
}

impl Default for SortingStrategy {
    fn default() -> Self {
        SortingStrategy::RangePart
    }
}

impl Hash for Sort {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.child.hash(state);
        self.order.hash(state);
    }
}

impl From<Sort> for Box<Op> {
    fn from(value: Sort) -> Self {
        Op::Sort(value).boxed()
    }
}

impl Sort {
    /// Creates a new Select operator with the specified child.
    pub fn new(child: Box<Op>, order: Vec<(IURef, Order)>) -> Self {
        Self {
            parent: None,
            this: None,
            child: Some(child),
            order,
            iurefs: vec![],
            sort: Default::default(),
        }
    }

    pub fn prepare<'a>(
        &'a mut self,
        op: NonNull<Op>,
        required_ius: impl Iterator<Item = &'a IURef> + Clone,
    ) -> Result<(), Box<dyn Error>> {
        let child = self.child.as_mut().unwrap();

        child.set_parent(op);
        self.this = Some(op);

        self.iurefs = required_ius.cloned().collect();

        let intermediate: Vec<&IURef> = self
            .iurefs
            .iter()
            .chain(self.order.iter().map(|(i, _)| i))
            .collect();

        // add order iurefs to required_ius
        child.prepare(intermediate.into_iter())?;
        Ok(())
    }

    pub fn produce(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        // collect child into vec
        codegen
            .main
            .push(format!("let mut vec_{:p} = ", self.this.unwrap()));
        self.child.as_ref().unwrap().produce(codegen)?;
        codegen
            .main
            .push(".map_init(|| (COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed), 0), |(p, n), t| {*n+=1; (t, *p, *n)}).collect::<Vec<_>>();\n".to_string());

        // sort collection
        codegen.main.push(format!(
            "vec_{:p}.{}sort_by_key(move |&(({}), thread_id, n)| ({}, thread_id, n));",
            self.this.unwrap(),
            match self.sort {
                SortingStrategy::Rayon => "par_",
                SortingStrategy::PMMS => "pmm_",
                SortingStrategy::RangePart => "rsrp_",
                SortingStrategy::Serial => "",
            },
            self.iurefs
                .iter()
                .map(IURef::as_var)
                .reduce(|p, n| format!("{p}, {n}"))
                .ok_or("Attempt to sort but no columns to sort")?,
            self.order
                .iter()
                .map(|(iuref, order)| match order {
                    Order::Asc => iuref.as_var(),
                    Order::Desc => format!("Reverse({})", iuref.as_var()),
                })
                .reduce(|p, n| format!("{p}, {n}"))
                .ok_or("Attempt to sort but no columns to sort")?,
        ));

        // map collection
        codegen.main.push(format!(
            "vec_{:p}.iter().map(move |(({}), _, _)| {{
            ",
            self.this.unwrap(),
            self.iurefs
                .iter()
                .map(IURef::as_var)
                .reduce(|p, n| format!("{p}, {n}"))
                .ok_or("Attempt to sort but no columns to sort")?
        ));
        unsafe {
            self.parent
                .unwrap()
                .as_ref()
                .consume(codegen, self.this.unwrap())
        }?;
        codegen.main.push("})".to_string());

        Ok(())
    }

    pub fn consume(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        codegen.main.push(format!(
            "({})",
            self.iurefs
                .iter()
                .map(IURef::as_var)
                .reduce(|p, n| format!("{p}, {n}"))
                .ok_or("Attempt to sort but no columns to sort")?
        ));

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
