//! Join operator for combining data from two input streams.

use std::hash::Hash;
use std::rc::Rc;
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

impl std::hash::Hash for Join {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.left_child.hash(state);
        self.right_child.hash(state);
        self.join.hash(state);
    }
}

/// Encodes everything needed to describe the type of the Join.
/// including conditions etc
#[derive(Debug, PartialEq, Default)]
pub enum JoinType {
    #[default]
    /// Cross product
    CrossJoin,
    // Equijoin, vector of build and probe expressions for hashmap
    // and required probe iurefs
    EquiJoin(Vec<(Expression, Expression)>, Vec<IURef>),
}

impl Hash for JoinType {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        core::mem::discriminant(self).hash(state);
        match self {
            JoinType::CrossJoin => (),
            JoinType::EquiJoin(items, _) => items.hash(state),
        }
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
        let req = match &mut self.join {
            JoinType::CrossJoin => required_ius.collect(),
            JoinType::EquiJoin(conditions, req) => {
                for (l, r) in conditions.iter_mut() {
                    l.prepare()?;
                    r.prepare()?;
                }
                
                // Add required_ius to
                let mut v = required_ius.collect::<Vec<_>>();
                v.sort_by_key(|iuref| Rc::as_ptr(&iuref.0));
                v.dedup();

                let left_ius = left_child.ius();
                req.extend(v.iter().filter(|i| left_ius.contains(i)).copied().cloned());

                for (l, r) in conditions {
                    v.extend(l.required_ius());
                    v.extend(r.required_ius());
                }
                v
            }
        };

        left_child.prepare(req.iter().copied())?;
        right_child.prepare(req.iter().copied())?;

        Ok(())
    }

    pub fn produce(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        match &self.join {
            JoinType::CrossJoin => {
                self.left_child.as_ref().unwrap().produce(codegen)?;
                codegen.main.push(".flatten()\n".to_string());
                Ok(())
            }

            JoinType::EquiJoin(_, _) => {
                // A reference so the closure consuming can move in a reference with a
                // greater life time
                codegen.main.push(format!(
                    "let map_{0:p} = &LazyMultiMap::new(\n",
                    self.this.unwrap()
                ));
                self.left_child.as_ref().unwrap().produce(codegen)?;
                codegen.main.push(".collect_vec_list());".to_string());
                self.right_child.as_ref().unwrap().produce(codegen)?;
                codegen.main.push(".flatten()\n".to_string());
                Ok(())
            }
        }
    }

    pub fn consume(
        &self,
        codegen: &mut Codegen,
        producer: NonNull<Op>,
    ) -> Result<(), Box<dyn Error>> {
        if std::ptr::eq(
            self.left_child.as_ref().unwrap().as_ref(),
            producer.as_ptr(),
        ) {
            match &self.join {
                JoinType::CrossJoin => self.right_child.as_ref().unwrap().produce(codegen),
                JoinType::EquiJoin(items, req) => {
                    codegen.main.push("(".to_string());
                    // Since tuples with arity > 12 don't implement Hash we will simply
                    // Nest arity 2 tuples instead
                    for (build_expr, _) in items {
                        codegen.main.push("(".to_string());
                        build_expr.produce(codegen)?;
                        codegen.main.push(", ".to_string());
                    }
                    codegen.main.push(")".repeat(items.len()));
                    codegen.main.push(format!(
                        ", ({})).into()\n",
                        req.iter()
                            .map(IURef::as_var)
                            .reduce(|p, n| format!("{p}, {n}"))
                            .unwrap_or(",".to_string())
                    ));
                    Ok(())
                }
            }
        } else {
            match &self.join {
                JoinType::CrossJoin => unsafe {
                    self.parent
                        .unwrap()
                        .as_ref()
                        .consume(codegen, self.this.unwrap())
                },
                JoinType::EquiJoin(items, req) => {
                    codegen
                        .main
                        .push(format!("map_{:?}.get(", self.this.unwrap()));
                    // Since tuples with arity > 12 don't implement Hash we will simply
                    // Nest arity 2 tuples instead
                    for (_, probe_expr) in items {
                        codegen.main.push("(".to_string());
                        probe_expr.produce(codegen)?;
                        codegen.main.push(", ".to_string());
                    }
                    codegen.main.push(")".repeat(items.len()));
                    codegen.main.push(format!(
                        ").par_bridge().filter_map(move |&({})| Some({{\n",
                        req.iter()
                            .map(IURef::as_var)
                            .reduce(|p, n| format!("{p}, {n}"))
                            .unwrap_or(",".to_string()),
                    ));
                    (unsafe {
                        self.parent
                            .unwrap()
                            .as_ref()
                            .consume(codegen, self.this.unwrap())
                    })?;
                    codegen.main.push("}))\n".to_string());
                    Ok(())
                    // todo!();
                }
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
                    self.join = JoinType::EquiJoin(vec![(predicate.l, predicate.r)], vec![])
                }
            },
            JoinType::EquiJoin(iurefs, _) => {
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
