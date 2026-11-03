//! Simple hash index implementation that only works when each key is unique.

// Significantly faster, it being non-cryptograph is not a problem
use rustc_hash::FxHashMap;

// Keeps small (<16B) keys inlined
use smallvec::SmallVec;

#[derive(Debug, Clone, Hash, Eq, PartialEq, PartialOrd, Ord)]
#[repr(transparent)]
pub struct HashKey {
    v: SmallVec<[u8; 16]>,
}

impl HashKey {
    pub fn new<'a>(key: impl IntoIterator<Item = &'a [u8]>) -> Self {
        Self {
            v: key.into_iter().flatten().copied().collect(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct UniqueHashIndex {
    pub keys: Vec<String>,
    rowids: FxHashMap<HashKey, usize>,
}

impl UniqueHashIndex {
    pub fn new(mut keys: Vec<String>) -> Self {
        keys.sort();
        Self {
            keys,
            rowids: FxHashMap::default(),
        }
    }

    pub fn keys(&self) -> &Vec<String> {
        &self.keys
    }

    /// Reserve capacity for inserting `additional` indexes
    pub fn reserve(&mut self, additional: usize) {
        self.rowids.reserve(additional);
    }

    /// Splits given key names into (valid_search_key, rest_of_the_keys)
    pub fn supports<'a>(
        &self,
        cols: impl ExactSizeIterator<Item = &'a str>,
    ) -> (Vec<&'a str>, Vec<&'a str>) {
        // Supported cols
        let mut cs: Vec<_> = Vec::with_capacity(cols.len());
        // Rest
        let mut rest: Vec<_> = Vec::with_capacity(cols.len());
        // Get equality columns
        for c in cols {
            if self.keys.iter().any(|k| k == c) {
                cs.push(c);
            } else {
                rest.push(c);
            }
        }
        if cs.len() == self.keys.len() {
            cs.sort();
            (cs, rest)
        } else {
            cs.extend(rest);
            (Vec::new(), cs)
        }
    }

    pub fn get(&self, key: HashKey) -> Option<usize> {
        self.rowids.get(&key).copied()
    }

    pub(crate) fn insert(&mut self, key: HashKey, val: usize) {
        if let Some(a) = self.rowids.insert(key, val) {
            panic!("Primary Key violation, {}", a);
        }
    }

    pub(crate) fn insert_columns<'a>(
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
    use super::*;

    fn keys<const N: usize>(keys: [&str; N]) -> Vec<String> {
        keys.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn test_supports() {
        let index = UniqueHashIndex::new(keys(["column1", "column2", "column3"]));

        let (k, r) =
            index.supports(vec!["column2", "column4", "column6", "column1", "column3"].into_iter());
        assert_eq!(k, index.keys);
        assert_eq!(r.len(), 2);
        assert!(r.contains(&"column4"));
        assert!(r.contains(&"column6"));
    }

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
}
