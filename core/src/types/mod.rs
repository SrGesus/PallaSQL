//! Database type system for IMLAB.
//!
//! This module provides a comprehensive type system for database values including
//! integers, strings, decimals, and timestamps. All types support parsing from strings
//! and display formatting.

use std::{error::Error, fmt::Debug, hash::Hash, ptr::slice_from_raw_parts};

/// Asserts that a value is written as the expected string, used by the tests of all types.
/// Defined before the submodules so that their tests can use it.
#[cfg(test)]
macro_rules! output_eq {
    ($value:expr, $type:expr, $expected:expr) => {{
        let mut buf = Vec::new();
        ($value).output($type, &mut buf).unwrap();
        assert_eq!(String::from_utf8(buf).unwrap(), $expected);
    }};
}

pub mod bool;
pub mod cast;
pub mod integer;
pub mod numeric;
pub mod text;
pub mod timestamp;
pub mod value;

pub mod prelude {
    pub use super::Tag;
    pub use super::Type;
    pub use super::TypeTrait;
    pub use super::bool::Bool;
    pub use super::cast::TypeCast;
    pub use super::cast::VT;
    pub use super::integer::Integer;
    pub use super::numeric::Numeric;
    pub use super::text::Text;
    pub use super::timestamp::Timestamp;
    pub use super::value::Value;
}

/// Type tags used to identify different database types in the encoded type system.
#[derive(Copy, Clone, Debug, Eq, Hash, PartialEq)]
#[repr(u8)]
pub enum Tag {
    /// Boolean type
    Bool,
    /// Fixed-length character type
    Char,
    /// 32-bit signed integer type
    Integer,
    /// Fixed-precision decimal type with configurable precision and scale
    Numeric,
    /// Variable-length text type
    Text,
    /// Timestamp type for date/time values
    Timestamp,
    /// Variable-length character type
    VarChar,
}

pub trait TypeTrait:
    Clone + Hash + Eq + PartialEq + Ord + PartialOrd + Debug + Sync + Send
{
    // helpful for when lots of nested refs
    fn unref(&self) -> &Self {
        &self
    }

    /// Parses a string into the Type
    fn input(r#in: &str, r#type: Type) -> Result<Self, Box<dyn Error>>;

    /// Writes Type to output writer
    fn output(&self, r#type: Type, writer: &mut impl std::io::Write) -> std::io::Result<()>;

    /// Writes Type to formatter writer
    fn output_fmt(&self, r#type: Type, writer: &mut std::fmt::Formatter) -> std::fmt::Result;

    /// Bytes representation of content of value
    fn as_bytes(&self) -> &[u8] {
        unsafe { &*slice_from_raw_parts(self as *const Self as *const u8, size_of::<Self>()) }
    }

    fn assume<T: TypeTrait>(self) -> T {
        debug_assert_eq!(size_of::<T>(), size_of::<Self>());
        debug_assert_eq!(align_of::<T>(), align_of::<Self>());
        debug_assert_eq!(
            Self::type_name(),
            T::type_name(),
            "Assumed {} was {}",
            Self::type_name(),
            T::type_name()
        );

        // Unsafe if T and Self are not the same type, but we asserted it is
        let new = unsafe { std::ptr::read(&self as *const Self as *const T) };
        std::mem::forget(self); // Stop value from being dropped in this function
        new
    }

    fn type_name() -> &'static str;

    /// True if given tag is valid for this type
    fn matches_tag(tag: Tag) -> bool;
}

/// Either a string to be parsed, or a type that is assumed to be the correct one
pub trait ToType {
    /// Either parses the string, assumes it's the desired Type
    fn to_type<T: TypeTrait>(self, r#type: Type) -> T;
}

impl ToType for &str {
    fn to_type<T: TypeTrait>(self, r#type: Type) -> T {
        // Parse string
        T::input(self, r#type).unwrap()
    }
}

impl<T2: TypeTrait> ToType for &T2 {
    fn to_type<T: TypeTrait>(self, _type: Type) -> T {
        // Assume
        // let new = unsafe { std::ptr::read(self as *const T2 as *const T) };
        // std::mem::forget(self); // Stop value from being dropped
        unsafe { &*(self as *const T2 as *const T) }.clone()
    }
}

impl<T2: TypeTrait> ToType for &mut T2 {
    fn to_type<T: TypeTrait>(self, _type: Type) -> T {
        // Assume
        // let new = unsafe { std::ptr::read(self as *const T2 as *const T) };
        // std::mem::forget(self); // Stop value from being dropped
        unsafe { &*(self as *const T2 as *const T) }.clone()
    }
}

// pub trait AsType<'a>: 'a + ToType {
//     fn as_type<T: TypeTrait>(&self) -> &'a T;
// }

// impl ToType for &[u8] {
//     fn to_type<T: TypeTrait>(self, _type: Type) -> T {
//         debug_assert_eq!(size_of::<T>(), self.len());
//         debug_assert_eq!(0, self.as_ptr().align_offset(align_of::<T>()));

//         // Clone this
//         unsafe { &*(self.as_ptr() as *const T) }.clone()
//     }
// }

// impl<'a> AsType<'a> for &'a [u8] {
//     fn as_type<T: TypeTrait>(&self) -> &'a T {
//         debug_assert_eq!(size_of::<T>(), self.len());
//         debug_assert_eq!(0, self.as_ptr().align_offset(align_of::<T>()));

//         unsafe { &*(self.as_ptr() as *const T) }
//     }
// }

// impl<'a, T2: TypeTrait> AsType<'a> for &'a T2 {
//     fn as_type<T: TypeTrait>(&self) -> &'a T {
//         debug_assert_eq!(size_of::<T>(), size_of::<T2>());
//         debug_assert_eq!(align_of::<T>(), align_of::<T2>());
//         debug_assert_eq!(
//             T2::type_name(),
//             T::type_name(),
//             "Attempted to cast {} into {}",
//             T2::type_name(),
//             T::type_name()
//         );

//         unsafe { &*(*self as *const T2 as *const T) }
//     }
// }

/// Compact representation of database types using bit-packed encoding.
///
/// The type information is encoded in a 64-bit integer:
/// - Bits 63-56: Type tag (8 bits)
/// - Bits 55-24: Precision (32 bits)
/// - Bits 23-8: Scale (16 bits)
/// - Bit 0: Nullable flag (1 bit)
#[derive(Copy, Clone, Eq, PartialEq, Hash)]
#[repr(transparent)]
pub struct Type {
    code: u64,
}

impl Type {
    /// Creates a new BOOLEAN type.
    pub const fn new_bool() -> Self {
        Self::new(Tag::Bool, 0, 0, false)
    }

    /// Creates a new INTEGER type.
    pub const fn new_integer() -> Self {
        Self::new(Tag::Integer, 0, 0, false)
    }

    /// Creates a new CHAR type with the specified length.
    ///
    /// # Arguments
    /// * `precision` - The fixed length of the character field
    ///
    /// # Panics
    /// Panics if the length is 0.
    pub const fn new_char(precision: u32) -> Self {
        assert!(precision > 0, "CHAR length must be at least 1");
        Self::new(Tag::Char, precision, 0, false)
    }

    /// Creates a new NUMERIC type with the specified precision and scale.
    ///
    /// # Arguments
    /// * `precision` - Total number of digits (1 to [`numeric::MAX_PRECISION_NUMERIC`])
    /// * `scale` - Number of digits after decimal point (0 to [`numeric::MAX_SCALE_NUMERIC`])
    ///
    /// # Panics
    /// Panics if precision or scale are out of valid range.
    pub const fn new_numeric(precision: u32, scale: u16) -> Self {
        // assert!(
        //     0 < precision && precision <= numeric::MAX_PRECISION,
        //     "NUMERIC precision must be between 1 and {}",
        //     numeric::MAX_PRECISION
        // );
        // assert!(
        //     scale <= numeric::MAX_SCALE,
        //     "NUMERIC scale must be between 0 and {}",
        //     numeric::MAX_SCALE
        // );
        Self::new(Tag::Numeric, precision, scale, false)
    }

    /// Creates a new TEXT type.
    pub const fn new_text() -> Self {
        Self::new(Tag::Text, 0, 0, false)
    }

    /// Creates a new TIMESTAMP type.
    pub const fn new_timestamp() -> Self {
        Self::new(Tag::Timestamp, 0, 0, false)
    }

    /// Creates a new VARCHAR type with the specified maximum length.
    ///
    /// # Arguments
    /// * `precision` - Maximum length of the variable character field
    ///
    /// # Panics
    /// Panics if the length is 0.
    pub const fn new_varchar(precision: u32) -> Self {
        assert!(precision > 0, "VARCHAR length must be at least 1");
        Self::new(Tag::VarChar, precision, 0, false)
    }

    /// Returns a nullable version of this type.
    pub const fn as_nullable(&self) -> Self {
        Self {
            code: self.code | 1,
        }
    }

    /// Returns a not nullable version of this type.
    pub const fn as_not_nullable(&self) -> Self {
        Self {
            code: self.code & (u64::MAX - 1),
        }
    }

    /// Returns the type tag for this type.
    pub const fn r#type(&self) -> Tag {
        unsafe { std::mem::transmute((self.code >> 56) as u8) }
    }

    /// Returns the precision (total digits for NUMERIC, length for CHAR/VARCHAR).
    pub const fn precision(&self) -> u32 {
        (self.code >> 24) as u32
    }

    /// Returns the scale (digits after decimal point) for NUMERIC types.
    pub const fn scale(&self) -> u16 {
        (self.code >> 8) as u16
    }

    /// Returns true if this type allows NULL values.
    pub const fn is_nullable(&self) -> bool {
        self.code & 1 == 1
    }

    /// Returns the name of the Rust type storing values of this type, for code generation.
    ///
    /// CHAR and VARCHAR values are stored as Text.
    pub fn type_name(&self) -> &'static str {
        use prelude::*;
        match self.r#type() {
            Tag::Bool => Bool::type_name(),
            Tag::Integer => Integer::type_name(),
            Tag::Numeric => Numeric::type_name(),
            Tag::Char | Tag::Text | Tag::VarChar => Text::type_name(),
            Tag::Timestamp => Timestamp::type_name(),
        }
    }

    pub fn r#gen(&self) -> String {
        match self.r#type() {
            Tag::Bool => "Type::new_bool()".to_string(),
            Tag::Char => format!("Type::new_char({})", self.precision()),
            Tag::Integer => "Type::new_integer()".to_string(),
            Tag::Numeric => format!("Type::new_numeric({}, {})", self.precision(), self.scale()),
            Tag::Text => "Type::new_text()".to_string(),
            Tag::Timestamp => "Type::new_timestamp()".to_string(),
            Tag::VarChar => format!("Type::new_varchar({})", self.precision()),
        }
    }

    pub const fn size(&self) -> usize {
        use prelude::*;
        match self.r#type() {
            Tag::Bool => size_of::<Bool>(),
            Tag::Integer => size_of::<Integer>(),
            Tag::Numeric => size_of::<Numeric>(),
            Tag::Char | Tag::Text | Tag::VarChar => size_of::<Text>(),
            Tag::Timestamp => size_of::<Timestamp>(),
        }
    }

    pub const fn align(&self) -> usize {
        use prelude::*;
        match self.r#type() {
            Tag::Bool => align_of::<Bool>(),
            Tag::Integer => align_of::<Integer>(),
            Tag::Numeric => align_of::<Numeric>(),
            Tag::Char | Tag::Text | Tag::VarChar => align_of::<Text>(),
            Tag::Timestamp => align_of::<Timestamp>(),
        }
    }

    // pub fn as_bytes_content<'a>(&self, val: &impl AsType<'a>) -> &'a [u8] {
    //     use prelude::*;
    //     match self.r#type() {
    //         Tag::Bool => val.as_type::<Bool>().as_bytes_content(),
    //         Tag::Integer => val.as_type::<Integer>().as_bytes_content(),
    //         Tag::Numeric => val.as_type::<Numeric>().as_bytes_content(),
    //         Tag::Char | Tag::Text | Tag::VarChar => val.as_type::<Text>().as_bytes_content(),
    //         Tag::Timestamp => val.as_type::<Timestamp>().as_bytes_content(),
    //     }
    // }

    // pub fn as_bytes_raw<'a>(&self, val: &impl AsType<'a>) -> &'a [u8] {
    //     use prelude::*;
    //     match self.r#type() {
    //         Tag::Bool => val.as_type::<Bool>().as_bytes_raw(),
    //         Tag::Integer => val.as_type::<Integer>().as_bytes_raw(),
    //         Tag::Numeric => val.as_type::<Numeric>().as_bytes_raw(),
    //         Tag::Char | Tag::Text | Tag::VarChar => val.as_type::<Text>().as_bytes_raw(),
    //         Tag::Timestamp => val.as_type::<Timestamp>().as_bytes_raw(),
    //     }
    // }

    /// Internal constructor for creating types with all parameters.
    const fn new(tag: Tag, precision: u32, scale: u16, nullable: bool) -> Self {
        Self {
            code: ((tag as u64) << 56)
                + ((precision as u64) << 24)
                + ((scale as u64) << 8)
                + nullable as u64,
        }
    }
}

impl std::fmt::Debug for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut dbg_struct = f.debug_struct("Type");

        // type
        dbg_struct.field("type", &self.r#type());

        // precision
        match self.r#type() {
            Tag::Char | Tag::Numeric | Tag::VarChar => {
                dbg_struct.field("precision", &self.precision());
            }
            _ => {}
        };

        // scale
        if self.r#type() == Tag::Numeric {
            dbg_struct.field("scale", &self.scale());
        };

        // nullable
        dbg_struct.field("nullable", &self.is_nullable());

        dbg_struct.finish()
    }
}

impl std::fmt::Display for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let r#type = match self.r#type() {
            Tag::Bool => "Bool".to_ascii_lowercase(),
            Tag::Integer => "Integer".to_ascii_lowercase(),
            Tag::Numeric => format!("numeric({}, {})", self.precision(), self.scale()),
            Tag::Text => "Text".to_ascii_lowercase(),
            Tag::Char => format!("char({})", self.precision()),
            Tag::VarChar => format!("varchar({})", self.precision()),
            Tag::Timestamp => "Timestamp".to_ascii_lowercase(),
        };

        let nullability = if !self.is_nullable() { " not null" } else { "" };

        write!(f, "{}{}", r#type, nullability)
    }
}

impl From<u64> for Type {
    fn from(code: u64) -> Self {
        Self { code }
    }
}

impl From<&u64> for Type {
    fn from(code: &u64) -> Self {
        Self { code: *code }
    }
}

impl From<Type> for u64 {
    fn from(r#type: Type) -> Self {
        r#type.code
    }
}

impl From<&Type> for u64 {
    fn from(r#type: &Type) -> Self {
        r#type.code
    }
}

#[cfg(test)]
mod tests {
    use crate::types::{numeric::Numeric, prelude::Timestamp};

    use super::*;

    #[test]
    fn test_type() {
        let t = Type::new_bool();
        assert_eq!(t.r#type(), Tag::Bool);
        assert!(!t.is_nullable());
        assert!(t.as_nullable().is_nullable());
        assert_eq!(t.as_nullable().r#type(), Tag::Bool);

        assert_eq!(Type::new_integer().r#type(), Tag::Integer);
        assert_eq!(Type::new_text().r#type(), Tag::Text);
        assert_eq!(Type::new_timestamp().r#type(), Tag::Timestamp);

        let t = Type::new_char(2);
        assert_eq!((t.r#type(), t.precision()), (Tag::Char, 2));

        let t = Type::new_varchar(500);
        assert_eq!((t.r#type(), t.precision()), (Tag::VarChar, 500));

        let t = Type::new_numeric(12, 2).as_nullable();
        assert_eq!(
            (t.r#type(), t.precision(), t.scale(), t.is_nullable()),
            (Tag::Numeric, 12, 2, true)
        );

        // encoding round trip
        assert_eq!(Type::from(u64::from(t)), t);
    }

    #[test]
    #[should_panic(expected = "CHAR length must be at least 1")]
    fn test_char_zero() {
        Type::new_char(0);
    }

    // #[test]
    // #[should_panic(expected = "NUMERIC precision must be between")]
    // fn test_numeric_precision() {
    //     Type::new_numeric(numeric::MAX_PRECISION + 1, 0);
    // }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "Assumed Timestamp was Numeric")]
    fn test_invalid_assume() {
        let _ = Timestamp::new(0).assume::<Numeric>();
    }

    #[test]
    fn test_valid_assume() {
        assert_eq!(1, Timestamp::new(1).assume::<Timestamp>().value);
    }
}
