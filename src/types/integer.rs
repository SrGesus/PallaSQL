use std::error::Error;
use std::io::Write;

use crate::types::prelude::*;
use crate::types::value::Value;
use crate::types::{Tag, Type, TypeTrait};
use crate::util::io::Output;

/// 32-bit signed integer type.
///
/// Has the same ABI as the underlying `i32`, e.g., for passing values to and from generated code.
#[derive(Copy, Clone, Debug, Eq, Hash, PartialEq, Ord, PartialOrd)]
#[repr(transparent)]
pub struct Integer {
    /// The underlying 32-bit signed integer value
    pub value: i32,
}

impl Integer {
    /// Creates a new Integer from an i32 value.
    pub fn new(value: i32) -> Self {
        Self { value }
    }

    /// Try to cast self into to_type and if that fails give self back as a value
    pub fn cast_to_value(self, to_type: Type) -> Result<Value, Value> {
        let a = |_| Value::Integer(self);
        Ok(match to_type.r#type() {
            Tag::Bool => Value::Bool(Bool::new(self.value != 0)),
            Tag::Integer => Value::Integer(self),
            Tag::Numeric => Value::Numeric(self.to_numeric(to_type).map_err(a)?),
            Tag::Char | Tag::VarChar | Tag::Text => {
                Value::Text(Text::input(&format!("{}", self.value), to_type).map_err(a)?)
            }
            Tag::Timestamp => Err(Value::Integer(self))?,
        })
    }
}

impl TypeTrait for Integer {
    #[hotpath::measure]
    /// Parses a string into an Integer.
    fn input(r#in: &str, r#type: Type) -> Result<Self, Box<dyn Error>> {
        debug_assert_eq!(r#type.r#type(), Tag::Integer);

        Ok(Self {
            value: r#in.parse::<i32>()?,
        })
    }

    /// Writes an Integer to the output writer.
    fn output(&self, r#type: Type, writer: &mut Output) -> std::io::Result<()> {
        assert_eq!(r#type.r#type(), Tag::Integer);
        write!(writer, "{}", self.value)
    }

    fn output_fmt(&self, r#type: Type, writer: &mut std::fmt::Formatter) -> std::fmt::Result {
        assert_eq!(r#type.r#type(), Tag::Integer);
        write!(writer, "{}", self.value)
    }

    fn matches_tag(tag: Tag) -> bool {
        matches!(tag, Tag::Integer)
    }

    fn type_name() -> &'static str {
        "Integer"
    }
}

impl std::ops::Add for Integer {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            value: self.value.wrapping_add(other.value),
        }
    }
}

impl std::ops::AddAssign for Integer {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl std::ops::Sub for Integer {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self {
            value: self.value.wrapping_sub(other.value),
        }
    }
}

impl std::ops::SubAssign for Integer {
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl std::ops::Mul for Integer {
    type Output = Self;

    fn mul(self, other: Self) -> Self {
        Self {
            value: self.value.wrapping_mul(other.value),
        }
    }
}

impl std::ops::MulAssign for Integer {
    fn mul_assign(&mut self, rhs: Self) {
        *self = *self * rhs;
    }
}

impl std::ops::Div for Integer {
    type Output = Self;

    fn div(self, other: Self) -> Self {
        Self {
            value: self.value.wrapping_div(other.value),
        }
    }
}

impl std::ops::DivAssign for Integer {
    fn div_assign(&mut self, rhs: Self) {
        *self = *self / rhs;
    }
}

impl Integer {
    /// Converts this Integer to a Numeric with the given type specification.
    pub fn to_numeric(&self, r#type: Type) -> Result<Numeric, Box<dyn Error>> {
        Numeric::input(&self.value.to_string(), r#type)
    }
}

impl From<Integer> for i32 {
    fn from(value: Integer) -> Self {
        value.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_input() {
        let r#type = Type::new_integer();

        let i = Integer::input("123", r#type).unwrap();
        output_eq!(i, r#type, "123");

        Integer::input("0x10", r#type).unwrap_err();
    }

    #[test]
    fn test_add() {
        let r#type = Type::new_integer();
        let i1 = Integer::input("10", r#type).unwrap();
        let i2 = Integer::input("17", r#type).unwrap();
        output_eq!(i1 + i2, r#type, "27");
    }

    #[test]
    fn test_sub() {
        let r#type = Type::new_integer();
        let i1 = Integer::input("10", r#type).unwrap();
        let i2 = Integer::input("17", r#type).unwrap();
        output_eq!(i1 - i2, r#type, "-7");
    }

    #[test]
    fn test_mul() {
        let r#type = Type::new_integer();
        let i1 = Integer::input("10", r#type).unwrap();
        let i2 = Integer::input("17", r#type).unwrap();
        output_eq!(i1 * i2, r#type, "170");
    }

    #[test]
    fn test_div() {
        let r#type = Type::new_integer();
        let i1 = Integer::input("99", r#type).unwrap();
        let i2 = Integer::input("11", r#type).unwrap();
        output_eq!(i1 / i2, r#type, "9");
    }
}
