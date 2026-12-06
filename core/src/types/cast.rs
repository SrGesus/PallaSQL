use crate::types::{TypeTrait, numeric, prelude::*};

pub trait TypeCast: Sized {
    fn cast_to_Bool(self, from_type: Type, _to_type: Type) -> Result<Bool, String>;

    fn cast_to_Integer(self, from_type: Type, _to_type: Type) -> Result<Integer, String>;

    fn cast_to_Numeric(self, from_type: Type, to_type: Type) -> Result<Numeric, String>;

    fn cast_to_Text(self, from_type: Type, to_type: Type) -> Result<Text, String>;

    fn cast_to_Timestamp(self, from_type: Type, to_type: Type) -> Result<Timestamp, String>;

    // Try to cast self into to_type and if that fails give self back as a value
    fn cast_to_value(self, from_type: Type, to_type: Type) -> Result<Value, String> {
        use crate::types::Tag::*;
        Ok(match to_type.r#type() {
            Bool => Value::Bool(self.cast_to_Bool(from_type, to_type)?),
            Integer => Value::Integer(self.cast_to_Integer(from_type, to_type)?),
            Numeric => Value::Numeric(self.cast_to_Numeric(from_type, to_type)?),
            Char | VarChar | Text => Value::Text(self.cast_to_Text(from_type, to_type)?),
            Timestamp => Value::Timestamp(self.cast_to_Timestamp(from_type, to_type)?),
        })
    }
}

impl TypeCast for Bool {
    // Self cast is trivial
    fn cast_to_Bool(self, _from_type: Type, _to_type: Type) -> Result<Bool, String> {
        Ok(self)
    }

    // Casts bool as 1 or 0
    fn cast_to_Integer(self, _from_type: Type, _to_type: Type) -> Result<Integer, String> {
        Ok(Integer::new(if self.value { 1 } else { 0 }))
    }

    // Casts bool as 1.0 or 0.0
    fn cast_to_Numeric(self, _from_type: Type, to_type: Type) -> Result<Numeric, String> {
        Ok(Numeric {
            value: if self.value {
                numeric::SHIFTS[to_type.scale() as usize] as i64
            } else {
                0
            },
        })
    }

    // Casts bool as "true" or "false"
    fn cast_to_Text(self, from_type: Type, to_type: Type) -> Result<Text, String> {
        Text::input(if self.value { "true" } else { "false" }, to_type)
            .map_err(|_| could_not_convert(&self, from_type, to_type))
    }

    // Fails
    fn cast_to_Timestamp(self, from_type: Type, to_type: Type) -> Result<Timestamp, String> {
        Err(could_not_convert(&self, from_type, to_type))
    }
}

impl TypeCast for Integer {
    // If different than 0 it's true
    fn cast_to_Bool(self, _from_type: Type, _to_type: Type) -> Result<Bool, String> {
        Ok(Bool::new(self.value != 0))
    }

    fn cast_to_Integer(self, _from_type: Type, _to_type: Type) -> Result<Integer, String> {
        Ok(self)
    }

    fn cast_to_Numeric(self, from_type: Type, to_type: Type) -> Result<Numeric, String> {
        self.to_numeric(to_type)
            .map_err(|_| could_not_convert(&self, from_type, to_type))
    }

    fn cast_to_Text(self, from_type: Type, to_type: Type) -> Result<Text, String> {
        Text::input(&format!("{}", self.value), to_type)
            .map_err(|_| could_not_convert(&self, from_type, to_type))
    }

    fn cast_to_Timestamp(self, from_type: Type, to_type: Type) -> Result<Timestamp, String> {
        Err(could_not_convert(&self, from_type, to_type))
    }
}

impl TypeCast for Numeric {
    // If different than 0.0 it's true
    fn cast_to_Bool(self, _from_type: Type, _to_type: Type) -> Result<Bool, String> {
        Ok(Bool::new(self.value != 0))
    }

    // Do like most DBMS and ROUND numeric to integer
    fn cast_to_Integer(self, _from_type: Type, _to_type: Type) -> Result<Integer, String> {
        todo!()
    }

    fn cast_to_Numeric(self, from_type: Type, to_type: Type) -> Result<Numeric, String> {
        self.cast(from_type, to_type)
            .map_err(|_| could_not_convert(&self, from_type, to_type))
    }

    fn cast_to_Text(self, from_type: Type, to_type: Type) -> Result<Text, String> {
        Text::input(&format!("{}", self.value), to_type)
            .map_err(|_| could_not_convert(&self, from_type, to_type))
    }

    fn cast_to_Timestamp(self, from_type: Type, to_type: Type) -> Result<Timestamp, String> {
        Err(could_not_convert(&self, from_type, to_type))
    }
}

impl TypeCast for Text {
    fn cast_to_Bool(self, from_type: Type, to_type: Type) -> Result<Bool, String> {
        Bool::input(self.as_str(), to_type)
            .map_err(|_| could_not_convert(&self, from_type, to_type))
    }

    fn cast_to_Integer(self, from_type: Type, to_type: Type) -> Result<Integer, String> {
        Integer::input(self.as_str(), to_type)
            .map_err(|_| could_not_convert(&self, from_type, to_type))
    }

    fn cast_to_Numeric(self, from_type: Type, to_type: Type) -> Result<Numeric, String> {
        Numeric::input(self.as_str(), to_type)
            .map_err(|_| could_not_convert(&self, from_type, to_type))
    }

    fn cast_to_Text(self, from_type: Type, to_type: Type) -> Result<Text, String> {
        if to_type.precision() != 0 && self.as_str().len() as u32 > to_type.precision() {
            Err(could_not_convert(&self, from_type, to_type))
        } else {
            Ok(self)
        }
    }

    fn cast_to_Timestamp(self, from_type: Type, to_type: Type) -> Result<Timestamp, String> {
        Timestamp::input(self.as_str(), to_type)
            .map_err(|_| could_not_convert(&self, from_type, to_type))
    }
}

impl TypeCast for Timestamp {
    fn cast_to_Bool(self, from_type: Type, to_type: Type) -> Result<Bool, String> {
        Err(could_not_convert(&self, from_type, to_type))
    }

    fn cast_to_Integer(self, from_type: Type, to_type: Type) -> Result<Integer, String> {
        Err(could_not_convert(&self, from_type, to_type))
    }

    fn cast_to_Numeric(self, from_type: Type, to_type: Type) -> Result<Numeric, String> {
        Err(could_not_convert(&self, from_type, to_type))
    }

    fn cast_to_Text(self, from_type: Type, to_type: Type) -> Result<Text, String> {
        Text::input(&format!("{}", self.value), to_type)
            .map_err(|_| could_not_convert(&self, from_type, to_type))
    }

    fn cast_to_Timestamp(self, _from_type: Type, _to_type: Type) -> Result<Timestamp, String> {
        Ok(self)
    }
}

impl TypeCast for &Bool {
    // Self cast is trivial
    fn cast_to_Bool(self, _from_type: Type, _to_type: Type) -> Result<Bool, String> {
        Ok(*self)
    }

    // Casts bool as 1 or 0
    fn cast_to_Integer(self, _from_type: Type, _to_type: Type) -> Result<Integer, String> {
        Ok(Integer::new(if self.value { 1 } else { 0 }))
    }

    // Casts bool as 1.0 or 0.0
    fn cast_to_Numeric(self, _from_type: Type, to_type: Type) -> Result<Numeric, String> {
        Ok(Numeric {
            value: if self.value {
                numeric::SHIFTS[to_type.scale() as usize] as i64
            } else {
                0
            },
        })
    }

    // Casts bool as "true" or "false"
    fn cast_to_Text(self, from_type: Type, to_type: Type) -> Result<Text, String> {
        Text::input(if self.value { "true" } else { "false" }, to_type)
            .map_err(|_| could_not_convert(self, from_type, to_type))
    }

    // Fails
    fn cast_to_Timestamp(self, from_type: Type, to_type: Type) -> Result<Timestamp, String> {
        Err(could_not_convert(self, from_type, to_type))
    }
}

impl TypeCast for &Integer {
    // If different than 0 it's true
    fn cast_to_Bool(self, _from_type: Type, _to_type: Type) -> Result<Bool, String> {
        Ok(Bool::new(self.value != 0))
    }

    fn cast_to_Integer(self, _from_type: Type, _to_type: Type) -> Result<Integer, String> {
        Ok(*self)
    }

    fn cast_to_Numeric(self, from_type: Type, to_type: Type) -> Result<Numeric, String> {
        self.to_numeric(to_type)
            .map_err(|_| could_not_convert(self, from_type, to_type))
    }

    fn cast_to_Text(self, from_type: Type, to_type: Type) -> Result<Text, String> {
        Text::input(&format!("{}", self.value), to_type)
            .map_err(|_| could_not_convert(self, from_type, to_type))
    }

    fn cast_to_Timestamp(self, from_type: Type, to_type: Type) -> Result<Timestamp, String> {
        Err(could_not_convert(self, from_type, to_type))
    }
}

impl TypeCast for &Numeric {
    // If different than 0.0 it's true
    fn cast_to_Bool(self, _from_type: Type, _to_type: Type) -> Result<Bool, String> {
        Ok(Bool::new(self.value != 0))
    }

    // Do like most DBMS and ROUND numeric to integer
    fn cast_to_Integer(self, _from_type: Type, _to_type: Type) -> Result<Integer, String> {
        todo!()
    }

    fn cast_to_Numeric(self, from_type: Type, to_type: Type) -> Result<Numeric, String> {
        self.cast(from_type, to_type)
            .map_err(|_| could_not_convert(self, from_type, to_type))
    }

    fn cast_to_Text(self, from_type: Type, to_type: Type) -> Result<Text, String> {
        Text::input(&format!("{}", self.value), to_type)
            .map_err(|_| could_not_convert(self, from_type, to_type))
    }

    fn cast_to_Timestamp(self, from_type: Type, to_type: Type) -> Result<Timestamp, String> {
        Err(could_not_convert(self, from_type, to_type))
    }
}

impl TypeCast for &Text {
    fn cast_to_Bool(self, from_type: Type, to_type: Type) -> Result<Bool, String> {
        Bool::input(self.as_str(), to_type).map_err(|_| could_not_convert(self, from_type, to_type))
    }

    fn cast_to_Integer(self, from_type: Type, to_type: Type) -> Result<Integer, String> {
        Integer::input(self.as_str(), to_type)
            .map_err(|_| could_not_convert(self, from_type, to_type))
    }

    fn cast_to_Numeric(self, from_type: Type, to_type: Type) -> Result<Numeric, String> {
        Numeric::input(self.as_str(), to_type)
            .map_err(|_| could_not_convert(self, from_type, to_type))
    }

    fn cast_to_Text(self, from_type: Type, to_type: Type) -> Result<Text, String> {
        if to_type.precision() != 0 && self.as_str().len() as u32 > to_type.precision() {
            Err(could_not_convert(self, from_type, to_type))
        } else {
            Ok(self.clone())
        }
    }

    fn cast_to_Timestamp(self, from_type: Type, to_type: Type) -> Result<Timestamp, String> {
        Timestamp::input(self.as_str(), to_type)
            .map_err(|_| could_not_convert(self, from_type, to_type))
    }
}

impl TypeCast for &Timestamp {
    fn cast_to_Bool(self, from_type: Type, to_type: Type) -> Result<Bool, String> {
        Err(could_not_convert(self, from_type, to_type))
    }

    fn cast_to_Integer(self, from_type: Type, to_type: Type) -> Result<Integer, String> {
        Err(could_not_convert(self, from_type, to_type))
    }

    fn cast_to_Numeric(self, from_type: Type, to_type: Type) -> Result<Numeric, String> {
        Err(could_not_convert(self, from_type, to_type))
    }

    fn cast_to_Text(self, from_type: Type, to_type: Type) -> Result<Text, String> {
        Text::input(&format!("{}", self.value), to_type)
            .map_err(|_| could_not_convert(self, from_type, to_type))
    }

    fn cast_to_Timestamp(self, _from_type: Type, _to_type: Type) -> Result<Timestamp, String> {
        Ok(*self)
    }
}

pub struct VT<'a, T: TypeTrait>(pub &'a T, pub Type);

fn could_not_convert<T: TypeTrait>(value: &T, from_type: Type, to_type: Type) -> String {
    format!(
        "Could not convert {} \"{}\" to {}",
        from_type,
        VT(value, from_type),
        to_type
    )
}

// impl<T: Deref<Target = impl TypeTrait>> std::fmt::Display for VT<T> {
impl<'a, T: TypeTrait> std::fmt::Display for VT<'a, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.output_fmt(self.1, f)
    }
}
