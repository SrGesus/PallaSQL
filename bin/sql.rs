//! SQL REPL Binary
//!
//! Implement a SQL Read-Eval-Print Loop (REPL) that provides an
//! interactive interface for executing SQL DDL and DQL statements.

use std::error::Error;
use std::io;

use imlab::db::Database;
use imlab::parser::Parser;
use imlab::semana::SemanticAnalysis;

/// Main entry point for the SQL REPL.
///
/// Creates a database instance and enters an interactive loop where users
/// can enter SQL statements. Each statement is parsed, analyzed, prepared,
/// and executed in sequence.
pub fn main() -> Result<(), Box<dyn Error>> {
    // Initialize the database instance
    let mut db = Database::default();

    // Set up standard I/O for the REPL
    let stdin = io::stdin();
    let stdout = io::stdout();

    // TODO: Implement the actual REPL loop
    // 1. Read line from stdin
    // 2. Parse SQL using Parser::parse()
    // 3. For each AST statement:
    //    - Analyze with SemanticAnalysis::analyze()
    //    - Call statement.prepare() and statement.execute()
    // 4. Print results or errors to stdout
    // 5. Loop until EOF or exit command

    todo!()
}
