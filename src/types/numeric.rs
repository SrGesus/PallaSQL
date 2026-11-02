use std::error::Error;
use std::io::Write;

use crate::types::prelude::*;
use crate::types::value::{VT, Value};
use crate::types::{Tag, Type, TypeTrait};
use crate::util::io::Output;

/// Maximum precision (total digits) supported by NUMERIC type
pub const MAX_PRECISION_NUMERIC: u32 = 18;
/// Maximum scale (digits after decimal) supported by NUMERIC type
pub const MAX_SCALE_NUMERIC: u16 = 18;
/// Powers of 10 lookup table for efficient scaling operations
const NUMERIC_SHIFTS: [u64; 19] = [
    1,
    10,
    100,
    1000,
    10000,
    100000,
    1000000,
    10000000,
    100000000,
    1000000000,
    10000000000,
    100000000000,
    1000000000000,
    10000000000000,
    100000000000000,
    1000000000000000,
    10000000000000000,
    100000000000000000,
    1000000000000000000,
];

/// Fixed-precision decimal number type with configurable precision and scale.
///
/// Has the same ABI as the underlying `i64`, e.g., for passing values to and from generated code.
#[derive(Copy, Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[repr(transparent)]
pub struct Numeric {
    /// Scaled integer representation of the decimal value
    pub value: i64,
}

/// Operations supported by the Numeric type.
pub enum NumericOp {
    Add,
    Sub,
    Mul,
}

impl Numeric {
    /// Creates a Numeric from a raw scaled integer value.
    pub fn new(value: i64) -> Self {
        Self { value }
    }

    /// Casts this numeric to the precision of the new type, keeping the scale.
    ///
    /// Returns an error if the value does not fit into the new precision.
    pub fn cast_precision(&self, _type: Type, new_type: Type) -> Result<Numeric, Box<dyn Error>> {
        let (precision, scale) = (new_type.precision(), new_type.scale());

        if self.value.unsigned_abs() >= NUMERIC_SHIFTS[precision as usize] {
            let exp = precision as i64 - scale as i64;
            return Err(format!("numeric field overflow, a field with precision {precision}, scale {scale} must round to an absolute value less than 10^{exp}").into());
        }

        Ok(*self)
    }

    /// Casts this numeric to the scale of the new type, rounding half away from zero when reducing the scale.
    ///
    /// The precision is not checked, use [`Numeric::cast_precision`] for that.
    pub fn cast_scale(&self, r#type: Type, new_type: Type) -> Result<Numeric, Box<dyn Error>> {
        let current_scale = r#type.scale() as usize;
        let new_scale = new_type.scale() as usize;

        let value = if new_scale < current_scale {
            let shift = NUMERIC_SHIFTS[current_scale - new_scale] as i64;
            let (quotient, remainder) = (self.value / shift, self.value % shift);
            // the remainder has the sign of the value, so this rounds away from zero
            match remainder.unsigned_abs() * 2 >= shift as u64 {
                true => quotient + self.value.signum(),
                false => quotient,
            }
        } else {
            let shift = NUMERIC_SHIFTS[new_scale - current_scale] as i64;
            self.value
                .checked_mul(shift)
                .ok_or("numeric value out of range")?
        };

        Ok(Numeric { value })
    }

    /// Casts this numeric to the new type, rounding to its scale and checking its precision.
    pub fn cast(&self, r#type: Type, new_type: Type) -> Result<Numeric, Box<dyn Error>> {
        // after the scale cast, the value has the scale of the new type
        self.cast_scale(r#type, new_type)?
            .cast_precision(new_type, new_type)
    }

    /// Computes the result type of an operation on two numerics, following PostgreSQL.
    ///
    /// - Add and Sub: the larger scale of both inputs, and one more integer digit than the larger input
    /// - Mul: the sum of the precisions and the sum of the scales
    ///
    /// For Add and Sub, cast both inputs to the scale of the result type with [`Numeric::cast_scale`] before the
    /// operation. Mul works on the inputs directly, as the product of the raw values already has the resulting scale.
    ///
    /// The precision is limited to [`MAX_PRECISION_NUMERIC`], as it only bounds the value, which may still fit. The
    /// scale defines how the raw value is interpreted, so a scale above [`MAX_SCALE_NUMERIC`] is an error.
    pub fn result_type(op: NumericOp, lhs: Type, rhs: Type) -> Result<Type, Box<dyn Error>> {
        debug_assert_eq!(lhs.r#type(), Tag::Numeric);
        debug_assert_eq!(rhs.r#type(), Tag::Numeric);

        // integer digits can be negative, e.g., for NUMERIC(3, 5)
        let (p1, s1) = (lhs.precision() as i64, lhs.scale() as i64);
        let (p2, s2) = (rhs.precision() as i64, rhs.scale() as i64);

        let (precision, scale) = match op {
            NumericOp::Add | NumericOp::Sub => {
                let scale = s1.max(s2);
                ((p1 - s1).max(p2 - s2) + 1 + scale, scale)
            }
            NumericOp::Mul => (p1 + p2, s1 + s2),
        };

        if scale > MAX_SCALE_NUMERIC as i64 {
            return Err(format!(
                "NUMERIC scale {scale} exceeds the maximum scale {MAX_SCALE_NUMERIC}"
            )
            .into());
        }

        Ok(Type::new_numeric(
            precision.min(MAX_PRECISION_NUMERIC as i64) as u32,
            scale as u16,
        ))
    }

    pub fn cast_to_value(self, from_type: Type, to_type: Type) -> Result<Value, Value> {
        Ok(match to_type.r#type() {
            Tag::Bool => Value::Bool(Bool::new(self.value != 0)),
            // Do like most DBMS and ROUND numeric to integer
            Tag::Integer => todo!(),
            Tag::Numeric => Value::Numeric(
                self.cast(from_type, to_type)
                    .map_err(|_| Value::Numeric(self))?,
            ),
            Tag::Char | Tag::VarChar | Tag::Text => Value::Text(
                Text::input(&format!("{}", VT(Value::Numeric(self), from_type)), to_type)
                    .map_err(|_| Value::Numeric(self))?,
            ),
            Tag::Timestamp => Err(Value::Numeric(self))?,
        })
    }
}

impl TypeTrait for Numeric {
    #[hotpath::measure]
    /// Parses a string into a Numeric, rounding half away from zero to the scale of the type.
    fn input(s: &str, r#type: Type) -> Result<Self, Box<dyn Error>> {
        debug_assert_eq!(r#type.r#type(), Tag::Numeric);

        let precision = r#type.precision() as usize;
        let scale = r#type.scale() as usize;

        let invalid = || -> Box<dyn Error> {
            format!("invalid input syntax for type numeric: \"{s}\"").into()
        };
        let overflow = || -> Box<dyn Error> {
            let exp = precision as isize - scale as isize;
            format!("numeric field overflow, a field with precision {precision}, scale {scale} must round to an absolute value less than 10^{exp}").into()
        };

        let trimmed = s; //.trim(); // this is expensive and redundant
        let (neg, digits) = match trimmed.as_bytes().first() {
            Some(b'-') => (true, &trimmed[1..]),
            Some(b'+') => (false, &trimmed[1..]),
            _ => (false, trimmed),
        };

        let mut value: u64 = 0;
        // digits after the decimal point that are part of the value
        let mut decimals = 0;
        // first digit after the decimal point beyond the scale, which decides the rounding
        let mut round_digit = 0;
        let mut fraction = false;
        let mut any_digit = false;

        for c in digits.chars() {
            match c {
                '0'..='9' => {
                    any_digit = true;
                    let digit = c as u64 - '0' as u64;
                    if !fraction || decimals < scale {
                        value = value
                            .checked_mul(10)
                            .and_then(|v| v.checked_add(digit))
                            .ok_or_else(overflow)?;
                        decimals += fraction as usize;
                    } else if decimals == scale {
                        round_digit = digit;
                        decimals += 1;
                    }
                }
                '.' if !fraction => fraction = true,
                _ => return Err(invalid()),
            }
        }

        if !any_digit {
            return Err(invalid());
        }

        // shift left to the scale, or round the dropped digits
        if decimals <= scale {
            value = value
                .checked_mul(NUMERIC_SHIFTS[scale - decimals])
                .ok_or_else(overflow)?;
        } else if round_digit >= 5 {
            value += 1;
        }

        if value >= NUMERIC_SHIFTS[precision] {
            return Err(overflow());
        }

        let value = value as i64;
        Ok(Self {
            value: if neg { -value } else { value },
        })
    }

    /// Writes a Numeric to the output writer.
    fn output(&self, r#type: Type, writer: &mut Output) -> std::io::Result<()> {
        assert_eq!(r#type.r#type(), Tag::Numeric);

        let scale = r#type.scale() as usize;
        if scale == 0 {
            return write!(writer, "{}", self.value);
        }

        let sign = if self.value < 0 { "-" } else { "" };
        let abs = self.value.unsigned_abs();
        let shift = NUMERIC_SHIFTS[scale];
        write!(writer, "{sign}{}.{:0scale$}", abs / shift, abs % shift)
    }

    fn output_fmt(&self, r#type: Type, writer: &mut std::fmt::Formatter) -> std::fmt::Result {
        assert_eq!(r#type.r#type(), Tag::Numeric);

        let scale = r#type.scale() as usize;
        if scale == 0 {
            return write!(writer, "{}", self.value);
        }

        let sign = if self.value < 0 { "-" } else { "" };
        let abs = self.value.unsigned_abs();
        let shift = NUMERIC_SHIFTS[scale];
        write!(writer, "{sign}{}.{:0scale$}", abs / shift, abs % shift)
    }

    fn matches_tag(tag: Tag) -> bool {
        matches!(tag, Tag::Numeric)
    }

    fn type_name() -> &'static str {
        "Numeric"
    }
}

impl std::ops::Add for Numeric {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Self {
            value: self.value.wrapping_add(rhs.value),
        }
    }
}

impl std::ops::AddAssign for Numeric {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl std::ops::Sub for Numeric {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self {
        Self {
            value: self.value.wrapping_sub(rhs.value),
        }
    }
}

impl std::ops::SubAssign for Numeric {
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl std::ops::Mul for Numeric {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self {
        Self {
            value: self.value.wrapping_mul(rhs.value),
        }
    }
}

impl std::ops::MulAssign for Numeric {
    fn mul_assign(&mut self, rhs: Self) {
        *self = *self * rhs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Type;

    #[test]
    fn test_input() {
        let type_5_2 = Type::new_numeric(5, 2);
        let type_3_5 = Type::new_numeric(3, 5);
        let type_1_0 = Type::new_numeric(1, 0);
        let type_2_0 = Type::new_numeric(2, 0);
        let type_4_2 = Type::new_numeric(4, 2);
        let type_7_15 = Type::new_numeric(7, 15);

        Numeric::input("123.45", type_5_2).unwrap();
        Numeric::input("+123.45", type_5_2).unwrap();
        Numeric::input("-123.45", type_5_2).unwrap();
        Numeric::input(".45", type_5_2).unwrap();
        Numeric::input("0.009", type_3_5).unwrap();
        Numeric::input("0.00123456789", type_3_5).unwrap();
        Numeric::input("1.001", type_1_0).unwrap();
        // Numeric::input("  -1.001    ", type_1_0).unwrap(); // values will arrive trimmed so this is just a useless test

        let n = Numeric::input("+123.45", type_5_2).unwrap();
        assert_eq!(n.value, 12345);
        output_eq!(n, type_5_2, "123.45");

        let n = Numeric::input("-123.45", type_5_2).unwrap();
        assert_eq!(n.value, -12345);
        output_eq!(n, type_5_2, "-123.45");

        let n = Numeric::input("0.009", type_3_5).unwrap();
        assert_eq!(n.value, 900);
        output_eq!(n, type_3_5, "0.00900");

        let n = Numeric::input("0.00123456789", type_3_5).unwrap();
        assert_eq!(n.value, 123);
        output_eq!(n, type_3_5, "0.00123");

        let n = Numeric::input("0.00123499999", type_3_5).unwrap();
        assert_eq!(n.value, 123);
        output_eq!(n, type_3_5, "0.00123");

        let n = Numeric::input("0.00123500000", type_3_5).unwrap();
        assert_eq!(n.value, 124);
        output_eq!(n, type_3_5, "0.00124");

        let n = Numeric::input("1.001", type_1_0).unwrap();
        assert_eq!(n.value, 1);
        output_eq!(n, type_1_0, "1");

        let n = Numeric::input("1.5", type_1_0).unwrap();
        assert_eq!(n.value, 2);
        output_eq!(n, type_1_0, "2");

        let n = Numeric::input("1.5", type_2_0).unwrap();
        assert_eq!(n.value, 2);
        output_eq!(n, type_2_0, "2");

        let n = Numeric::input("99", type_2_0).unwrap();
        assert_eq!(n.value, 99);
        output_eq!(n, type_2_0, "99");

        let n = Numeric::input("99.", type_2_0).unwrap();
        assert_eq!(n.value, 99);
        output_eq!(n, type_2_0, "99");

        let n = Numeric::input("099.090000", type_4_2).unwrap();
        assert_eq!(n.value, 9909);
        output_eq!(n, type_4_2, "99.09");

        Numeric::input("0.01", type_3_5).unwrap_err();
        Numeric::input("1.01", type_3_5).unwrap_err();
        Numeric::input("1.01.03", type_7_15).unwrap_err();
        Numeric::input("21", type_1_0).unwrap_err();
    }

    #[test]
    fn test_input_edge_cases() {
        let type_3_0 = Type::new_numeric(3, 0);
        let type_5_2 = Type::new_numeric(5, 2);
        let type_18_0 = Type::new_numeric(18, 0);

        // no digits
        for s in ["", "  ", "-", "+", ".", "-.", "+-1", "1-", "1 2", "1e5"] {
            Numeric::input(s, type_5_2).unwrap_err();
        }

        // digits beyond the scale are rounded, no matter how many there are
        let n = Numeric::input("0.0000000000000000000000001", type_3_0).unwrap();
        assert_eq!(n.value, 0);
        let n = Numeric::input("0.5000000000000000000000001", type_3_0).unwrap();
        assert_eq!(n.value, 1);
        let n = Numeric::input("-2.345", type_5_2).unwrap();
        assert_eq!(n.value, -235);

        // leading zeros and integers without fraction
        let n = Numeric::input("000000000000000000000012", type_5_2).unwrap();
        assert_eq!(n.value, 1200);

        // overflow instead of wrapping around
        Numeric::input("999999999999999999", type_18_0).unwrap();
        Numeric::input("1000000000000000000", type_18_0).unwrap_err();
        Numeric::input("99999999999999999999999999", type_18_0).unwrap_err();
        Numeric::input("999.995", type_5_2).unwrap_err();
    }

    #[test]
    fn test_output() {
        let type_5_2 = Type::new_numeric(5, 2);
        let type_4_4 = Type::new_numeric(4, 4);
        let type_3_0 = Type::new_numeric(3, 0);

        for (s, t, expected) in [
            ("0", type_5_2, "0.00"),
            ("-0", type_5_2, "0.00"),
            ("0.05", type_5_2, "0.05"),
            ("-0.05", type_5_2, "-0.05"),
            ("-0.5", type_5_2, "-0.50"),
            ("-1.23", type_5_2, "-1.23"),
            ("-999.99", type_5_2, "-999.99"),
            ("0.1234", type_4_4, "0.1234"),
            ("-0.0001", type_4_4, "-0.0001"),
            ("-123", type_3_0, "-123"),
        ] {
            output_eq!(Numeric::input(s, t).unwrap(), t, expected);
        }
    }

    #[test]
    fn test_result_type() {
        let t = Type::new_numeric;
        let result_type = |op, l, r| Numeric::result_type(op, l, r).unwrap();

        // one more integer digit, the larger scale
        assert_eq!(result_type(NumericOp::Add, t(1, 0), t(1, 0)), t(2, 0));
        assert_eq!(result_type(NumericOp::Sub, t(1, 0), t(1, 0)), t(2, 0));
        assert_eq!(result_type(NumericOp::Add, t(5, 2), t(4, 4)), t(8, 4));
        assert_eq!(result_type(NumericOp::Sub, t(4, 4), t(5, 2)), t(8, 4));
        assert_eq!(result_type(NumericOp::Add, t(3, 5), t(3, 5)), t(4, 5));

        // sum of precisions and scales
        assert_eq!(result_type(NumericOp::Mul, t(4, 2), t(4, 2)), t(8, 4));
        assert_eq!(result_type(NumericOp::Mul, t(5, 2), t(4, 4)), t(9, 6));

        // the precision is limited, the scale is not
        assert_eq!(result_type(NumericOp::Mul, t(12, 2), t(12, 2)), t(18, 4));
        assert_eq!(result_type(NumericOp::Add, t(18, 0), t(18, 0)), t(18, 0));
        Numeric::result_type(NumericOp::Mul, t(10, 10), t(10, 10)).unwrap_err();
    }

    #[test]
    fn test_add() {
        let type_1_0 = Type::new_numeric(1, 0);
        let type_2_1 = Type::new_numeric(2, 1);
        let type_3_2 = Type::new_numeric(3, 2);

        let result_type = Numeric::result_type(NumericOp::Add, type_1_0, type_1_0).unwrap();
        let a = Numeric::input("5", type_1_0).unwrap();
        let b = Numeric::input("9", type_1_0).unwrap();
        output_eq!(a + b, result_type, "14");

        let a = Numeric::input("-9", type_1_0).unwrap();
        let b = Numeric::input("4", type_1_0).unwrap();
        output_eq!(a + b, result_type, "-5");

        // cast to the common scale first
        let result_type = Numeric::result_type(NumericOp::Add, type_2_1, type_3_2).unwrap();
        let a = Numeric::input("1.5", type_2_1)
            .unwrap()
            .cast_scale(type_2_1, result_type)
            .unwrap();
        let b = Numeric::input("-0.25", type_3_2)
            .unwrap()
            .cast_scale(type_3_2, result_type)
            .unwrap();
        output_eq!(a + b, result_type, "1.25");
    }

    #[test]
    fn test_sub() {
        let type_1_0 = Type::new_numeric(1, 0);
        let type_2_1 = Type::new_numeric(2, 1);
        let type_4_4 = Type::new_numeric(4, 4);

        let result_type = Numeric::result_type(NumericOp::Sub, type_1_0, type_1_0).unwrap();
        let a = Numeric::input("5", type_1_0).unwrap();
        let b = Numeric::input("4", type_1_0).unwrap();
        output_eq!(a - b, result_type, "1");

        // needs one more digit than the inputs
        let a = Numeric::input("-9", type_1_0).unwrap();
        let b = Numeric::input("9", type_1_0).unwrap();
        output_eq!(a - b, result_type, "-18");

        // cast to the common scale first
        let result_type = Numeric::result_type(NumericOp::Sub, type_2_1, type_4_4).unwrap();
        let a = Numeric::input("1.0", type_2_1)
            .unwrap()
            .cast_scale(type_2_1, result_type)
            .unwrap();
        let b = Numeric::input("0.0525", type_4_4)
            .unwrap()
            .cast_scale(type_4_4, result_type)
            .unwrap();
        output_eq!(a - b, result_type, "0.9475");
    }

    #[test]
    fn test_mul() {
        let type_4_2 = Type::new_numeric(4, 2);
        let type_2_0 = Type::new_numeric(2, 0);
        let type_5_2 = Type::new_numeric(5, 2);
        let type_4_4 = Type::new_numeric(4, 4);

        let result_type = Numeric::result_type(NumericOp::Mul, type_4_2, type_4_2).unwrap();
        let a = Numeric::input("12.34", type_4_2).unwrap();
        let b = Numeric::input("56.78", type_4_2).unwrap();
        output_eq!(a * b, result_type, "700.6652");

        let result_type = Numeric::result_type(NumericOp::Mul, type_2_0, type_2_0).unwrap();
        let a = Numeric::input("10", type_2_0).unwrap();
        let b = Numeric::input("-10", type_2_0).unwrap();
        output_eq!(a * b, result_type, "-100");

        let result_type = Numeric::result_type(NumericOp::Mul, type_5_2, type_5_2).unwrap();
        let a = Numeric::input("10", type_5_2).unwrap();
        let b = Numeric::input("-10", type_5_2).unwrap();
        output_eq!(a * b, result_type, "-100.0000");

        // different scales need no cast
        let result_type = Numeric::result_type(NumericOp::Mul, type_5_2, type_4_4).unwrap();
        let a = Numeric::input("123.45", type_5_2).unwrap();
        let b = Numeric::input("-0.5", type_4_4).unwrap();
        output_eq!(a * b, result_type, "-61.725000");
    }

    #[test]
    fn test_cmp() {
        let type_1_0 = Type::new_numeric(1, 0);

        let a = Numeric::input("5", type_1_0).unwrap();
        let b = Numeric::input("4", type_1_0).unwrap();
        let c = Numeric::input("-1", type_1_0).unwrap();
        let d = Numeric::input("4", type_1_0).unwrap();

        assert!(a > b);
        assert!(c < a);
        assert!(b <= d);

        assert_eq!(b, d);
    }

    #[test]
    fn test_cast_precision() {
        let type_5_3 = Type::new_numeric(5, 3);
        let type_4_3 = Type::new_numeric(4, 3);

        for s in ["2.345", "-9.999", "0"] {
            let a = Numeric::input(s, type_5_3).unwrap();
            let b = a.cast_precision(type_5_3, type_4_3).unwrap();
            assert_eq!(a, b);
        }

        for s in ["12.345", "-10.000"] {
            let a = Numeric::input(s, type_5_3).unwrap();
            a.cast_precision(type_5_3, type_4_3).unwrap_err();
        }
    }

    #[test]
    fn test_cast_scale() {
        let type_5_3 = Type::new_numeric(5, 3);
        let type_5_2 = Type::new_numeric(5, 2);
        let type_7_5 = Type::new_numeric(7, 5);
        let type_18_0 = Type::new_numeric(18, 0);
        let type_18_18 = Type::new_numeric(18, 18);

        // reduce and round half away from zero
        for (s, expected) in [
            ("12.345", "12.35"),
            ("12.344", "12.34"),
            ("-12.345", "-12.35"),
            ("-12.344", "-12.34"),
            ("0.005", "0.01"),
            ("-0.004", "0.00"),
        ] {
            let a = Numeric::input(s, type_5_3).unwrap();
            output_eq!(
                a.cast_scale(type_5_3, type_5_2).unwrap(),
                type_5_2,
                expected
            );
        }

        // extend
        let a = Numeric::input("-12.345", type_5_3).unwrap();
        output_eq!(
            a.cast_scale(type_5_3, type_7_5).unwrap(),
            type_7_5,
            "-12.34500"
        );

        // out of range for the underlying integer
        let a = Numeric::input("999999999999999999", type_18_0).unwrap();
        a.cast_scale(type_18_0, type_18_18).unwrap_err();
    }

    #[test]
    fn test_cast() {
        let type_7_4 = Type::new_numeric(7, 4);
        let type_5_2 = Type::new_numeric(5, 2);
        let type_4_2 = Type::new_numeric(4, 2);
        let type_6_6 = Type::new_numeric(6, 6);

        // round to the new scale, then check the new precision
        let a = Numeric::input("-123.4567", type_7_4).unwrap();
        output_eq!(a.cast(type_7_4, type_5_2).unwrap(), type_5_2, "-123.46");
        a.cast(type_7_4, type_4_2).unwrap_err();

        // rounding may exceed the precision
        let a = Numeric::input("99.995", type_7_4).unwrap();
        a.cast(type_7_4, type_4_2).unwrap_err();

        // extending the scale may exceed the precision
        let a = Numeric::input("1.5", type_7_4).unwrap();
        a.cast(type_7_4, type_6_6).unwrap_err();
        let a = Numeric::input("0.5", type_7_4).unwrap();
        output_eq!(a.cast(type_7_4, type_6_6).unwrap(), type_6_6, "0.500000");
    }
}
