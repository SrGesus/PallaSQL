//! COPY statement implementation.
//!
//! This module implements the CopyStatement which handles COPY operations
//! for loading data from files into database tables. Supports CSV/TBL file
//! formats with configurable delimiters.

use std::error::Error;
use std::io::Write;

use crate::db::Database;
use crate::statement::Statement;

/// Executable COPY statement for loading data from files.
#[derive(Debug)]
pub struct CopyStatement {
    // todo
}

impl Statement for CopyStatement {
    /// Prepares the COPY statement for execution.
    fn prepare(&mut self, db: &mut Database) -> Result<(), Box<dyn Error>> {
        // TODO: Implement COPY preparation

        todo!()
    }

    /// Executes the COPY statement.
    fn execute(&mut self, db: &mut Database, out: &mut dyn Write) -> Result<(), Box<dyn Error>> {
        // TODO: Implement data loading

        todo!()
    }
}
