//! CREATE TABLE statement implementation.

use std::error::Error;
use std::io::Write;

use pallasql_core::storage::{Database, Table};

use crate::statement::Statement;

/// Executable CREATE TABLE statement.
#[derive(Debug)]
pub struct CreateStatement {
    pub table: Table,
}

impl Statement for CreateStatement {
    /// Prepares the CREATE TABLE statement for execution.
    fn prepare(&mut self, _db: &mut Database) -> Result<(), Box<dyn Error>> {
        // Nothing to do
        // maybe we shouldn't do as much during semantic analysis?
        Ok(())
    }

    /// Executes the CREATE TABLE statement.
    fn execute(
        &mut self,
        db: &mut Database,
        out: &mut (dyn Write + Send),
    ) -> Result<(), Box<dyn Error>> {
        db.create_table(self.table.clone())?;

        out.write_all(
            format!(
                "Created table {} with {} columns\n",
                self.table.id,
                self.table.cols.len()
            )
            .as_bytes(),
        )?;

        Ok(())
    }
}
