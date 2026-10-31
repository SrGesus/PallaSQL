//! Scope management for column name resolution in SQL queries.
//!
//! This module handles the complex task of resolving column names to their
//! corresponding Information Units (IUs) during semantic analysis. It manages
//! table aliases, column aliases, and ensures unambiguous column references.

use crate::algebra::iu::IURef;
use crate::parser::expr::ColId;

use std::collections::HashMap;
use std::error::Error;

/// Maps a column alias to its corresponding Information Unit.
///
/// IUMap represents the binding between a column name (as referenced in the query)
/// and the actual IU object that provides the column's metadata and identity.
/// The alias might be different from the IU's actual name due to renaming columns.
pub struct IUMap {
    /// The alias name used to reference this column (e.g., "customer_id", "id")
    pub alias: String,
    /// The actual Information Unit containing column metadata
    pub iu: IURef,
}

/// Manages column name resolution and scope during semantic analysis.
///
/// The Scope tracks which columns are available in the current query context
/// and resolves column references to their corresponding IUs.
#[derive(Default)]
pub struct Scope {
    /// Maps table names/aliases to their available columns.
    ///
    /// The HashMap key is the table name or alias (e.g., "customers", "c").
    /// The table name/alias may be empty, e.g., for unnamed subqueries.
    /// The inner Vec maintains column order and maps column aliases to IUs.
    pub ius: HashMap<String, Vec<IUMap>>,
}

impl Scope {
    /// Resolves a column reference to its corresponding Information Unit.
    ///
    /// Searches the scope for a column matching the given reference and returns
    /// its IURef if found and unambiguous.
    pub fn iu(&self, c: &ColId) -> Result<IURef, Box<dyn Error>> {
        // TODO: Implement column resolution logic:
        // 1. Parse column reference (qualified vs unqualified)
        // 2. Search appropriate table(s) in scope
        // 3. Check for ambiguity
        // 4. Return IURef if found and unambiguous

        todo!()
    }

    /// Adds IUs of a table or subquery to the scope. Errors if the table alias
    /// exists in the scope already.
    pub fn add_ius(&mut self, alias: &str, ius: Vec<IUMap>) -> Result<(), Box<dyn Error>> {
        todo!()
    }
}
