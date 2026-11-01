//! Join operator for combining data from two input streams.

use std::ptr::NonNull;

use crate::algebra::{Op, iu::IURef};

/// Join operator that combines tuples from two child operators.
#[derive(Debug)]
pub struct Join {
    /// Reference to parent operator
    pub parent: Option<NonNull<Op>>,
    /// Left child operator (build side for hash joins)
    pub left_child: Box<Op>,
    /// Right child operator (probe side for hash joins)
    pub right_child: Box<Op>,
    // TODO: More fields, e.g., for join condition or join type (cross product vs inner join)
    pub iurefs: Vec<IURef>,
}

impl Join {
    /// Creates a new Join operator with the specified children.
    pub fn new(left_child: Box<Op>, right_child: Box<Op>) -> Self {
        Self {
            parent: None,
            iurefs: left_child
                .ius()
                .iter()
                .chain(right_child.ius())
                .map(|i| i.clone())
                .collect(),
            left_child,
            right_child,
        }
    }

    pub fn rotate(&mut self) {
        let old_left = std::mem::replace(&mut self.left_child, Default::default());
        let old_right = std::mem::replace(&mut self.right_child, old_left);
        self.left_child = old_right;
    }
}

impl Into<Box<Op>> for Join {
    fn into(self) -> Box<Op> {
        Op::Join(self).boxed()
    }
}
