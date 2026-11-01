use std::error::Error;
use std::io::Write;

use crate::types::prelude::*;
use crate::types::value::VT;
use crate::types::{Tag, Type, TypeTrait};
use crate::util::io::Output;

/// Timestamp type for storing date/time values.
///
/// Has the same ABI as the underlying `i64`, e.g., for passing values to and from generated code.
#[derive(Copy, Clone, Debug, Eq, Hash, PartialEq, Ord, PartialOrd)]
#[repr(transparent)]
pub struct Timestamp {
    /// The underlying timestamp value
    value: i64,
}

impl Timestamp {
    /// Creates a new Timestamp from an i64 value.
    pub fn new(value: i64) -> Self {
        Self { value }
    }

    pub fn cast_to_value(self, to_type: Type) -> Result<Value, Value> {
        Ok(match to_type.r#type() {
            Tag::Char | Tag::VarChar | Tag::Text => Value::Text(
                Text::input(
                    &format!("{}", VT(Value::Timestamp(self), Type::new_timestamp())),
                    to_type,
                )
                .map_err(|_| Value::Timestamp(self))?,
            ),
            Tag::Timestamp => Value::Timestamp(self),
            _ => Err(Value::Timestamp(self))?,
        })
    }
}

impl TypeTrait for Timestamp {
    #[hotpath::measure]
    /// Parses a string into a Timestamp.
    fn input(r#in: &str, r#type: Type) -> Result<Self, Box<dyn Error>> {
        debug_assert_eq!(r#type.r#type(), Tag::Timestamp);

        Ok(Self {
            value: r#in.parse::<i64>()?,
        })
    }

    /// Writes a Timestamp to the output writer.
    fn output(&self, r#type: Type, writer: &mut Output) -> std::io::Result<()> {
        assert_eq!(r#type.r#type(), Tag::Timestamp);
        write!(writer, "{}", self.value)
    }

    fn output_fmt(&self, r#type: Type, writer: &mut std::fmt::Formatter) -> std::fmt::Result {
        assert_eq!(r#type.r#type(), Tag::Timestamp);
        write!(writer, "{}", self.value)
    }

    fn matches_tag(tag: Tag) -> bool {
        matches!(tag, Tag::Timestamp)
    }

    fn type_name() -> &'static str {
        "Timestamp"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_input() {
        let r#type = Type::new_timestamp();

        let t = Timestamp::input("161", r#type).unwrap();
        output_eq!(t, r#type, "161");

        Timestamp::input("hello world!", r#type).unwrap_err();
    }
}
