//! Database schema and table management.
//!
//! This module provides the core database structure.

use std::collections::HashMap;
use std::error::Error;

use crate::parser::ast::Table as ASTTable;

pub mod table;
pub use table::*;

/// Main database structure containing schema information and data.
#[derive(Default)]
pub struct Database {
    /// Map of table names to their corresponding Table structure
    pub tables: HashMap<String, Table>,
}

impl Database {
    /// Creates a new table in the database.
    pub fn create_table(&mut self, table: ASTTable) -> Result<(), Box<dyn Error>> {
        if self.tables.contains_key(&table.id) {
            // TODO: Error
            todo!()
        }

        self.tables.insert(table.id.clone(), Table::new(table));
        Ok(())
    }

    /// Returns an immutable reference to the specified table.
    pub fn get_table(&self, table: &str) -> Option<&Table> {
        self.tables.get(table)
    }

    /// Returns a mutable reference to the specified table.
    pub fn get_table_mut(&mut self, table: &str) -> Option<&mut Table> {
        self.tables.get_mut(table)
    }
}
