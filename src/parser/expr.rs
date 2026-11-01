//! Expression types for SQL predicates and computations.

use std::error::Error;

use crate::algebra::iu::IURef;
use crate::parser::ast::Query;
use crate::types::Type;
use crate::types::bool::Bool;
use crate::types::value::Value;

/// Represents any SQL expression that can be evaluated.
///
/// Expressions form a tree structure for complex computations and predicates.
/// The same Expression type is used everywhere for simplicity, though it
/// transitions from parser-created to semantically-analyzed Expression.
#[derive(Clone, Debug, PartialEq)]
pub enum Expression {
    /// Column reference from parser (e.g., "table.column" or "column")
    ColumnRef(ColId),
    /// Literal from the parser (e.g., 1234, 12.34, or 'foo')
    Literal(Literal),
    /// Binary operation between two sub-expressions
    BinaryExpr(Box<BinaryExpression>),
    /// Unary operation between two sub-expressions
    UnaryExpr(Box<UnaryExpression>),
    /// Subquery
    Subquery(Query),
    /// Constant value of the given type after semantic analysis
    Const(Value, Type),
    /// Resolved column reference after semantic analysis
    IURef(IURef),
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
    /// Boolean literal, true or false
    Bool(String),
}

impl Literal {
    /// Returns the text of the literal.
    pub fn value(&self) -> &str {
        match self {
            Literal::Integer(s) | Literal::Numeric(s) | Literal::Text(s) | Literal::Bool(s) => s,
        }
    }
}

/// AST node for column identifiers (e.g., table.column or column).
#[derive(Debug, Clone, PartialEq)]
pub struct ColId {
    /// Table name (empty if not qualified)
    pub table: String,
    /// Column name
    pub column: String,
}

/// Binary operators supported in expressions.
///
/// Currently limited to equality for basic WHERE clause support.
/// Could be extended with arithmetic and comparison operators.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum BinaryOperator {
    /// Equality comparison (=)
    Eq,
    /// AND
    And,
}

impl BinaryOperator {
    pub fn evaluate(
        &self,
        (lv, lt): (Value, Type),
        (rv, rt): (Value, Type),
    ) -> Result<(Value, Type), Box<dyn Error>> {
        match self {
            BinaryOperator::Eq => {
                todo!();
            }
            BinaryOperator::And => {
                if let (Value::Bool(l), Value::Bool(r)) = (
                    lv.cast(lt, Type::new_bool())?,
                    rv.cast(rt, Type::new_bool())?,
                ) {
                    Ok((Value::Bool(Bool::new(l == r)), Type::new_bool()))
                } else {
                    // We tried casting to bool so we will get bool
                    unreachable!();
                }
            }
        }
    }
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
    pub fn new(
        op: BinaryOperator,
        left: Expression,
        right: Expression,
    ) -> Result<Expression, Box<dyn Error>> {
        Ok(Expression::from(BinaryExpression {
            l: left,
            r: right,
            op,
        }))
    }

    pub fn invert(&mut self) {
        // Change operators if not commutative (e.g >)
        match self.op {
            // Commutative Operators
            _ => (),
        }
        std::mem::swap(&mut self.l, &mut self.r);
    }
}

impl From<BinaryExpression> for Expression {
    /// Converts a BinaryExpression into an Expression::BinaryExpr variant.
    fn from(value: BinaryExpression) -> Self {
        Self::BinaryExpr(Box::new(value))
    }
}

/// Unary operators supported in expressions.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum UnaryOperator {
    /// -
    Neg,
    /// +
    Pos,
}

/// Unary expression one operand with an operator.
#[derive(Clone, Debug, PartialEq)]
pub struct UnaryExpression {
    /// Binary operator
    pub op: UnaryOperator,
    /// Operand
    pub expr: Expression,
}

impl UnaryExpression {
    /// Creates a new Unary expression and wraps it in an Expression.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(op: UnaryOperator, expr: Expression) -> Result<Expression, Box<dyn Error>> {
        Ok(Expression::from(UnaryExpression { expr, op }))
    }
}

impl From<UnaryExpression> for Expression {
    /// Converts a UnaryExpression into an Expression::UnaryExpr variant.
    fn from(value: UnaryExpression) -> Self {
        Self::UnaryExpr(Box::new(value))
    }
}
