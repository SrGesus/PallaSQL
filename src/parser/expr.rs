//! Expression types for SQL predicates and computations.

use std::error::Error;

use crate::algebra::iu::IURef;
use crate::parser::ast::ColId;
use crate::types::value::Value;
use crate::types::Type;

/// Represents any SQL expression that can be evaluated.
///
/// Expressions form a tree structure for complex computations and predicates.
/// The same Expression type is used everywhere for simplicity, though it
/// transitions from parser-created to semantically-analyzed Expression.
#[derive(Clone, Debug, PartialEq)]
pub enum Expression {
    /// Literal from the parser (e.g., 1234, 12.34, or 'foo')
    Literal(Literal),
    /// Constant value of the given type after semantic analysis
    Const(Value, Type),
    /// Column reference from parser (e.g., "table.column" or "column")
    ColumnRef(ColId),
    /// Resolved column reference after semantic analysis
    IURef(IURef),
    /// Binary operation between two sub-expressions
    BinaryExpr(Box<BinaryExpression>),
}

/// Literal as written in the query, before semantic analysis.
#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    /// Integer literal (e.g., 1234)
    Integer(String),
    /// Numeric literal with a decimal point (e.g., 12.34)
    Numeric(String),
    /// Text literal without the quotes (e.g., foo for 'foo')
    Text(String),
}

impl Literal {
    /// Returns the text of the literal.
    pub fn value(&self) -> &str {
        match self {
            Literal::Integer(s) | Literal::Numeric(s) | Literal::Text(s) => s,
        }
    }
}

/// Binary operators supported in expressions.
///
/// Currently limited to equality for basic WHERE clause support.
/// Could be extended with arithmetic and comparison operators.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum BinaryOperator {
    /// Equality comparison (=)
    Eq,
}

/// Binary expression combining two operands with an operator.
#[derive(Clone, Debug, PartialEq)]
pub struct BinaryExpression {
    /// Left operand
    pub l: Expression,
    /// Right operand
    pub r: Expression,
    /// Binary operator
    pub op: BinaryOperator,
}

impl BinaryExpression {
    /// Creates a new binary expression and wraps it in an Expression.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(op: BinaryOperator, left: Expression, right: Expression) -> Result<Expression, Box<dyn Error>> {
        Ok(Expression::from(BinaryExpression { l: left, r: right, op }))
    }
}

impl From<BinaryExpression> for Expression {
    /// Converts a BinaryExpression into an Expression::BinaryExpr variant.
    fn from(value: BinaryExpression) -> Self {
        Self::BinaryExpr(Box::new(value))
    }
}
