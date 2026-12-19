//! Expression types for SQL predicates and computations.

use std::error::Error;
use std::hash::Hash;
use std::rc::Rc;

use pallasql_core::debug_unreachable;
use pallasql_core::types::prelude::*;

use crate::algebra::Op;
use crate::algebra::iu::{IU, IURef};
use crate::codegen::Codegen;
use crate::parser::ast::Query;

/// Represents any SQL expression that can be evaluated.
///
/// Expressions form a tree structure for complex computations and predicates.
/// The same Expression type is used everywhere for simplicity, though it
/// transitions from parser-created to semantically-analyzed Expression.
#[derive(Debug, PartialEq)]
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
    /// Subquery after semantic analysis
    Operator(Box<Op>),
    /// Constant value of the given type after semantic analysis
    Const(Value, Type),
    /// Resolved column reference after semantic analysis
    IURef(IURef),
}

impl Hash for Expression {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        core::mem::discriminant(self).hash(state);
        match self {
            // Non resolved type
            Expression::Literal(_) | Expression::ColumnRef(_) | Expression::Subquery(_) => {
                unreachable!()
            }
            // Resolved type
            Expression::BinaryExpr(binary_expression) => binary_expression.hash(state),
            Expression::UnaryExpr(unary_expression) => unary_expression.hash(state),
            Expression::Operator(op) => op.hash(state),
            Expression::Const(value, _) => value.hash(state),
            Expression::IURef(iuref) => {
                iuref.name.hash(state);
                iuref.r#type.hash(state);
            }
        }
    }
}

impl Clone for Expression {
    fn clone(&self) -> Self {
        match self {
            Self::ColumnRef(arg0) => Self::ColumnRef(arg0.clone()),
            Self::Literal(arg0) => Self::Literal(arg0.clone()),
            Self::BinaryExpr(arg0) => Self::BinaryExpr(arg0.clone()),
            Self::UnaryExpr(arg0) => Self::UnaryExpr(arg0.clone()),
            Self::Subquery(arg0) => Self::Subquery(arg0.clone()),
            _ => unreachable!(),
        }
    }
}

impl Expression {
    // Whether producing this expression results in a temporary value
    pub fn temporary(&self) -> bool {
        match self {
            // Non resolved type
            Expression::Literal(_) | Expression::ColumnRef(_) | Expression::Subquery(_) => {
                unreachable!()
            }
            Expression::Operator(_) => false,
            Expression::BinaryExpr(_) => true,
            Expression::UnaryExpr(_) => true,
            Expression::Const(_, _) | Expression::IURef(_) => false,
        }
    }
    pub fn iuref(&self) -> IURef {
        match self {
            // Non resolved type
            Expression::Literal(_) | Expression::ColumnRef(_) | Expression::Subquery(_) => {
                unreachable!()
            }
            Expression::IURef(iuref) => iuref.clone(),
            // Expression::Operator(op) => unimplemented!("Subquery expression"),
            _ => IURef(Rc::new(IU {
                name: "expr".to_string(),
                r#type: self.result_type(),
            })),
        }
    }

    pub fn prepare(&mut self) -> Result<(), Box<dyn Error>> {
        match self {
            // Non resolved type
            Expression::Literal(_) | Expression::ColumnRef(_) | Expression::Subquery(_) => {
                unreachable!()
            }
            Expression::Operator(op) => op.prepare([].iter()),
            Expression::BinaryExpr(binary_expression) => {
                binary_expression.l.prepare()?;
                binary_expression.r.prepare()
            }
            Expression::UnaryExpr(unary_expression) => unary_expression.expr.prepare(),
            Expression::Const(_, _) | Expression::IURef(_) => Ok(()),
        }
    }

    /// Called after initial analysis so must be a resolved expression
    /// Returns the type that will result from this expression.
    /// For now not cached so might recalculate same types repeatedly
    pub fn result_type(&self) -> Type {
        match self {
            // Non resolved type
            Expression::Literal(_) | Expression::ColumnRef(_) | Expression::Subquery(_) => {
                unreachable!()
            }
            Expression::BinaryExpr(binary_expression) => binary_expression.result_type(),
            Expression::UnaryExpr(unary_expression) => unary_expression.result_type(),
            Expression::Const(_, r#type) => *r#type,
            Expression::IURef(iuref) => iuref.r#type,
            Expression::Operator(op) => {
                if let Op::ToExpr(to_expr) = &**op {
                    to_expr.iuref.r#type
                } else {
                    unreachable!()
                }
            }
        }
    }

    pub fn required_ius(&self) -> Vec<&IURef> {
        match self {
            Expression::BinaryExpr(binary_expression) => {
                let mut ius = binary_expression.l.required_ius();
                ius.extend(binary_expression.r.required_ius());
                ius
            }
            Expression::UnaryExpr(unary_expression) => unary_expression.expr.required_ius(),
            Expression::IURef(iuref) => vec![iuref],
            _ => vec![],
        }
    }

    pub fn unexpr(op: UnaryOperator, expr: Expression) -> Self {
        Self::UnaryExpr(Box::new(UnaryExpression { op, expr }))
    }
}

impl Expression {
    /// Generates code that reflects the expression tree.
    pub fn produce(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        match self {
            Expression::ColumnRef(_) | Expression::Literal(_) | Expression::Subquery(_) => {
                unreachable!()
            }
            Expression::BinaryExpr(binary_expression) => binary_expression.produce(codegen)?,
            Expression::UnaryExpr(unary_expression) => unary_expression.produce(codegen)?,
            Expression::Const(value, _) => {
                codegen.add_const(value);
                codegen.main.push(value.const_name());
            }
            Expression::IURef(iuref) => {
                codegen.main.push(iuref.as_var().to_string());
            }
            Expression::Operator(op) => op.produce(codegen)?,
        };
        
        codegen.main.push(".unref()".to_string());
        Ok(())
    }
}

/// Literal as written in the query, before semantic analysis.
#[derive(Clone, Debug, PartialEq, Hash)]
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
            Literal::Integer(s) | Literal::Text(s) | Literal::Bool(s) | Literal::Numeric(s) => s,
        }
    }
}

/// AST node for column identifiers (e.g., table.column or column).
#[derive(Debug, Clone, PartialEq, Hash)]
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
#[derive(Copy, Clone, Debug, PartialEq, Hash)]
pub enum BinaryOperator {
    /// Equality comparison (=)
    Eq,
    /// AND
    And,
}

impl BinaryOperator {
    pub fn is_comparison(&self) -> bool {
        matches!(self, Self::Eq)
    }

    /// Types must be valid
    pub fn evaluate(
        &self,
        (lv, lt): (Value, Type),
        (rv, rt): (Value, Type),
    ) -> Result<(Value, Type), Box<dyn Error>> {
        Ok(match self {
            BinaryOperator::Eq => {
                let value = match (lv, rv) {
                    (Value::Bool(v1), Value::Bool(v2)) => v1 == v2,
                    (Value::Integer(v1), Value::Integer(v2)) => v1 == v2,
                    (Value::Numeric(v1), Value::Numeric(v2)) => {
                        debug_assert_eq!(lt.precision(), rt.precision());
                        v1 == v2
                    }
                    (Value::Text(v1), Value::Text(v2)) => v1 == v2,
                    (Value::Timestamp(v1), Value::Timestamp(v2)) => v1 == v2,
                    (_, _) => unreachable!(),
                };
                (Value::Bool(Bool::new(value)), Type::new_bool())
            }
            BinaryOperator::And => {
                if let (Value::Bool(l), Value::Bool(r)) = (lv, rv) {
                    (Value::Bool(Bool::new(l.value && r.value)), Type::new_bool())
                } else {
                    // We should not get Boolean operations on non boolean values
                    unreachable!();
                }
            }
        })
    }
}

/// Binary expression combining two operands with an operator.
#[derive(Debug, Clone, PartialEq, Hash)]
pub struct BinaryExpression {
    /// Left operand
    pub l: Expression,
    /// Right operand
    pub r: Expression,
    /// Binary operator
    pub op: BinaryOperator,
}

impl BinaryExpression {
    pub fn produce(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        match self.op {
            BinaryOperator::Eq => {
                codegen.main.push("Bool { value: ".to_string());
                self.l.produce(codegen)?;
                codegen.main.push("==".to_string());
                self.r.produce(codegen)?;
                codegen.main.push("}".to_string());
            }
            BinaryOperator::And => {
                codegen.main.push("Bool { value: ".to_string());
                self.l.produce(codegen)?;
                codegen.main.push(".value &&".to_string());
                self.r.produce(codegen)?;
                codegen.main.push(".value }".to_string());
            }
        }
        Ok(())
    }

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

    #[allow(clippy::match_single_binding)]
    pub fn invert(&mut self) {
        // Change operators if not commutative (e.g >)
        match self.op {
            // Commutative Operators
            _ => (),
        }
        std::mem::swap(&mut self.l, &mut self.r);
    }

    pub fn result_type(&self) -> Type {
        match self.op {
            BinaryOperator::Eq | BinaryOperator::And => Type::new_bool(),
        }
    }

    pub fn implicit_casts(&self) -> Result<(Type, Type), Box<dyn Error>> {
        Ok(match self.op {
            // Implicit casts for comparisons
            // Kind of aggressive since they have to be about the same
            BinaryOperator::Eq => {
                let left_type = self.l.result_type();
                let right_type = self.r.result_type();

                // If types are equal, all is well
                if left_type == right_type {
                    return Ok((left_type, right_type));
                }

                let default = || match (left_type.r#type(), right_type.r#type()) {
                    // Different text types are all text
                    (Tag::Text, Tag::Text) => (left_type, right_type),
                    (Tag::Numeric, Tag::Numeric) => {
                        if left_type.scale() == right_type.scale() {
                            // Same scale can be easily compared
                            (left_type, right_type)
                        } else {
                            // Some kind of logic for dealing with different scales
                            if left_type.scale() > right_type.scale() {
                                let new_precision = right_type.precision()
                                    + (left_type.scale() - right_type.scale()) as u32;
                                (
                                    left_type,
                                    Type::new_numeric(new_precision, left_type.scale()),
                                )
                            } else {
                                let new_precision = left_type.precision()
                                    + (right_type.scale() - left_type.scale()) as u32;
                                (
                                    Type::new_numeric(new_precision, right_type.scale()),
                                    right_type,
                                )
                            }
                        }
                    }
                    // If left type is text, cast it to right
                    // If right type is numeric cast left to numeric
                    (Tag::Text, _) | (_, Tag::Numeric) => (right_type, right_type),
                    _ => (left_type, left_type),
                };

                // Otherwise types are not exactly the same
                match (&self.l, &self.r) {
                    (
                        Expression::Literal(_) | Expression::ColumnRef(_) | Expression::Subquery(_),
                        _,
                    )
                    | (
                        _,
                        Expression::Literal(_) | Expression::ColumnRef(_) | Expression::Subquery(_),
                    ) => unreachable!(),
                    (Expression::IURef(_), Expression::IURef(_)) => default(),
                    (_, Expression::IURef(_)) => unreachable!(),
                    // If only one is IURef simply cast right to it
                    (Expression::IURef(_), _) => (left_type, left_type),
                    (_, _) => default(),
                }
            }

            // Boolean operations
            BinaryOperator::And => (Type::new_bool(), Type::new_bool()),
        })
    }
}

impl From<BinaryExpression> for Expression {
    /// Converts a BinaryExpression into an Expression::BinaryExpr variant.
    fn from(value: BinaryExpression) -> Self {
        Self::BinaryExpr(Box::new(value))
    }
}

/// Unary operators supported in expressions.
#[derive(Copy, Clone, Debug, PartialEq, Hash)]
pub enum UnaryOperator {
    /// -
    Neg,
    /// +
    Pos,
    /// Cast into type
    Cast(Type),
}

impl UnaryOperator {
    pub fn evaluate(&self, (v, t): (Value, Type)) -> Result<(Value, Type), Box<dyn Error>> {
        Ok(match self {
            UnaryOperator::Neg => match v {
                Value::Integer(mut integer) => {
                    integer.value = -integer.value;
                    (Value::Integer(integer), t)
                }
                Value::Numeric(mut numeric) => {
                    numeric.value = -numeric.value;
                    (Value::Numeric(numeric), t)
                }
                _ => Err(format!("operator -({}) not valid", t.type_name()))?,
            },
            UnaryOperator::Pos => match v {
                Value::Integer(integer) => (Value::Integer(integer), t),
                Value::Numeric(numeric) => (Value::Numeric(numeric), t),
                _ => Err(format!("operator +({}) not valid", t.type_name()))?,
            },
            UnaryOperator::Cast(to_type) => (v.cast(t, *to_type)?, *to_type),
        })
    }
}

/// Unary expression one operand with an operator.
#[derive(Debug, Clone, PartialEq, Hash)]
pub struct UnaryExpression {
    /// Binary operator
    pub op: UnaryOperator,
    /// Operand
    pub expr: Expression,
}

impl UnaryExpression {
    pub fn produce(&self, codegen: &mut Codegen) -> Result<(), Box<dyn Error>> {
        match self.op {
            UnaryOperator::Neg => match self.expr.result_type().r#type() {
                Tag::Integer => {
                    codegen.main.push("Integer { value: ".to_string());
                    self.expr.produce(codegen)?;
                    codegen.main.push(".value * -1 }".to_string());
                }
                Tag::Numeric => {
                    codegen.main.push("Numeric { value: ".to_string());
                    self.expr.produce(codegen)?;
                    codegen.main.push(".value * -1 }".to_string());
                }
                _ => debug_unreachable!(),
            },
            UnaryOperator::Pos => self.expr.produce(codegen)?,
            UnaryOperator::Cast(to_type) => {
                codegen.main.push("((".to_string());
                self.expr.produce(codegen)?;
                codegen.main.push(format!(
                    ").cast_to_{}({}, {}).unwrap())",
                    to_type.type_name(),
                    self.expr.result_type().r#gen(),
                    to_type.r#gen()
                ));
            }
        }

        Ok(())
    }

    /// Creates a new Unary expression and wraps it in an Expression.
    #[allow(clippy::new_ret_no_self)]
    pub fn new(op: UnaryOperator, expr: Expression) -> Result<Expression, Box<dyn Error>> {
        Ok(Expression::from(UnaryExpression { expr, op }))
    }

    pub fn result_type(&self) -> Type {
        match self.op {
            UnaryOperator::Pos | UnaryOperator::Neg => self.expr.result_type(),
            UnaryOperator::Cast(t) => t,
        }
    }
}

impl From<UnaryExpression> for Expression {
    /// Converts a UnaryExpression into an Expression::UnaryExpr variant.
    fn from(value: UnaryExpression) -> Self {
        Self::UnaryExpr(Box::new(value))
    }
}

impl From<Box<UnaryExpression>> for Expression {
    /// Converts a UnaryExpression into an Expression::UnaryExpr variant.
    fn from(value: Box<UnaryExpression>) -> Self {
        Self::UnaryExpr(value)
    }
}
