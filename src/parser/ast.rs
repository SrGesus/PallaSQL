//! Abstract Syntax Tree (AST) definitions for parsed statements.
//!
//! This module defines the AST node types that represent parsed SQL statements
//! before semantic analysis. The AST captures the syntactic structure of SQL
//! but doesn't perform validation or type checking - that's done in the semantic
//! analysis phase.
//!
//! Currently implements a toy "FOO" format for demonstration purposes.

/// Root AST node representing multiple parsed SQL statements.
#[derive(Debug)]
#[allow(clippy::upper_case_acronyms)]
pub struct AST {
    /// Parsed SQL statements, which the semantic analysis converts into executable Statement objects
    pub statements: Vec<Statement>,
    // TODO: Remove the foos once you replaced the toy grammar with your SQL grammar
    pub foos: Vec<Foo>,
}

/// AST node for a "Foo" declaration in the toy format.
#[derive(Debug)]
pub struct Foo {
    /// Name of the foo declaration
    pub name: String,
    // /// List of member fields with their types
    // pub members: Vec<Member>,
}

// /// AST node for a member field within a Foo declaration.
// #[derive(Debug)]
// pub struct Member {
//     /// Name of the member field
//     pub name: String,
//     /// Type of the member field
//     pub r#type: Type,
// }

// /// AST representation of data types in the toy format.
// #[derive(Debug)]
// pub enum Type {
//     /// Integer type
//     Integer,
//     /// Fixed-length character type with specified length
//     Char(u64),
// }

// ============================================================================
// SQL AST Nodes
// ============================================================================

/// AST node type enumeration for SQL statements.
#[derive(Debug, Clone, PartialEq)]
#[repr(u8)]
pub enum Statement {
    /// CREATE TABLE
    CreateTable(CreateTable),
    /// COPY TABLE
    CopyTable(CopyTable),
}

/// AST node for CREATE TABLE statements.
#[derive(Debug, Clone, PartialEq)]
pub struct CreateTable {
    /// The table definition
    pub table: Table,
}

/// A single table definition.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    /// Name of the table
    pub id: String,
    /// Columns in the table
    pub columns: Vec<Column>,
    /// Primary key columns
    pub primary_key: Vec<String>,
}

/// A single column definition.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    /// Name of the column
    pub id: String,
    /// Type of the column
    pub r#type: crate::types::Type,
    ///
    pub primary_key: bool,
}

/// AST node for COPY TABLE statements.
#[derive(Debug, Clone, PartialEq)]
pub struct CopyTable {
    /// Table to copy data into
    pub table: String,
    /// File to copy data from
    pub file: String,
    /// Delimiter used in the file (default is '|' for TPC-C files)
    pub delimiter: String,
}
