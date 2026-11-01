use std::error::Error;

use crate::types::{Tag, Type};
use crate::types::{TypeTrait, prelude::*};
use crate::util::io::Output;

/// A value of any type, e.g., for constants in expressions.
///
/// The value does not store its type, which is needed to interpret it, e.g., the scale of a Numeric.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Bool(Bool),
    Integer(Integer),
    Numeric(Numeric),
    Text(Text),
    Timestamp(Timestamp),
}

impl Value {
    /// Parses a string into a value of the given type.
    pub fn input(s: &str, r#type: Type) -> Result<Self, Box<dyn Error>> {
        Ok(match r#type.r#type() {
            Tag::Bool => Value::Bool(Bool::input(s, r#type)?),
            Tag::Integer => Value::Integer(Integer::input(s, r#type)?),
            Tag::Numeric => Value::Numeric(Numeric::input(s, r#type)?),
            Tag::Char | Tag::Text | Tag::VarChar => Value::Text(Text::input(s, r#type)?),
            Tag::Timestamp => Value::Timestamp(Timestamp::input(s, r#type)?),
        })
    }

    /// Writes the value to the output writer.
    pub fn output(&self, r#type: Type, writer: &mut Output) -> std::io::Result<()> {
        match self {
            Value::Bool(v) => v.output(r#type, writer),
            Value::Integer(v) => v.output(r#type, writer),
            Value::Numeric(v) => v.output(r#type, writer),
            Value::Text(v) => v.output(r#type, writer),
            Value::Timestamp(v) => v.output(r#type, writer),
        }
    }

    /// Casts value into another value type
    pub fn cast(self, from_type: Type, to_type: Type) -> Result<Value, Box<dyn Error>> {
        Ok(match self {
            Value::Bool(bool) => bool.cast_to_value(to_type),
            Value::Integer(integer) => integer.cast_to_value(to_type),
            Value::Numeric(numeric) => numeric.cast_to_value(from_type, to_type),
            Value::Text(text) => text.cast_to_value(to_type),
            Value::Timestamp(timestamp) => timestamp.cast_to_value(to_type),
        }
        .map_err(|v| {
            // Pretty error and all
            format!(
                "Could not convert {} \"{}\" to {}",
                v.type_name(),
                VT(v, from_type),
                to_type.type_name()
            )
        })?)
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Bool(_) => Bool::type_name(),
            Value::Integer(_) => Integer::type_name(),
            Value::Numeric(_) => Numeric::type_name(),
            Value::Text(_) => Text::type_name(),
            Value::Timestamp(_) => Timestamp::type_name(),
        }
    }
}

pub struct VT(pub Value, pub Type);

impl std::fmt::Display for VT {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0 {
            Value::Bool(bool) => Ok(bool.output_fmt(self.1, f)?),
            Value::Integer(integer) => Ok(integer.output_fmt(self.1, f)?),
            Value::Numeric(numeric) => Ok(numeric.output_fmt(self.1, f)?),
            Value::Text(text) => Ok(text.output_fmt(self.1, f)?),
            Value::Timestamp(timestamp) => Ok(timestamp.output_fmt(self.1, f)?),
        }
    }
}

// // Owned transmutation
// impl ToType for Value {
//     fn to_type<T: TypeTrait>(self, _type: Type) -> T {
//         match self {
//             Value::Bool(bool) => bool.transmute(),
//             Value::Integer(integer) => integer.transmute(),
//             Value::Numeric(numeric) => numeric.transmute(),
//             Value::Text(text) => text.transmute(),
//             Value::Timestamp(timestamp) => timestamp.transmute(),
//         }
//     }
// }

// // Casting & Cloning
// impl ToType for &Value {
//     fn to_type<T: TypeTrait>(self, r#type: Type) -> T {
//         match self {
//             Value::Bool(bool) => bool.to_type(r#type),
//             Value::Integer(integer) => integer.to_type(r#type),
//             Value::Numeric(numeric) => numeric.to_type(r#type),
//             Value::Text(text) => text.to_type(r#type),
//             Value::Timestamp(timestamp) => timestamp.to_type(r#type),
//         }
//     }
// }

// Casting
// impl<'a> AsType<'a> for &'a Value {
//     fn as_type<T: TypeTrait>(&self) -> &'a T {
//         match self {
//             Value::Bool(bool) => bool.as_type(),
//             Value::Integer(integer) => integer.as_type(),
//             Value::Numeric(numeric) => numeric.as_type(),
//             Value::Text(text) => text.as_type(),
//             Value::Timestamp(timestamp) => timestamp.as_type(),
//         }
//     }
// }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_input_output() {
        for (s, t) in [
            ("true", Type::new_bool()),
            ("-42", Type::new_integer()),
            ("12.34", Type::new_numeric(4, 2)),
            ("hello world", Type::new_text()),
            ("ab", Type::new_char(2)),
            ("hello", Type::new_varchar(8)),
            ("161", Type::new_timestamp()),
        ] {
            output_eq!(Value::input(s, t).unwrap(), t, s);
        }

        assert_eq!(
            Value::input("42", Type::new_integer()).unwrap(),
            Value::Integer(Integer::new(42))
        );
        Value::input("forty-two", Type::new_integer()).unwrap_err();
    }
}
