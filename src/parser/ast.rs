//! Abstract Syntax Tree (AST) definitions for parsed statements.
//!
//! This module defines the AST node types that represent parsed SQL statements
//! before semantic analysis. The AST captures the syntactic structure of SQL
//! but doesn't perform validation or type checking - that's done in the semantic
//! analysis phase.
//!
//! Currently implements a toy "FOO" format for demonstration purposes.

use pallasql_core::types::{self, numeric};

/// Root AST node representing multiple parsed SQL statements.
#[derive(Debug)]
#[allow(clippy::upper_case_acronyms)]
pub struct AST {
    /// Parsed SQL statements, which the semantic analysis converts into executable Statement objects
    pub statements: Vec<Statement>,
}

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
    /// DESCRIBE
    Describe(Describe),
    /// SELECT
    Select(Query),
    /// EXEC
    Exec(String),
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
    pub r#type: Type,
    /// This column has PRIMARY KEY constraint
    pub primary_key: bool,
    /// Whether Column is nullable
    pub nullable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Type {
    Bool,
    Integer,
    Numeric(u32, u16),
    Char(u32),
    VarChar(u32),
    Text,
    Timestamp,
}

impl From<types::Type> for Type {
    fn from(value: types::Type) -> Self {
        match value.r#type() {
            types::Tag::Bool => Type::Bool,
            types::Tag::Integer => Type::Integer,
            types::Tag::Numeric => Type::Numeric(value.precision(), value.scale()),
            types::Tag::Char => Type::Char(value.precision()),
            types::Tag::Text => Type::Text,
            types::Tag::VarChar => Type::VarChar(value.precision()),
            types::Tag::Timestamp => Type::Timestamp,
        }
    }
}

impl TryInto<types::Type> for Type {
    type Error = Box<dyn std::error::Error>;

    fn try_into(self) -> Result<types::Type, Self::Error> {
        Ok(match self {
            Type::Bool => types::Type::new_bool(),
            Type::Integer => types::Type::new_integer(),
            Type::Numeric(p, s) => {
                if p == 0 || p > numeric::MAX_PRECISION {
                    Err(format!(
                        "NUMERIC precision must be between 1 and {}.",
                        numeric::MAX_PRECISION
                    ))?;
                }
                if s > numeric::MAX_SCALE {
                    Err(format!(
                        "NUMERIC scale must be between 0 and {}.",
                        numeric::MAX_SCALE
                    ))?;
                }
                types::Type::new_numeric(p, s)
            }
            Type::Char(p) => {
                if p == 0 {
                    Err("CHAR length must be at least 1.")?;
                }
                types::Type::new_char(p)
            }
            Type::VarChar(p) => {
                if p == 0 {
                    Err("VARCHAR length must be at least 1.")?;
                }
                types::Type::new_varchar(p)
            }
            Type::Text => types::Type::new_text(),
            Type::Timestamp => types::Type::new_timestamp(),
        })
    }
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

/// AST node for DESCRIBE queries.
#[derive(Debug, Clone, PartialEq)]
pub enum Describe {
    /// List all tables
    Tables,
    /// List table columns
    Table(String),
    /// List query columns
    Query(Query),
}

/// AST node for SELECT queries.
#[derive(Debug, Clone, PartialEq, Hash)]
pub struct Query {
    /// Target columns or expressions (SELECT clause), empty for `*`
    pub targets: Vec<(Expression, String)>,
    /// Tables to select from (FROM clause)
    pub from: Vec<(QueryFrom, String)>,
    /// WHERE clause conditions
    pub r#where: Option<Box<Expression>>,
    /// ORDER BY clause columns and order
    pub order: Vec<(ColId, Order)>,
    /// LIMIT clause
    pub limit: u64,
}

#[derive(Debug, Clone, PartialEq, Hash)]
pub enum Order {
    Asc,
    Desc,
}

#[derive(Debug, Clone, PartialEq, Hash)]
pub enum QueryFrom {
    Table(String),
    Subquery(Query),
}

/// AST node for binary expressions.
use crate::parser::expr::{ColId, Expression};
