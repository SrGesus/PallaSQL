//! TableScan operator for reading base table data.

use std::error::Error;
use std::ptr::NonNull;

use imlab_core::storage::Table;

use crate::algebra::Op;
use crate::algebra::iu::IURef;
use crate::codegen::Codegen;

/// Table scan operator that reads data from base tables.
///
/// As a leaf operator, TableScan has no children and serves as the starting
/// point for data flow in query execution. It accesses the underlying table
/// storage and produces tuples that flow up through the operator tree.
#[derive(Debug)]
pub struct TableScan {
    /// Reference to parent operator
    pub parent: Option<NonNull<Op>>,
    // Name of the table to be scanned
    pub table: String,
    // Table columns as IURefs
    pub iurefs: Vec<IURef>,
}

impl TableScan {
    /// Creates a new TableScan operator.
    pub fn new(table: &Table) -> Self {
        Self {
            parent: None,
            table: table.id.to_string(),
            iurefs: table
                .cols
                .iter()
                .map(|c| IURef::new(format!("{}_{}", table.id, c.id()), c.r#type()))
                .collect(),
        }
    }
}

impl From<TableScan> for Box<Op> {
    fn from(value: TableScan) -> Self {
        Op::TableScan(value).boxed()
    }
}
impl TableScan {
    pub fn prepare(&mut self, op: NonNull<Op>, required_ius: &Vec<IURef>) -> Result<(), Box<dyn Error>> {
        // todo: for each child call set_parent using op
        //       then prepare the children passing their own Box


        // TODO save required_ius

        todo!()
    }

    fn produce(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        todo!()
    }

    fn consume(&self, codegen: &mut Codegen, caller: &Box<Op>) -> Result<(), Box<dyn Error>> {
        todo!()
    }
}
