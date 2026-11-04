//! Keeps track and manages the tables.

use std::{collections::HashMap, error::Error};

use crate::{storage::table::Table, utils::fx_hash::FxBuildHasher};

#[derive(Default)]
#[repr(C)]
pub struct Database {
    /// Map of table names to their corresponding Table structure
    pub tables: HashMap<String, Table, FxBuildHasher>,
}

impl Database {
    /// Creates a new table in the database.
    pub fn create_table(&mut self, table: Table) -> Result<(), Box<dyn Error>> {
        if self.tables.contains_key(&table.id) {
            Err(format!("Table named {} already exists", table.id))?;
        }

        self.tables.insert(table.id.clone(), table);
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
