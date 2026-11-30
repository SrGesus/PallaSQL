//! Lazy-evaluated multi-map hashtable for efficient hash joins.
//!
//! The LazyMultiMap is a specialized hashtable designed for database hash join
//! operations. It supports multiple values per key and uses a two-phase approach:
//! 1. **Build phase**: Insert all entries without building hash table structure
//! 2. **Finalize phase**: Build the actual hash table for efficient lookups

use std::collections::LinkedList;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::ptr::NonNull;

use crate::utils::fx_hash::FxHasher;

/// Lazy-evaluated hashtable that supports multiple values per key.
pub struct LazyMultiMap<K, V> {
    /// Vector storing all key-value entries
    _entries: LinkedList<Vec<LazyMultiMapEntry<K, V>>>,
    /// Hash table with pointers to first entry for each bucket
    table: Vec<Option<NonNull<LazyMultiMapEntry<K, V>>>>,
    /// Bitmask for fast modulo operations
    mask: usize,
}

// TODO: make it actually sync caz it isn't
unsafe impl<K: Sync, V: Sync> Sync for LazyMultiMap<K, V> {}
unsafe impl<K, V> Send for LazyMultiMap<K, V> {}

/// Internal entry in the LazyMultiMap hash table.
///
/// Forms a linked list of entries that hash to the same bucket.
/// The `next` pointer chains entries with the same hash value.
pub struct LazyMultiMapEntry<K, V> {
    /// Pointer to next entry in the same hash bucket (null if last)
    next: Option<NonNull<LazyMultiMapEntry<K, V>>>,
    /// The key for this entry
    key: K,
    /// The value associated with this key
    val: V,
}

unsafe impl<K: Sync, V: Sync> Sync for LazyMultiMapEntry<K, V> {}
unsafe impl<K, V> Send for LazyMultiMapEntry<K, V> {}

impl<K, V> From<(K, V)> for LazyMultiMapEntry<K, V> {
    fn from((key, val): (K, V)) -> Self {
        LazyMultiMapEntry {
            next: None,
            key,
            val,
        }
    }
}

impl<K: Hash, V> LazyMultiMap<K, V> {
    pub fn new(mut entries: LinkedList<Vec<LazyMultiMapEntry<K, V>>>) -> Self {
        let size = entries
            .iter()
            .map(Vec::len)
            .max()
            .unwrap_or(0)
            .next_power_of_two();
        let mask = size - 1;
        let mut table: Vec<Option<NonNull<LazyMultiMapEntry<K, V>>>> = vec![None; size];

        for entry in &mut entries.iter_mut().flatten() {
            let idx = calculate_hash(&entry.key) & mask;
            if let Some(existing) = &mut table[idx] {
                entry.next = Some(*existing);
            }
            table[idx] = Some(NonNull::from_ref(entry));
        }
        LazyMultiMap {
            _entries: entries,
            table,
            mask,
        }
    }

    /// Retrieves all values associated with the given key.
    pub fn get(&self, key: K) -> LazyMultiMapEntryIterator<'_, K, V> {
        LazyMultiMapEntryIterator {
            ptr: *self.table.get(calculate_hash(&key) & self.mask).unwrap(),
            key,
            _marker: PhantomData,
        }
    }
}

// /// Builder for constructing LazyMultiMaps.
// pub struct LazyMultiMapBuilder<K, V> {
//     /// Vector storing all key-value entries during the build phase
//     entries: Vec<LazyMultiMapEntry<K, V>>,
// }

// impl<K: Hash, V> LazyMultiMapBuilder<K, V> {
//     /// Creates a new empty LazyMultiMapBuilder.
//     pub fn new() -> Self {
//         LazyMultiMapBuilder { entries: vec![] }
//     }

//     /// Inserts a key-value pair during the build phase.
//     ///
//     /// Appends the entry to the internal vector without any hash table
//     /// structure. Multiple values can be associated with the same key.
//     pub fn insert(&mut self, key: K, val: V) {
//         self.entries.push(LazyMultiMapEntry {
//             next: None,
//             key,
//             val,
//         });
//     }

//     /// Consumes the builder and creates an optimized LazyMultiMap.
//     ///
//     /// Builds the hash table structure from all inserted entries, creating
//     /// an optimized map for efficient lookups. The builder is consumed to
//     /// ensure no further insertions can occur.
//     pub fn finalize(mut self) -> LazyMultiMap<K, V> {
//         let size = self.entries.len().next_power_of_two();
//         let mask = size - 1;
//         let mut table: Vec<Option<NonNull<LazyMultiMapEntry<K, V>>>> = vec![None; size];
//         for entry in &mut self.entries {
//             let idx = calculate_hash(&entry.key) & mask;
//             if let Some(existing) = &mut table[idx] {
//                 entry.next = Some(*existing);
//             }
//             table[idx] = Some(NonNull::from_ref(entry));
//         }
//         LazyMultiMap {
//             _entries: self.entries,
//             table,
//             mask,
//         }
//     }
// }

// impl<K: Hash, V> Default for LazyMultiMapBuilder<K, V> {
// fn default() -> Self {
// Self::new()
// }
// }

/// Iterator over values in a LazyMultiMap for a specific key.
///
/// Traverses the linked list of entries that match the requested key,
/// yielding references to their values. Created by `LazyMultiMap::get()`.
pub struct LazyMultiMapEntryIterator<'a, K: 'a, V: 'a> {
    /// Current position in the linked list traversal
    ptr: Option<NonNull<LazyMultiMapEntry<K, V>>>,
    /// Key being searched for (used for equality comparison)
    key: K,
    /// Phantom data to track lifetime relationship
    _marker: PhantomData<&'a K>,
}

unsafe impl<'a, K: Sync, V: Sync> Sync for LazyMultiMapEntryIterator<'a, K, V> {}
unsafe impl<'a, K, V> Send for LazyMultiMapEntryIterator<'a, K, V> {}

impl<'a, K: PartialEq, V> Iterator for LazyMultiMapEntryIterator<'a, K, V> {
    type Item = &'a V;

    fn next(&mut self) -> Option<Self::Item> {
        while let Some(ptr) = self.ptr {
            let entry = unsafe { ptr.as_ref() };
            self.ptr = entry.next;
            if self.key == entry.key {
                return Some(&entry.val);
            }
        }
        None
    }
}

/// Calculates hash value for a given key.
///
/// Uses Rust's default hasher to compute a hash value that can be used for
/// bucket selection in the hash table.
fn calculate_hash<T: Hash>(t: &T) -> usize {
    let mut s = FxHasher::default();
    t.hash(&mut s);
    s.finish() as usize
}

#[cfg(test)]
mod tests {

    use rayon::iter::{ParallelBridge, ParallelIterator};

    use super::*;

    #[test]
    fn test_map() {
        let map = LazyMultiMap::new(
            (0..100)
                .step_by(2)
                .map(|key| (key, key + 1).into())
                .par_bridge()
                .collect_vec_list(),
        );

        for key in (0..100).step_by(2) {
            assert_eq!(map.get(key).collect::<Vec<_>>(), [&(key + 1)]);
        }

        for key in (1..100).step_by(2) {
            assert_eq!(map.get(key).count(), 0);
        }

        assert_eq!(map.get(-1).count(), 0);
        assert_eq!(map.get(1000).count(), 0);
    }

    #[test]
    fn test_map_duplicates() {
        let map = LazyMultiMap::new(
            (0..1000)
                .map(|val| (val % 10, val).into())
                .par_bridge()
                .collect_vec_list(),
        );

        // all values of a key are found, in any order
        for key in 0..10 {
            let mut vals = map.get(key).copied().collect::<Vec<_>>();
            vals.sort();
            assert_eq!(vals, (key..1000).step_by(10).collect::<Vec<_>>());
        }
        assert_eq!(map.get(10).count(), 0);
    }
}
