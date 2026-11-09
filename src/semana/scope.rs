//! Scope management for column name resolution in SQL queries.
//!
//! This module handles the complex task of resolving column names to their
//! corresponding Information Units (IUs) during semantic analysis. It manages
//! table aliases, column aliases, and ensures unambiguous column references.

use crate::algebra::iu::IURef;
use crate::parser::expr::ColId;

use std::error::Error;

/// Maps a column alias to its corresponding Information Unit.
///
/// IUMap represents the binding between a column name (as referenced in the query)
/// and the actual IU object that provides the column's metadata and identity.
/// The alias might be different from the IU's actual name due to renaming columns.
#[derive(Clone, Debug)]
pub struct IUMap {
    /// The alias name used to reference this column (e.g., "customer_id", "id")
    pub alias: String,
    /// The actual Information Unit containing column metadata
    pub iu: IURef,
}

impl IUMap {
    pub fn new(alias: String, iu: IURef) -> Self {
        Self { alias, iu }
    }
}

/// Manages column name resolution and scope during semantic analysis.
///
/// The Scope tracks which columns are available in the current query context
/// and resolves column references to their corresponding IUs.
#[derive(Default, Clone, Debug)]
pub struct Scope {
    /// Maps table names/aliases to their available columns.
    ///
    /// The HashMap key is the table name or alias (e.g., "customers", "c").
    /// The table name/alias may be empty, e.g., for unnamed subqueries.
    /// The inner Vec maintains column order and maps column aliases to IUs.
    pub ius: Vec<(String, Vec<IUMap>)>,
    /// Number of unnamed subqueries observed to date
    pub subquery_count: u32,
}

impl Scope {
    /// Get table's iumaps from table alias
    fn get(&self, key: &str) -> Option<&Vec<IUMap>> {
        self.ius
            .iter()
            .find_map(|(table, i)| if table == key { Some(i) } else { None })
    }

    /// Get iumap from iuref
    fn get_iu(&self, iuref: &IURef) -> Option<&IUMap> {
        self.ius
            .iter()
            .flat_map(|(_, m)| m.iter())
            .find(|i| iuref == &i.iu)
    }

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
                .get(&c.table)
                .map(|cs| cs.iter().find(|iumap| iumap.alias == c.column))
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

        if self.get(alias).is_some() {
            Err(format!("Duplicate alias \"{}\"", alias))?
        }

        self.ius.push((alias.to_string(), ius));
        Ok(())
    }

    /// End this scope, removing every entry and saving these
    /// Nothing stops scope from being used afterwards but uh don't use it
    pub fn finalize(&mut self, iurefs: Vec<(String, IURef)>) {
        // Get all iumaps and use the scope's alias if no alias is explicitly specified
        self.ius = vec![(
            String::new(),
            iurefs
                .into_iter()
                .map(|(alias, iu)| IUMap {
                    alias: if alias.is_empty() {
                        self.get_iu(&iu).unwrap().alias.clone()
                    } else {
                        alias
                    },
                    iu,
                })
                .collect(),
        )];
    }

    pub fn finalize_glob(&mut self) {
        // Get ALL iumaps
        self.ius = vec![(
            String::new(),
            std::mem::take(&mut self.ius)
                .into_iter()
                .flat_map(|(_, i)| i)
                .collect(),
        )];
    }

    /// flat list of IUMap
    pub fn to_iumap(self) -> Vec<IUMap> {
        self.ius
            .into_iter()
            .next()
            .expect("Called Scope::to_iumap without finalizing Scope")
            .1
    }

    /// Consumes scope into a flat list of IUMap
    /// Usecase being for turning scope into subquery outputs
    ///
    /// Fails if there are columns sharing an alias
    pub fn to_iumap_subquery(self) -> Result<Vec<IUMap>, Box<dyn Error>> {
        let mut iumaps: Vec<IUMap> = Vec::new();

        for iumap in self.to_iumap() {
            if iumaps.iter().any(|i| i.alias == iumap.alias) {
                // Ambiguous iurefs should get new aliases? e.g name name_1 (like duckdb)
                // Or simply fail?
                Err(format!("Ambiguous column {} in subquery", iumap.alias))?
            } else {
                iumaps.push(iumap);
            }
        }

        Ok(iumaps)
    }

    /// If subqueries don't have an alias, give them one
    pub fn next_subquery_alias(&mut self) -> String {
        self.subquery_count += 1;
        format!(".unnamed_subquery{}", self.subquery_count)
    }
}

#[cfg(test)]
mod tests {

    use std::rc::Rc;

    use crate::algebra::iu::IU;
    use crate::types::Type;

    use super::*;

    fn iumap(alias: &str) -> IUMap {
        IUMap {
            alias: alias.to_string(),
            iu: IURef(Rc::new(IU {
                name: String::new(),
                r#type: Type::new_bool(),
            })),
        }
    }

    fn colid(table: &str, column: &str) -> ColId {
        ColId {
            table: table.to_string(),
            column: column.to_string(),
        }
    }

    #[test]
    fn test_scope() {
        let mut scope = Scope::default();

        scope.add_ius("", vec![iumap("column1")]).unwrap_err();
        scope.add_ius("table1", vec![iumap("column1")]).unwrap();

        // Repeating alias is error
        scope.add_ius("table1", vec![iumap("column1")]).unwrap_err();

        // No ambiguity here
        scope.iu(&colid("", "column1")).unwrap();
        scope.iu(&colid("table1", "column1")).unwrap();

        scope
            .add_ius(
                "table2",
                vec![iumap("column2"), iumap("column3"), iumap("column1")],
            )
            .unwrap();

        // Now it's ambiguous
        scope.iu(&colid("", "column1")).unwrap_err();

        // Have to specify table
        scope.iu(&colid("table1", "column1")).unwrap();
        scope.iu(&colid("table2", "column1")).unwrap();

        // Two columns with same name
        scope.finalize_glob();
        scope.clone().to_iumap_subquery().unwrap_err();
        // Fine to print tho
        scope.to_iumap();
    }
}
