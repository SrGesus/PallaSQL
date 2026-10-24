use std::collections::HashMap;

use crate::{
    db::table::{column::Column, filter::Filter},
    types::{AsType, ToType, Type},
};

#[derive(Hash, Eq, PartialEq, PartialOrd, Ord)]
pub struct HashKey {
    v: Box<[u8]>,
}

impl<'a, 'b, T: Iterator<Item = (Type, impl AsType<'a>)>> From<T> for HashKey {
    fn from(value: T) -> Self {
        Self {
            v: value
                .flat_map(|(t, v)| t.to_bytes(v).into_iter().map(|i| *i))
                .collect(),
        }
    }
}

impl<'a, const LEN: usize, TT: AsType<'a>> From<InsertKey<'a, LEN, TT>> for HashKey {
    fn from(value: InsertKey<'a, LEN, TT>) -> Self {
        value.key.iter().map(|(c, v)| (c.r#type(), *v)).into()
    }
}

impl<'a, const LEN: usize, TT: AsType<'a>> From<SearchKey<'a, LEN, TT>> for HashKey {
    fn from(value: SearchKey<'a, LEN, TT>) -> Self {
        value
            .filters
            .iter()
            .filter_map(|(c, f)| {
                if let Filter::Eq(v) = f {
                    Some((c.r#type(), *v))
                } else {
                    None
                }
            })
            .into()
    }
}

pub struct SearchKey<'a, const LEN: usize, TT: AsType<'a>> {
    filters: &'a [(&'a Column<LEN>, Filter<TT>)],
}

pub struct InsertKey<'a, const LEN: usize, TT: AsType<'a>> {
    key: &'a [(&'a Column<LEN>, TT)],
}

pub struct HashMapIndex {
    keys: Vec<String>,
    rowids: HashMap<HashKey, usize>,
}

pub trait Index {
    // In relevant order
    fn keys(&self) -> &Vec<String>;

    fn supports<'a>(
        &self,
        cols: impl ExactSizeIterator<Item = &'a (&'a str, Filter<impl ToType + 'a>)>,
    ) -> (
        Vec<&'a (&'a str, Filter<impl ToType + 'a>)>,
        Vec<&'a (&'a str, Filter<impl ToType + 'a>)>,
    );

    fn get<'a, const LEN: usize, TT: AsType<'a>>(
        &self,
        key: SearchKey<'a, LEN, TT>,
    ) -> Option<&usize>;

    fn insert<'a, const LEN: usize, TT: AsType<'a>>(
        &mut self,
        key: InsertKey<'a, LEN, TT>,
        val: usize,
    );
}

impl Index for HashMapIndex {
    fn keys(&self) -> &Vec<String> {
        &self.keys
    }

    fn supports<'a>(
        &self,
        cols: impl ExactSizeIterator<Item = &'a (&'a str, Filter<impl ToType + 'a>)>,
    ) -> (
        Vec<&'a (&'a str, Filter<impl ToType + 'a>)>,
        Vec<&'a (&'a str, Filter<impl ToType + 'a>)>,
    ) {
        // Supported cols
        let mut cs: Vec<_> = Vec::with_capacity(cols.len());
        // Rest
        let mut rest: Vec<_> = Vec::with_capacity(cols.len());
        // Get equality columns
        for t in cols {
            if let Filter::Eq(_) = t.1
            // Very annoying can't use contains with a &str https://github.com/rust-lang/rust/issues/42671
                && self.keys.iter().any(|c| c == t.0)
            {
                cs.push(t);
            } else {
                rest.push(t);
            }
        }
        // HashMapIndex only supports an exact match of equal keys
        cs.sort_by_key(|t| t.0);
        if cs.iter().map(|t| t.0).eq(self.keys.iter()) {
            (cs, rest)
        } else {
            cs.extend(rest.into_iter());
            (Vec::new(), cs)
        }
    }

    fn insert<'a, const LEN: usize, TT: AsType<'a>>(
        &mut self,
        key: InsertKey<'a, LEN, TT>,
        val: usize,
    ) {
        self.rowids.insert(key.into(), val);
    }

    fn get<'a, const LEN: usize, TT: AsType<'a>>(
        &self,
        key: SearchKey<'a, LEN, TT>,
    ) -> Option<&usize> {
        let key = key.into();
        self.rowids.get(&key)
    }
}

impl HashMapIndex {
    pub fn new(mut keys: Vec<String>) -> Self {
        keys.sort();
        Self {
            keys,
            rowids: HashMap::new(),
        }
    }
}
