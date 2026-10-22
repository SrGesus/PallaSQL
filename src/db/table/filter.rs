use crate::{
    db::table::column::ColumnGen,
    types::{ToType, Type, TypeTrait},
};

pub enum Filter<TT> {
    /// Lesser than
    Lt(TT),
    /// Lesser or Equal to
    LE(TT),
    /// Equal to
    Eq(TT),
    /// Greater than
    Gt(TT),
    /// Greater or Equal to
    GE(TT),
    /// In Range
    IR(TT, TT),
    /// Not in Range
    NR(TT, TT),
}

impl<'a, TT: ToType<'a>> Filter<TT> {
    fn eq<T: TypeTrait>(
        equal_to: TT,
        r#type: Type,
    ) -> (impl Fn(&T) -> bool, impl Fn(&T, &T) -> bool) {
        let equal_to: T = equal_to.to_type(r#type);
        let equal_to2: T = equal_to.clone(); // Cloning ok for now, look for better alternatives later
        (
            move |t| t == &equal_to,
            (move |min, max| &equal_to2 >= min && &equal_to2 <= max),
        )
    }

    fn gt<T: TypeTrait>(
        greater_than: TT,
        r#type: Type,
    ) -> (impl Fn(&T) -> bool, impl Fn(&T, &T) -> bool) {
        let greater_than: T = greater_than.to_type(r#type);
        let greater_than2: T = greater_than.clone(); // Cloning ok for now, look for better alternatives later
        (
            move |t| t > &greater_than,
            (move |_, max| max > &greater_than2),
        )
    }

    pub fn scan<const LEN: usize, T: TypeTrait>(self, col: &ColumnGen<LEN, T>) -> Vec<usize> {
        match self {
            Filter::Lt(_) => todo!(),
            Filter::LE(_) => todo!(),
            Filter::Eq(t) => col.scan(Self::eq(t, col.r#type)),
            Filter::Gt(t) => col.scan(Self::gt(t, col.r#type)),
            Filter::GE(_) => todo!(),
            Filter::IR(_, _) => todo!(),
            Filter::NR(_, _) => todo!(),
        }
    }

    pub fn seek<const LEN: usize, T: TypeTrait>(
        self,
        row_ids: impl Iterator<Item = usize>,
        col: &ColumnGen<LEN, T>,
    ) -> Vec<usize> {
        match self {
            Filter::Lt(_) => todo!(),
            Filter::LE(_) => todo!(),
            Filter::Eq(t) => col.seek(row_ids, Self::eq(t, col.r#type)),
            Filter::Gt(t) => col.seek(row_ids, Self::gt(t, col.r#type)),
            Filter::GE(_) => todo!(),
            Filter::IR(_, _) => todo!(),
            Filter::NR(_, _) => todo!(),
        }
    }
}
