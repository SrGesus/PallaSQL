//! CREATE TABLE statement implementation.

use std::error::Error;
use std::io::Write;

use pallasql_core::storage::Database;

use crate::statement::Statement;
use crate::statement::select::SelectStatement;
use crate::util::io::PrettyTable;

/// Executable DESCRIBE statement.
#[derive(Debug)]
pub enum DescribeStatement {
    Tables,
    Table(String),
    Query(SelectStatement),
}

impl Statement for DescribeStatement {
    /// Prepares the CREATE TABLE statement for execution.
    fn prepare(&mut self, _db: &mut Database) -> Result<(), Box<dyn Error>> {
        // Nothing to do
        Ok(())
    }

    /// Executes the CREATE TABLE statement.
    fn execute(
        &mut self,
        db: &mut Database,
        out: &mut (dyn Write + Send),
    ) -> Result<(), Box<dyn Error>> {
        match self {
            DescribeStatement::Tables => {
                PrettyTable::print(
                    &["Table Names"],
                    &[db.tables.keys().map(|s| s.as_str()).collect()],
                    out,
                )?;
            }
            DescribeStatement::Table(t) => {
                let table = db.get_table(t).unwrap();
                PrettyTable::print_table(
                    &["Name", "Type"],
                    &[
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
            DescribeStatement::Query(_) => todo!(),
        }
        Ok(())
    }
}
