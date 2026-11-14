//! Join operator for combining data from two input streams.

use std::{error::Error, ptr::NonNull};

use crate::algebra::select::Select;
use crate::algebra::{Op, OptimizerPass, iu::IURef};
use crate::codegen::Codegen;
use crate::parser::expr::{BinaryExpression, BinaryOperator, Expression};

/// Join operator that combines tuples from two child operators.
#[derive(Debug, PartialEq)]
pub struct Join {
    /// Pointer to parent operator
    pub parent: Option<NonNull<Op>>,
    /// Pointer to self operator
    pub this: Option<NonNull<Op>>,
    /// Left child operator (build side for hash joins)
    pub left_child: Option<Box<Op>>,
    /// Right child operator (probe side for hash joins)
    pub right_child: Option<Box<Op>>,
    // Resulting IURefs
    pub iurefs: Vec<IURef>,
    // Join information
    pub join: JoinType,
}

/// Encodes everything needed to describe the type of the Join.
/// including conditions etc
#[derive(Debug, PartialEq)]
pub enum JoinType {
    /// Cross product
    CrossJoin,
    // Equijoin, vector of build and probe expressions for hashmap
    EquiJoin(Vec<(Expression, Expression)>),
}

impl Default for JoinType {
    fn default() -> Self {
        Self::CrossJoin
    }
}

impl Join {
    /// Creates a new Join operator with the specified children.
    pub fn new(left_child: Box<Op>, right_child: Box<Op>, join: JoinType) -> Self {
        Self {
            parent: None,
            this: None,
            iurefs: left_child
                .ius()
                .iter()
                .chain(right_child.ius())
                .cloned()
                .collect(),
            left_child: Some(left_child),
            right_child: Some(right_child),
            join,
        }
    }

    // pub fn rotate(&mut self) {
    //     let old_left = std::mem::replace(&mut self.left_child, Default::default());
    //     let old_right = std::mem::replace(&mut self.right_child, old_left);
    //     self.left_child = old_right;
    //     // todo swap join condition
    // }

    pub fn prepare<'a>(
        &'a mut self,
        op: NonNull<Op>,
        required_ius: impl Iterator<Item = &'a IURef> + Clone,
    ) -> Result<(), Box<dyn Error>> {
        let left_child = self.left_child.as_mut().unwrap();
        let right_child = self.right_child.as_mut().unwrap();

        left_child.set_parent(op);
        right_child.set_parent(op);
        self.this = Some(op);

        // required_ius are required_ius + join condition
        let mut req = match &self.join {
            JoinType::CrossJoin => vec![],
            JoinType::EquiJoin(conditions) => {
                let mut v = vec![];
                for (l, r) in conditions {
                    v.extend(l.required_ius());
                    v.extend(r.required_ius());
                }
                v
            }
        };
        req.extend(required_ius);

        left_child.prepare(req.iter().copied())?;
        right_child.prepare(req.iter().copied())?;

        Ok(())
    }

    pub fn produce(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        self.left_child.as_ref().unwrap().produce(codegen)
    }

    pub fn consume(
        &self,
        codegen: &mut Codegen,
        producer: NonNull<Op>,
    ) -> Result<(), Box<dyn Error>> {
        if self.left_child.as_ref().unwrap().as_ref() as *const Op == producer.as_ptr() as *const Op
        {
            match &self.join {
                JoinType::CrossJoin => self.right_child.as_ref().unwrap().produce(codegen),
                JoinType::EquiJoin(items) => todo!(),
            }
        } else {
            match &self.join {
                JoinType::CrossJoin => unsafe {
                    self.parent
                        .unwrap()
                        .as_ref()
                        .consume(codegen, self.this.unwrap())
                },
                JoinType::EquiJoin(items) => todo!(),
            }
        }
    }

    pub fn optimize(&mut self, pass: OptimizerPass) -> Option<Box<Op>> {
        match pass {
            OptimizerPass::PredicatePushdown => {
                self.left_child = Some(self.left_child.take().unwrap().optimize(pass.clone()));
                self.right_child = Some(self.right_child.take().unwrap().optimize(pass));

                None
            }
        }
    }

    fn add_predicate(&mut self, predicate: BinaryExpression) {
        match &mut self.join {
            JoinType::CrossJoin => match predicate.op {
                BinaryOperator::And => todo!(),
                BinaryOperator::Eq => {
                    self.join = JoinType::EquiJoin(vec![(predicate.l, predicate.r)])
                }
            },
            JoinType::EquiJoin(iurefs) => {
                match predicate.op {
                    BinaryOperator::And => todo!(),
                    BinaryOperator::Eq => iurefs.push((predicate.l, predicate.r)),
                };
            }
        }
    }

    pub fn push_predicate(&mut self, predicate: Expression) -> Option<Expression> {
        let left_ius = self.left_child.as_ref().unwrap().ius();
        let right_ius = self.right_child.as_ref().unwrap().ius();
        let required_ius = predicate.required_ius();
        match (
            required_ius.iter().all(|iu| left_ius.contains(iu)),
            required_ius.iter().all(|iu| right_ius.contains(iu)),
        ) {
            // Predicate requires no ius? idk what's the best approach here...
            // It should probably not be pushed down
            (true, true) => Some(predicate),
            (true, false) => {
                if let Some(predicate) = self.left_child.as_mut().unwrap().push_predicate(predicate)
                {
                    self.left_child =
                        Some(Select::new(self.left_child.take().unwrap(), predicate).into());
                }
                None
            }
            (false, true) => {
                if let Some(predicate) =
                    self.right_child.as_mut().unwrap().push_predicate(predicate)
                {
                    self.right_child =
                        Some(Select::new(self.right_child.take().unwrap(), predicate).into());
                }
                None
            }
            // No child has all predicate iurefs
            (false, false) => {
                // if predicate is equality between two expressions from different tables
                // We can do an hash join?
                if let Expression::BinaryExpr(mut binary) = predicate {
                    if binary.op.is_comparison() {
                        match (
                            binary
                                .l
                                .required_ius()
                                .iter()
                                .all(|iu| left_ius.contains(iu)),
                            binary
                                .r
                                .required_ius()
                                .iter()
                                .all(|iu| left_ius.contains(iu)),
                        ) {
                            // Divide expression between build and probe
                            (true, false) => {
                                self.add_predicate(*binary);
                                return None;
                            }
                            (false, true) => {
                                binary.invert();
                                self.add_predicate(*binary);
                                return None;
                            }
                            // What
                            (true, true) => unreachable!(),
                            // Complicated expression
                            (false, false) => (),
                        }
                    }
                    Some(Expression::BinaryExpr(binary))
                } else {
                    Some(predicate)
                }
            }
        }
    }
}

impl From<Join> for Box<Op> {
    fn from(value: Join) -> Self {
        Op::Join(value).boxed()
    }
}
