use rustc_hash::FxHashMap;
use smallvec::SmallVec;

use crate::{
    db::table::{column::Column, filter::Filter},
    types::AsType,
};

#[derive(Debug, Clone, Hash, Eq, PartialEq, PartialOrd, Ord)]
pub struct HashKey {
    v: SmallVec<[u8; 16]>,
}

impl HashKey {
    fn from_insert<'a, 'b: 'a, const LEN: usize>(
        key: impl Iterator<Item = (&'a Column<LEN>, &'b [u8])>,
    ) -> Self {
        Self {
            v: key.flat_map(|(_, v)| v.into_iter().map(|i| *i)).collect(),
        }
    }

    fn from_search<'a, 'b: 'a, const LEN: usize, TT: AsType<'b>>(
        key: impl Iterator<Item = (&'a Column<LEN>, Filter<TT>)>,
    ) -> Self {
        Self {
            v: key
                .into_iter()
                .filter_map(|(c, f)| {
                    if let Filter::Eq(v) = f {
                        Some((c.r#type(), v))
                    } else {
                        None
                    }
                })
                .flat_map(|(t, v)| t.as_bytes_content(&v).into_iter().map(|i| *i))
                .collect(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct HashMapIndex {
    pub keys: Vec<String>,
    rowids: FxHashMap<HashKey, usize>,
}

pub trait Index {
    // In relevant order
    fn keys(&self) -> &Vec<String>;

    fn supports<'a, const LEN: usize, TT>(
        &self,
        cols: impl ExactSizeIterator<Item = (&'a Column<LEN>, Filter<TT>)>,
    ) -> (
        Vec<(&'a Column<LEN>, Filter<TT>)>,
        Vec<(&'a Column<LEN>, Filter<TT>)>,
    );

    fn get<'a, 'b: 'a, const LEN: usize, TT: AsType<'b>>(
        &self,
        key: impl Iterator<Item = (&'a Column<LEN>, Filter<TT>)>,
        // key: SearchKey<'a, 'b, LEN, TT>,
    ) -> Option<&usize>;

    fn insert<'a, 'b: 'a, const LEN: usize>(
        &mut self,
        key: impl Iterator<Item = (&'a Column<LEN>, &'b [u8])>,
        // key: InsertKey<'a, 'b, LEN, TT>,
        val: usize,
    );

    fn reserve(&mut self, additional: usize);
}

impl Index for HashMapIndex {
    fn keys(&self) -> &Vec<String> {
        &self.keys
    }

    fn supports<'a, const LEN: usize, T>(
        &self,
        cols: impl ExactSizeIterator<Item = (&'a Column<LEN>, Filter<T>)>,
    ) -> (
        Vec<(&'a Column<LEN>, Filter<T>)>,
        Vec<(&'a Column<LEN>, Filter<T>)>,
    ) {
        // Supported cols
        let mut cs: Vec<_> = Vec::with_capacity(cols.len());
        // Rest
        let mut rest: Vec<_> = Vec::with_capacity(cols.len());
        // Get equality columns
        for t in cols {
            if let Filter::Eq(_) = t.1
            // Very annoying can't use contains with a &str https://github.com/rust-lang/rust/issues/42671
                && self.keys.iter().any(|c| c == t.0.id())
            {
                cs.push(t);
            } else {
                rest.push(t);
            }
        }
        // HashMapIndex only supports an exact match of equal keys
        cs.sort_by_key(|t| t.0.id());
        if cs.iter().map(|t| t.0.id()).eq(self.keys.iter()) {
            (cs, rest)
        } else {
            cs.extend(rest.into_iter());
            (Vec::new(), cs)
        }
    }

    fn get<'a, 'b: 'a, const LEN: usize, TT: AsType<'b>>(
        &self,
        key: impl Iterator<Item = (&'a Column<LEN>, Filter<TT>)>,
        // key: SearchKey<'a, 'b, LEN, TT>,
    ) -> Option<&usize> {
        let key = HashKey::from_search(key);
        self.rowids.get(&key)
    }

    fn insert<'a, 'b: 'a, const LEN: usize>(
        &mut self,
        key: impl Iterator<Item = (&'a Column<LEN>, &'b [u8])>,
        // key: InsertKey<'a, 'b, LEN, TT>,
        val: usize,
    ) {
        if let Some(_) = self.rowids.insert(HashKey::from_insert(key), val) {
            // panic!("Primary Key violation");
        }
    }

    fn reserve(&mut self, additional: usize) {
        self.rowids.reserve(additional);
    }

    //     fn batch_insert<'a, 'b: 'a, const LEN: usize>(
    //         &mut self,
    //         key: impl Iterator<Item = (&'a Column<LEN>, impl Iterator<Item = &'b [u8]>)>,
    //         vals: impl Iterator<Item = usize>,
    //     ) {
    // self.keys.extend(iter);
    //     }
}

impl HashMapIndex {
    pub fn new(mut keys: Vec<String>) -> Self {
        keys.sort();
        Self {
            keys,
            rowids: FxHashMap::default(),
        }
    }
}
