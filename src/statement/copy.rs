//! COPY statement implementation.
//!
//! This module implements the CopyStatement which handles COPY operations
//! for loading data from files into database tables. Supports CSV/TBL file
//! formats with configurable delimiters.

use std::error::Error;
use std::io::{Read as _, Write};
use std::os::unix::fs::MetadataExt;

use pallasql_core::storage::Database;

use crate::parser::ast;
use crate::statement::Statement;
use crate::util::ToMemSplit as _;

/// Executable COPY statement for loading data from files.
#[derive(Debug)]
pub struct CopyStatement {
    /// Table to copy data into
    pub table: String,
    /// File to copy data from
    pub file: String,
    /// Delimiter used in the file (default is '|' for TPC-C files)
    pub delimiter: String,
    /// File contents
    pub file_contents: String,
}

impl Statement for CopyStatement {
    /// Prepares the COPY statement for execution.
    fn prepare(&mut self, _db: &mut Database) -> Result<(), Box<dyn Error>> {
        // TODO: alternative for very large files that don't fit in memory

        // Copy file to memory
        let mut file = std::fs::File::open(&self.file)?;

        let mut buf = Vec::with_capacity(file.metadata()?.size() as usize);
        file.read_to_end(&mut buf)?;
        self.file_contents = unsafe { String::from_utf8_unchecked(buf) };
        Ok(())
    }

    /// Executes the COPY statement.
    fn execute(
        &mut self,
        db: &mut Database,
        out: &mut (dyn Write + Send),
    ) -> Result<(), Box<dyn Error>> {
        let table = db.get_table_mut(&self.table).unwrap();
        let num = table.push_rows(self.file_contents.lines().map(|line| line.mem_split('|')));

        out.write_all(
            format!(
                "Copied {} rows into table {} from {}\n",
                num, self.table, self.file
            )
            .as_bytes(),
        )?;

        Ok(())
    }
}

impl From<ast::CopyTable> for CopyStatement {
    fn from(value: ast::CopyTable) -> Self {
        Self {
            table: value.table,
            file: value.file,
            delimiter: value.delimiter,
            file_contents: String::new(),
        }
    }
}
