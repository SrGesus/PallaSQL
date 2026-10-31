//! CREATE TABLE statement implementation.

use std::error::Error;
use std::io::Write;
use std::rc::Rc;

use crossterm::style::Stylize;

use crate::algebra::Op;
use crate::db::Database;
use crate::db::index::Index;
use crate::statement::Statement;
use crate::util::io::PrettyTable;

/// Executable DESCRIBE statement.
#[derive(Debug)]
pub enum DescribeStatement {
    Tables,
    Table(String),
    Query(Rc<Op>),
}

impl Statement for DescribeStatement {
    /// Prepares the CREATE TABLE statement for execution.
    fn prepare(&mut self, _db: &mut Database) -> Result<(), Box<dyn Error>> {
        // Nothing to do
        Ok(())
    }

    /// Executes the CREATE TABLE statement.
    fn execute(&mut self, db: &mut Database, out: &mut dyn Write) -> Result<(), Box<dyn Error>> {
        match self {
            DescribeStatement::Tables => {
                PrettyTable::print(
                    &vec!["Table Names"],
                    &vec![db.tables.keys().map(|s| s.as_str()).collect()],
                    out,
                )?;
            }
            DescribeStatement::Table(t) => {
                let table = db.get_table(t).unwrap();
                PrettyTable::print_table(
                    &vec!["Name", "Type"],
                    &vec![
                        table.cols.iter().map(|c| c.id().to_string()).collect(),
                        table
                            .cols
                            .iter()
                            .map(|c| format!("{}", c.r#type()))
                            .collect(),
                    ],
                    table.pk.keys(),
                    out,
                )?;
            }
            DescribeStatement::Query(op) => todo!(),
        }
        Ok(())
    }
}
