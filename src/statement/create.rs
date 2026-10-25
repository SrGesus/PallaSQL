//! CREATE TABLE statement implementation.

use std::error::Error;
use std::io::Write;

use crate::db::Database;
use crate::db::SEGMENT_SIZE;
use crate::db::column::Column;
use crate::statement::Statement;

/// Executable CREATE TABLE statement.
#[derive(Debug)]
pub struct CreateStatement {
    pub id: String,
    pub columns: Vec<Column<SEGMENT_SIZE>>,
    pub primary_key: Vec<String>,
}

impl Statement for CreateStatement {
    /// Prepares the CREATE TABLE statement for execution.
    fn prepare(&mut self, _db: &mut Database) -> Result<(), Box<dyn Error>> {
        // TODO: Implement table creation preparation

        todo!()
    }

    /// Executes the CREATE TABLE statement.
    fn execute(&mut self, _db: &mut Database, _out: &mut dyn Write) -> Result<(), Box<dyn Error>> {
        // TODO: Implement table creation

        todo!()
    }
}
