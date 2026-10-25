//! Semantic analysis for SQL statements.
//!
//! This module performs semantic analysis on parsed AST nodes to validate
//! their correctness and convert them into executable Statement objects.
//! Semantic analysis includes:
//!
//! - Type checking and validation
//! - Reference resolution (table and column names)
//! - Constraint validation (primary keys)
//! - Scope management and name resolution

use std::error::Error;

use crate::db::column::Column;
use crate::db::{self, Database};
use crate::parser::ast;
use crate::statement::Statement;
use crate::statement::copy::CopyStatement;
use crate::statement::create::CreateStatement;

/// Semantic analyzer that validates AST nodes and produces executable statements.
///
/// The SemanticAnalysis struct holds a reference to the database object
/// to perform validation checks like ensuring table names don't conflict
/// and column references are valid.
pub struct SemanticAnalysis<'a> {
    /// Reference to the database for schema validation
    db: &'a Database,
}

impl SemanticAnalysis<'_> {
    /// Creates a new semantic analyzer with access to the database.
    pub fn new(db: &'_ Database) -> SemanticAnalysis<'_> {
        SemanticAnalysis { db }
    }

    /// Analyzes an AST statement and converts it to an executable Statement.
    pub fn analyze(&self, stmt: ast::Statement) -> Result<Box<dyn Statement>, Box<dyn Error>> {
        // TODO: Dispatch to the analysis of the respective statement type
        Ok(match stmt {
            ast::Statement::CreateTable(stmt) => Box::from(self.analyze_create_stmt(stmt)?),
            ast::Statement::CopyTable(stmt) => Box::from(self.analyze_copy_stmt(stmt)?),
        })
    }

    /// Analyzes a COPY statement AST node.
    /// - Table name exists
    /// - File exists
    fn analyze_copy_stmt(&self, stmt: ast::CopyTable) -> Result<CopyStatement, Box<dyn Error>> {
        if let None = self.db.get_table(&stmt.table) {
            Err(format!("Table {} does not exist.", stmt.table))?;
        }

        if let Err(err) = std::fs::File::open(&stmt.file) {
            Err(format!("File {} fails to open:\n{}", stmt.file, err))?;
        }

        Ok(CopyStatement {
            table: stmt.table,
            file: stmt.file,
            delimiter: stmt.delimiter,
            file_contents: String::new(),
        })
    }

    /// Analyzes a CREATE TABLE statement AST node.
    ///
    /// Validates:
    /// - Table name doesn't already exist
    /// - Column names are unique within the table
    /// - Columns are declared NOT NULL
    /// - Data types are valid and supported
    /// - Primary key references valid columns
    fn analyze_create_stmt(
        &self,
        mut stmt: ast::CreateTable,
    ) -> Result<CreateStatement, Box<dyn Error>> {
        stmt.table.id.make_ascii_lowercase();
        if let Some(_) = self.db.get_table(&stmt.table.id) {
            Err(format!("Table {} already exists.", stmt.table.id))?;
        }

        let mut columns: Vec<Column<{ db::SEGMENT_SIZE }>> = vec![];
        for mut c in stmt.table.columns {
            if c.nullable {
                Err(format!(
                    "Table {} has NULL column {}.\nNULL columns are not supported.",
                    stmt.table.id, c.id
                ))?;
            }
            c.id.make_ascii_lowercase();
            for cc in &columns {
                if c.id == cc.id() {
                    Err(format!(
                        "Table {} has multiple columns are named {}.",
                        stmt.table.id, c.id
                    ))?;
                }
            }
            columns.push(Column::new(c.id, c.r#type.try_into()?));
        }

        for pk in &mut stmt.table.primary_key {
            pk.make_ascii_lowercase();
            if columns.iter().all(|c| c.id() != pk) {
                Err(format!(
                    "Table {} has PRIMARY KEY over column {}, but no such column.",
                    stmt.table.id, pk
                ))?;
            }
        }

        let table = db::Table::new(stmt.table.id, columns, stmt.table.primary_key);

        Ok(CreateStatement { table })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parser::Parser, types::integer::Integer};

    /// Parses the input and analyzes its first statement.
    fn analyze(db: &Database, input: &str) -> Result<Box<dyn Statement>, Box<dyn Error>> {
        let ast = Parser::default().parse(input).unwrap();
        SemanticAnalysis::new(db).analyze(ast.statements.into_iter().next().unwrap())
    }

    /// Parses, analyzes, prepares, and executes all statements of the input.
    fn run(db: &mut Database, input: &str) {
        for stmt in Parser::default().parse(input).unwrap().statements {
            let mut stmt = SemanticAnalysis::new(db).analyze(stmt).unwrap();
            stmt.prepare(db).unwrap();
            stmt.execute(db, &mut std::io::sink()).unwrap();
        }
    }

    #[test]
    fn semana_analyze() {
        let mut db = Database::default();

        // analyze(&db, "create table foo ();").unwrap(); // No columness tables!
        analyze(
            &db,
            "create table foo (a integer not null, b integer not null, primary key (a));",
        )
        .unwrap();

        // attributes must be declared not null
        analyze(&db, "create table foo (a integer);").unwrap_err();
        // attributes must not be declared twice
        analyze(
            &db,
            "create table foo (a integer not null, a integer not null);",
        )
        .unwrap_err();
        // primary keys must reference declared attributes
        analyze(
            &db,
            "create table foo (a integer not null, primary key (b));",
        )
        .unwrap_err();
        // tables must exist to copy data into them
        analyze(&db, "copy foo from 'foo.tbl';").unwrap_err();

        run(&mut db, "create table foo (a integer not null);");
        assert!(db.get_table("foo").is_some());
        // tables must not be created twice
        analyze(&db, "create table foo (a integer not null);").unwrap_err();

        // copy data into the created table
        let file = std::env::temp_dir().join(format!("imlab-semana-{}.tbl", std::process::id()));
        std::fs::write(&file, "1\n2\n").unwrap();
        run(&mut db, &format!("copy foo from '{}';", file.display()));
        std::fs::remove_file(&file).unwrap();

        // todo: write tests for your implementation of the semantic analysis, e.g., check that the column a of the
        //       table foo contains the values 1 and 2
        let col = db.get_table("foo").unwrap().get("a").unwrap();
        assert_eq!(Integer::new(1), *col.get(0));
        assert_eq!(Integer::new(2), *col.get(1));
    }
}
