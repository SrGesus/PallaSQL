//! Simple hash index implementation that only works when each key is unique.

use std::collections::HashMap;

// Keeps small (<16B) keys inlined
use crate::utils::smallbox::SmallBox;

use crate::types::TypeTrait;
use crate::utils::fx_hash::FxBuildHasher;

#[derive(Debug, Clone, Hash, Eq, PartialEq, PartialOrd, Ord)]
#[repr(transparent)]
pub struct HashKey {
    v: SmallBox,
}

impl HashKey {
    pub fn new<'a>(key: impl IntoIterator<Item = &'a [u8]>) -> Self {
        Self {
            v: key.into_iter().flatten().copied().collect(),
        }
    }
}

impl<T: TypeTrait> From<&T> for HashKey {
    fn from(value: &T) -> Self {
        HashKey::new(std::iter::once(value.as_bytes()))
    }
}

macro_rules! impl_hashkey_from_tuple {
    ($(($($names:ident),+);)*) => {
        $(
            impl<$($names: TypeTrait),+> From<($(&$names,)+)> for HashKey {
                fn from(v: ($(&$names,)+)) -> Self {
                    let ($($names,)+) = v;
                    HashKey::new([$($names.as_bytes()),+])
                }
            }
        )*
    };
}

impl_hashkey_from_tuple! {
    (T1);
    (T1, T2);
    (T1, T2, T3);
    (T1, T2, T3, T4);
    (T1, T2, T3, T4, T5);
    (T1, T2, T3, T4, T5, T6);
    (T1, T2, T3, T4, T5, T6, T7);
    (T1, T2, T3, T4, T5, T6, T7, T8);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17, T18);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19, T20);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19, T20, T21);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19, T20, T21, T22);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19, T20, T21, T22, T23);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19, T20, T21, T22, T23, T24);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19, T20, T21, T22, T23, T24, T25);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19, T20, T21, T22, T23, T24, T25, T26);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19, T20, T21, T22, T23, T24, T25, T26, T27);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19, T20, T21, T22, T23, T24, T25, T26, T27, T28);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19, T20, T21, T22, T23, T24, T25, T26, T27, T28, T29);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19, T20, T21, T22, T23, T24, T25, T26, T27, T28, T29, T30);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19, T20, T21, T22, T23, T24, T25, T26, T27, T28, T29, T30, T31);
    (T1, T2, T3, T4, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19, T20, T21, T22, T23, T24, T25, T26, T27, T28, T29, T30, T31, T32);
}

#[derive(Debug, Clone)]
pub struct UniqueHashIndex {
    pub keys: Vec<String>,
    rowids: HashMap<HashKey, usize, FxBuildHasher>,
}

impl UniqueHashIndex {
    pub fn new(keys: Vec<String>) -> Self {
        Self {
            keys,
            rowids: HashMap::default(),
        }
    }

    pub fn keys(&self) -> &Vec<String> {
        &self.keys
    }

    /// Reserve capacity for inserting `additional` indexes
    pub fn reserve(&mut self, additional: usize) {
        self.rowids.reserve(additional);
    }

    // /// Splits given key names into (valid_search_key, rest_of_the_keys)
    // pub fn supports<'a, 'b>(
    //     &'b self,
    //     cols: impl ExactSizeIterator<Item = &'a str>,
    // ) -> (&'b Vec<String>, Vec<&'a str>) {
    //     // Supported cols
    //     let mut cs: Vec<_> = Vec::with_capacity(cols.len());
    //     // Rest
    //     let mut rest: Vec<_> = Vec::with_capacity(cols.len());
    //     // Get equality columns
    //     for c in cols {
    //         if self.keys.iter().any(|k| k == c) {
    //             cs.push(c);
    //         } else {
    //             rest.push(c);
    //         }
    //     }
    //     if cs.len() == self.keys.len() {
    //         (&self.keys, rest)
    //     } else {
    //         cs.extend(rest);
    //         (&Vec::new(), cs)
    //     }
    // }

    pub fn get(&self, key: impl Into<HashKey>) -> Option<usize> {
        self.rowids.get(&key.into()).copied()
    }

    pub fn insert(&mut self, key: impl Into<HashKey>, val: usize) {
        if let Some(a) = self.rowids.insert(key.into(), val) {
            panic!("Primary Key violation, {:?}", a);
        }
    }

    pub fn insert_columns<'a>(
        &mut self,
        columns: &mut [impl Iterator<Item = &'a [u8]>],
        values: impl IntoIterator<Item = usize>,
    ) {
        for value in values {
            let key = HashKey::new(columns.iter_mut().map(|i| i.next().unwrap()));
            self.insert(key, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::types::{Type, text::Text};

    use super::*;

    fn keys<const N: usize>(keys: [&str; N]) -> Vec<String> {
        keys.iter().map(|s| s.to_string()).collect()
    }

    // #[test]
    // fn test_supports() {
    //     let index = UniqueHashIndex::new(keys(["column1", "column2", "column3"]));

    //     let (k, r) =
    //         index.supports(vec!["column2", "column4", "column6", "column1", "column3"].into_iter());
    //     assert_eq!(k, index.keys);
    //     assert_eq!(r.len(), 2);
    //     assert!(r.contains(&"column4"));
    //     assert!(r.contains(&"column6"));
    // }

    #[test]
    fn test_insert() {
        let mut index = UniqueHashIndex::new(keys(["column1", "column2"]));

        let col1 = [b"hello" as &[u8], b"yahho"];
        let col2 = [b"uhaha" as &[u8], b"ohohh"];

        index.insert_columns(&mut [col1.into_iter(), col2.into_iter()], [10, 20]);

        assert_eq!(
            Some(10),
            index.get(HashKey::new([b"hello" as &[u8], b"uhaha"]))
        );
        assert_eq!(
            Some(20),
            index.get(HashKey::new([b"yahho" as &[u8], b"ohohh"]))
        );
        assert_eq!(None, index.get(HashKey::new(col1)));

        index.insert(HashKey::new(col1), 30);
        assert_eq!(Some(30), index.get(HashKey::new(col1)));
    }

    #[test]
    fn test_insert_types() {
        let mut index = UniqueHashIndex::new(keys(["column1", "column2"]));

        let col1 = [b"hello" as &[u8], b"yahho"];
        let col2 = [b"uhaha" as &[u8], b"ohohh"];

        index.insert_columns(&mut [col1.into_iter(), col2.into_iter()], [10, 20]);

        assert_eq!(
            Some(10),
            index.get((
                &Text::input("hello", Type::new_text()).unwrap(),
                &Text::input("uhaha", Type::new_text()).unwrap()
            ))
        );

        assert_eq!(
            Some(20),
            index.get((
                &Text::input("yahho", Type::new_text()).unwrap(),
                &Text::input("ohohh", Type::new_text()).unwrap()
            ))
        );

        assert_eq!(None, index.get(HashKey::new(col1)));

        index.insert(HashKey::new(col1), 30);
        assert_eq!(Some(30), index.get(HashKey::new(col1)));
    }
}
