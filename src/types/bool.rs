use std::error::Error;
use std::io::Write;
use std::ops::Deref;

use crate::types::prelude::*;

use crate::types::value::Value;
use crate::types::{Tag, Type, TypeTrait};
use crate::util::io::Output;

/// Boolean type.
///
/// Has the same ABI as the underlying `bool`, e.g., for passing values to and from generated code.
#[derive(Copy, Clone, Debug, Eq, Hash, PartialEq, Ord, PartialOrd)]
#[repr(transparent)]
pub struct Bool {
    /// The underlying boolean value
    value: bool,
}

impl Bool {
    /// Creates a new Bool from a bool value.
    pub fn new(value: bool) -> Self {
        Self { value }
    }

    /// Try to cast self into to_type and if that fails give self back as a value
    pub fn cast_to_value(self, to_type: Type) -> Result<Value, Value> {
        let ss = |_| Value::Bool(self);
        let value = match to_type.r#type() {
            Tag::Bool => Value::Bool(self),
            Tag::Integer => Value::Integer(Integer::new(if self.value { 1 } else { 0 })),
            Tag::Numeric => Value::Numeric(
                Numeric::input(if self.value { "1" } else { "0" }, to_type).map_err(ss)?,
            ),
            Tag::Text | Tag::Char | Tag::VarChar => Value::Text(
                Text::input(if self.value { "true" } else { "false" }, to_type).map_err(ss)?,
            ),
            Tag::Timestamp => Err(Value::Bool(self))?,
        };
        Ok(value)
    }
}

impl From<Bool> for bool {
    fn from(value: Bool) -> Self {
        value.value
    }
}

impl Deref for Bool {
    type Target = bool;

    fn deref(&self) -> &Self::Target {
        &self.value
    }
}

impl TypeTrait for Bool {
    #[hotpath::measure]
    /// Parses a string into a Bool.
    ///
    /// Accepts true/false, t/f, yes/no, y/n, and 1/0 like PostgreSQL, ignoring case and surrounding whitespace.
    fn input(r#in: &str, r#type: Type) -> Result<Self, Box<dyn Error>> {
        debug_assert_eq!(r#type.r#type(), Tag::Bool);

        let value = match r#in.trim().to_ascii_lowercase().as_str() {
            "true" | "t" | "yes" | "y" | "1" => true,
            "false" | "f" | "no" | "n" | "0" => false,
            _ => return Err(format!("invalid input syntax for type boolean: \"{}\"", r#in).into()),
        };

        Ok(Self { value })
    }

    /// Writes a Bool to the output writer.
    fn output(&self, r#type: Type, writer: &mut Output) -> std::io::Result<()> {
        assert_eq!(r#type.r#type(), Tag::Bool);
        write!(writer, "{}", self.value)
    }

    fn output_fmt(&self, r#type: Type, writer: &mut core::fmt::Formatter) -> std::fmt::Result {
        assert_eq!(r#type.r#type(), Tag::Bool);
        write!(writer, "{}", self.value)
    }

    fn matches_tag(tag: Tag) -> bool {
        matches!(tag, Tag::Bool)
    }

    fn type_name() -> &'static str {
        "Bool"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_input() {
        let r#type = Type::new_bool();

        let b = Bool::input("true", r#type).unwrap();
        assert!(b.value);
        output_eq!(b, r#type, "true");

        let b = Bool::input("false", r#type).unwrap();
        assert!(!b.value);
        output_eq!(b, r#type, "false");

        for s in ["t", "TRUE", "True", "yes", "Y", "1", "  true  "] {
            assert!(Bool::input(s, r#type).unwrap().value, "{s:?}");
        }
        for s in ["f", "FALSE", "False", "no", "N", "0", "\tfalse\n"] {
            assert!(!Bool::input(s, r#type).unwrap().value, "{s:?}");
        }

        for s in ["0x10", "", "tru", "yess", "2", "on"] {
            Bool::input(s, r#type).unwrap_err();
        }
    }
}
