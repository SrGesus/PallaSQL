//! CREATE TABLE statement implementation.

use std::error::Error;
use std::io::Write;

use crate::db::Database;
use crate::statement::Statement;

/// Executable CREATE TABLE statement.
#[derive(Debug)]
pub struct CreateStatement {
    // todo
}

impl Statement for CreateStatement {
    /// Prepares the CREATE TABLE statement for execution.
    fn prepare(&mut self, db: &mut Database) -> Result<(), Box<dyn Error>> {
        // TODO: Implement table creation preparation

        todo!()
    }

    /// Executes the CREATE TABLE statement.
    fn execute(&mut self, db: &mut Database, out: &mut dyn Write) -> Result<(), Box<dyn Error>> {
        // TODO: Implement table creation

        todo!()
    }
}
