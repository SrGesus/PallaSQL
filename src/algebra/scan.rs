//! TableScan operator for reading base table data.

use std::error::Error;
use std::hash::Hash;
use std::ptr::NonNull;

use imlab_core::storage::Table;
use imlab_core::types::Type;

use crate::algebra::iu::IURef;
use crate::algebra::{Op, OptimizerPass};
use crate::codegen::Codegen;

/// Table scan operator that reads data from base tables.
///
/// As a leaf operator, TableScan has no children and serves as the starting
/// point for data flow in query execution. It accesses the underlying table
/// storage and produces tuples that flow up through the operator tree.
#[derive(Debug, PartialEq)]
pub struct TableScan {
    /// Reference to parent operator
    pub parent: Option<NonNull<Op>>,
    /// Pointer to self operator
    pub this: Option<NonNull<Op>>,
    // Name of the table to be scanned
    pub table: String,
    // ALL Table columns as IURefs
    pub iurefs: Vec<IURef>,
    // Indexes of the REQUIRED Table columns
    pub columns: Vec<usize>,
}

impl Hash for TableScan {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.table.hash(state);
        self.iurefs.iter().for_each(|iuref| {
            iuref.name.hash(state);
            iuref.r#type.hash(state);
        });
        self.columns.hash(state);
    }
}

impl TableScan {
    /// Creates a new TableScan operator.
    pub fn new(table: &Table) -> Self {
        Self {
            parent: None,
            this: None,
            table: table.id.to_string(),
            iurefs: table
                .cols
                .iter()
                .map(|c| IURef::new(format!("{}_{}", table.id, c.id()), c.r#type()))
                .collect(),
            columns: (0..table.cols.len()).collect(),
        }
    }
}

impl From<TableScan> for Box<Op> {
    fn from(value: TableScan) -> Self {
        Op::TableScan(value).boxed()
    }
}
impl TableScan {
    pub fn prepare<'a>(
        &mut self,
        op: NonNull<Op>,
        required_ius: impl Iterator<Item = &'a IURef>,
    ) -> Result<(), Box<dyn Error>> {
        // save required_ius
        self.columns = required_ius
            .filter_map(|iu1| self.iurefs.iter().position(|iu2| iu2 == iu1))
            .collect();
        self.columns.sort();
        self.columns.dedup();

        let mut iurefs: Vec<_> = std::mem::take(&mut self.iurefs)
            .into_iter()
            .map(Some)
            .collect();
        self.iurefs = self
            .columns
            .iter()
            .map(|i| iurefs[*i].take().unwrap())
            .collect();

        self.this = Some(op);

        Ok(())
    }

    // pub fn required_ius(&self) -> impl Iterator<Item = &IURef> {
    //     self.columns.iter().map(move |i| &self.iurefs[*i])
    // }

    pub fn produce(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        codegen.add_table(&self.table);

        for (i, iuref) in self.columns.iter().zip(self.iurefs.iter()) {
            codegen.add_col(&self.table, *i, iuref.r#type);
        }

        if self.iurefs.is_empty() {
            // Type is not used
            let count = IURef::new(format!("{}_count", self.table), Type::new_bool());
            codegen.pre_main.push(format!("let {} = table_{}.count();\n", count.as_var(), self.table));
            codegen
                .main
                .push(format!("rayon::iter::repeat_n((), {}).filter_map(move |()| Some({{\n", count.as_var()));
        } else {
            codegen.main.push(format!(
                "zip!({}).filter_map(move |({})| Some({{\n",
                self.columns
                    .iter()
                    .map(|i| { format!("col_{}_{i}.par_iter()", self.table) })
                    .reduce(|p, n| format!("{p}, {n}"))
                    .unwrap(),
                self.iurefs
                    .iter()
                    .map(IURef::as_var)
                    .reduce(|p, n| format!("{p}, {n}"))
                    .unwrap()
            ));
        }

        unsafe {
            self.parent
                .unwrap()
                .as_ref()
                .consume(codegen, self.this.unwrap())
        }?;

        codegen.main.push("\n}))".to_string());

        Ok(())
    }

    pub fn optimize(&self, pass: OptimizerPass) -> Option<Box<Op>> {
        match pass {
            OptimizerPass::PredicatePushdown => None,
        }
    }
}
