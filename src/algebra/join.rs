//! Join operator for combining data from two input streams.

use std::{error::Error, ptr::NonNull};

use crate::algebra::{Op, OptimizerPass, iu::IURef};
use crate::codegen::Codegen;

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

        // TODO required_ius are required_ius + join condition when implemented

        left_child.prepare(required_ius.clone())?;

        right_child.prepare(required_ius)?;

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
            self.right_child.as_ref().unwrap().produce(codegen)
        } else {
            unsafe {
                self.parent
                    .unwrap()
                    .as_ref()
                    .consume(codegen, self.this.unwrap())
            }
        }
    }

    fn optimize(&self, op: &Box<Op>, pass: OptimizerPass) -> Box<Op> {
        todo!()
    }
}

impl From<Join> for Box<Op> {
    fn from(value: Join) -> Self {
        Op::Join(value).boxed()
    }
}
