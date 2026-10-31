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
// #[derive(Clone, Debug)]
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
    /// Number of unnamed subqueries observed to date
    pub subquery_count: u32,
}

impl Scope {
    /// Resolves a column reference to its corresponding Information Unit.
    ///
    /// Searches the scope for a column matching the given reference and returns
    /// its IURef if found and unambiguous.
    pub fn iu(&self, c: &ColId) -> Result<IURef, Box<dyn Error>> {
        // 1. Parse column reference (qualified vs unqualified)
        // 2. Search appropriate table(s) in scope
        // 3. Check for ambiguity
        // 4. Return IURef if found and unambiguous

        let qualified = !c.table.is_empty();

        if qualified {
            // Check table in c.table
            match self
                .ius
                .get(&c.table)
                .and_then(|cs| Some(cs.iter().find(|iumap| iumap.alias == c.column)))
            {
                // Table found and column found
                Some(Some(iumap)) => Ok(iumap.iu.clone()),
                // Table found and column not found
                Some(None) => Err(format!(
                    "Referenced column \"{}.{}\" not found.",
                    c.table, c.column
                ))?,
                // Table not found
                None => Err(format!("Referenced table \"{}\" not found.", c.table))?,
            }
        } else {
            // Check all tables
            match self
                .ius
                .iter()
                .filter_map(|(t, cs)| {
                    cs.iter()
                        .find(|iumap| iumap.alias == c.column)
                        .map(|i| (t, i))
                })
                .collect::<Box<_>>()[..]
            {
                // No columns found
                [] => Err(format!("Referenced column \"{}\" not found.", c.column))?,
                // One column found
                [(_, iumap)] => Ok(iumap.iu.clone()),
                // More than one matching column found from different tables
                [(l, _), (r, _), ..] => Err(format!(
                    "Ambiguous reference to column \"{}\" (use: {}.{0} or {}.{0})",
                    c.column, l, r
                ))?,
            }
        }
    }

    /// Adds IUs of a table or subquery to the scope. Errors if the table alias
    /// exists in the scope already.
    pub fn add_ius(&mut self, alias: &str, ius: Vec<IUMap>) -> Result<(), Box<dyn Error>> {
        if alias.is_empty() {
            Err("Empty alias")?
        }

        if self.ius.contains_key(alias) {
            Err(format!("Duplicate alias \"{}\"", alias))?
        }

        self.ius.insert(alias.to_string(), ius);
        Ok(())
    }
}
