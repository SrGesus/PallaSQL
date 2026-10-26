use std::error::Error;

use crate::types::{TypeTrait as _, prelude::*};
use crate::types::{Tag, Type};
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
}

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

        assert_eq!(Value::input("42", Type::new_integer()).unwrap(), Value::Integer(Integer::new(42)));
        Value::input("forty-two", Type::new_integer()).unwrap_err();
    }
}
