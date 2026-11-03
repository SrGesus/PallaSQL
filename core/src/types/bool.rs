use std::error::Error;

use crate::types::prelude::*;

#[macro_export]
macro_rules! write_Bool {
    ($writer:expr, $bool:expr, $type:expr) => {{
        use $crate::types::Tag;
        assert_eq!($type.r#type(), Tag::Bool);
        write!($writer, "{}", $bool.value)
    }};
}

/// Boolean type.
///
/// Has the same ABI as the underlying `bool`, e.g., for passing values to and from generated code.
#[derive(Copy, Clone, Debug, Eq, Hash, PartialEq, Ord, PartialOrd)]
#[repr(transparent)]
pub struct Bool {
    /// The underlying boolean value
    pub value: bool,
}

impl Bool {
    /// Creates a new Bool from a bool value.
    pub fn new(value: bool) -> Self {
        Self { value }
    }
}

impl From<Bool> for bool {
    fn from(value: Bool) -> Self {
        value.value
    }
}

impl TypeTrait for Bool {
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
    fn output(&self, r#type: Type, writer: &mut impl std::io::Write) -> std::io::Result<()> {
        write_Bool!(writer, self, r#type)
    }

    fn output_fmt(&self, r#type: Type, writer: &mut core::fmt::Formatter) -> std::fmt::Result {
        write_Bool!(writer, self, r#type)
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
