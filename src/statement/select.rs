//! SELECT statement implementation.

use std::error::Error;
use std::io::Write;
use std::rc::Rc;

use crate::algebra::Op;
use crate::db::Database;
use crate::statement::Statement;

/// Executable SELECT statement for query processing.
#[derive(Debug)]
pub struct SelectStatement {
    /// The relational algebra operator tree representing the query plan
    pub(crate) op: Rc<Op>,
}

impl Statement for SelectStatement {
    /// Prepares the SELECT statement for execution.
    fn prepare(&mut self, db: &mut Database) -> Result<(), Box<dyn Error>> {
        // Nothing to do yet (we will compile queries in task 4)
        Ok(())
    }

    /// Executes the SELECT statement.
    fn execute(&mut self, db: &mut Database, out: &mut dyn Write) -> Result<(), Box<dyn Error>> {
        // Nothing to do yet (we will execute compiled queries in task 4)
        Ok(())
    }
}
