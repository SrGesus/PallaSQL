use std::{cmp::min, iter::zip};

use crate::{
    db::table::{
        column::Column,
        filter::Filter,
        index::{HashMapIndex, Index},
    },
    types::{AsType, ToType},
};

pub mod column;
pub mod filter;
pub mod index;

#[cfg(debug_assertions)]
pub const SEGMENT_SIZE: usize = 8_192;

// Causes stack overflows in debug mode but worth it in release
// Doubt would happen in release since the segment should not be in the stack
#[cfg(not(debug_assertions))]
pub const SEGMENT_SIZE: usize = 65_536;

/// Represents a database table with its schema information and data.
///
/// Contains metadata about table columns, types, as well as the actual
/// data (stored as column-store).
#[derive(Debug, Clone)]
pub struct Table {
    pub id: String,
    pub cols: Vec<Column<SEGMENT_SIZE>>,
    pub pk: HashMapIndex,
}

impl Table {
    pub fn new(id: String, cols: Vec<Column<SEGMENT_SIZE>>, pks: Vec<String>) -> Self {
        assert!(!cols.is_empty(), "Cannot create table with no columns.");

        Self {
            id,
            cols,
            pk: HashMapIndex::new(pks),
        }
    }

    pub fn count(&self) -> usize {
        // SAFETY: Table must have at least 1 column
        unsafe { self.cols.get(0).unwrap_unchecked().count() }
    }

    pub fn seg_rem(&self) -> usize {
        // SAFETY: Table must have at least 1 column
        unsafe { self.cols.get(0).unwrap_unchecked().seg_rem() }
    }

    pub fn push_rows(&mut self, mut rows: impl Iterator<Item: Iterator<Item: ToType>>) -> usize {
        let old_count = self.count();
        loop {
            let old_count = self.count();

            let mut rows: Vec<_> = rows.by_ref().take(min(SEGMENT_SIZE, 8_192)).collect();
            if rows.is_empty() {
                break;
            }

            for c in &mut self.cols {
                c.push(rows.iter_mut().map(|i| i.next().unwrap()));
            }

            self.update_pk(old_count);
        }

        return self.count() - old_count;
    }

    pub fn push_cols(&mut self, cols: impl Iterator<Item: ExactSizeIterator<Item: ToType>>) {
        let old_count = self.count();
        for (c, values) in zip(&mut self.cols, cols) {
            c.push(values);
        }
        self.update_pk(old_count);
    }

    #[hotpath::measure]
    fn update_pk(&mut self, start_row_id: usize) {
        let mut cols_bytes: Vec<_> = self
            .pk
            .keys()
            .iter()
            .map(|id| self.cols.iter().find(|c| c.id() == id).unwrap())
            .map(|c| (c, c.vec_bytes_content(start_row_id, c.count()).into_iter()))
            .collect();

        self.pk.reserve(self.count() - start_row_id);

        for row_id in start_row_id..self.count() {
            self.pk.insert(
                cols_bytes
                    .iter_mut()
                    .map(|(c, i)| (*c, i.by_ref().next().unwrap())),
                row_id,
            );
        }
    }

    // Get vec of row ids where filter on columns match
    pub fn rowid_where<'a, 'b: 'a, TT: AsType<'b>>(
        &'a self,
        filters: impl ExactSizeIterator<Item = (&'b str, Filter<TT>)>,
    ) -> Box<dyn Iterator<Item = usize> + 'a> {
        assert_ne!(0, filters.len());

        let filters: Vec<_> = filters.map(|(id, f)| (self.get(id).unwrap(), f)).collect();
        let (key, mut rest) = self.pk.supports(filters.into_iter());

        let mut first = if !key.is_empty() {
            Box::new(
                if let Some(m) = self.pk.get(key.into_iter()) {
                    vec![*m]
                } else {
                    vec![]
                }
                .into_iter(),
            )
        } else {
            let (c, f) = rest.pop().unwrap();
            c.scan(f)
        };

        // Assume only index is pk for now
        // Seek the other columns
        for (c, f) in rest {
            first = c.seek(first.into_iter(), f);
        }

        first
    }

    /// Get column view by id
    pub fn get(&self, id: &str) -> Option<&Column<SEGMENT_SIZE>> {
        self.cols.iter().find(|c| c.id() == id)
    }

    /// Get mutable column view by id
    pub fn get_mut(&mut self, id: &str) -> Option<&mut Column<SEGMENT_SIZE>> {
        self.cols.iter_mut().find(|c| c.id() == id)
    }
}
