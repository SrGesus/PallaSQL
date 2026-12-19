//! Database schema and table management.
//!
//! This module provides the core database structure.

use std::collections::HashMap;
use std::error::Error;

use crate::types::Type;
use crate::parser::ast::Table as ASTTable;

/// Main database structure containing schema information and data.
#[derive(Default)]
pub struct Database {
    /// Map of table names to their corresponding Table structure
    pub tables: HashMap<String, Table>,
}

/// Represents a database table with its schema information and data.
///
/// Contains metadata about table columns, types, as well as the actual
/// data (stored as row-store or column-store).
pub struct Table {
    // TODO: Add fields for:
    //       - columns, e.g., Vec<Column>
    //       - primary_key (e.g., a raw pointer)
    //       - data (if row-store)
}

/// Represents a table column with its schema information and data.
pub struct Column {
    /// Name of the column
    pub id: String,
    /// Type of the column
    pub r#type: Type,
    /// Whether the column is (part of) a primary key
    pub primary_key: bool,
    // TODO: Add field for data (if column-store)
}

impl Drop for Column {
    fn drop(&mut self) {
        // TODO: Free column-store data (or implement this for Table if row-store)
        todo!()
    }
}

impl Database {
    /// Creates a new table in the database.
    pub fn create_table(&mut self, table: ASTTable) -> Result<(), Box<dyn Error>> {
        todo!()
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