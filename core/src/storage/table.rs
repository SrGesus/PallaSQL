use std::cmp::min;
use std::iter::zip;

use super::SEGMENT_SIZE;
use crate::index::hash::UniqueHashIndex;
use crate::storage::column::Column;
use crate::types::ToType;

/// Represents a database table with its schema information and data.
///
/// Contains metadata about table columns, types, as well as the actual
/// data (stored as column-store).
#[derive(Debug, Clone)]
#[repr(C)]
pub struct Table {
    pub id: String,
    pub cols: Vec<Column<SEGMENT_SIZE>>,
    pub pk: UniqueHashIndex,
}

impl Table {
    pub fn new(id: String, cols: Vec<Column<SEGMENT_SIZE>>, pks: Vec<String>) -> Self {
        assert!(!cols.is_empty(), "A Table must have columns.");

        Self {
            id,
            cols,
            pk: UniqueHashIndex::new(pks),
        }
    }

    pub fn count(&self) -> usize {
        // SAFETY: A Table must have columns.
        unsafe { self.cols.first().unwrap_unchecked().count() }
    }

    pub fn seg_rem(&self) -> usize {
        // SAFETY: A Table must have columns.
        unsafe { self.cols.first().unwrap_unchecked().seg_rem() }
    }

    pub fn push_rows(&mut self, mut rows: impl Iterator<Item: Iterator<Item: ToType>>) -> usize {
        let old_count = self.count();
        loop {
            let old_count = self.count();

            let mut rows: Vec<_> = rows.by_ref().take(min(self.seg_rem(), 8_192)).collect();
            if rows.is_empty() {
                break;
            }

            for c in &mut self.cols {
                c.push(rows.iter_mut().map(|i| i.next().unwrap()));
            }

            self.update_pk(old_count);
        }

        self.count() - old_count
    }

    pub fn push_cols(&mut self, cols: impl Iterator<Item: ExactSizeIterator<Item: ToType>>) {
        let old_count = self.count();
        for (c, values) in zip(&mut self.cols, cols) {
            c.push(values);
        }
        self.update_pk(old_count);
    }

    fn update_pk(&mut self, start_row_id: usize) {
        if self.pk.keys().is_empty() {
            return;
        }
        let count = self.count();

        self.pk.reserve(count - start_row_id);

        self.pk.insert_columns(
            &mut self
                .pk
                .keys()
                .iter()
                .map(|k| {
                    self.cols
                        .iter()
                        .find(move |c| c.id() == k)
                        .unwrap()
                        .iter_bytes(start_row_id..count)
                })
                .collect::<Vec<_>>(),
            start_row_id..count,
        );
    }

    // // Get vec of row ids where filter on columns match
    // pub fn rowid_where<'a, 'b: 'a, TT: AsType<'b>>(
    //     &'a self,
    //     filters: impl ExactSizeIterator<Item = (&'b str, Filter<TT>)>,
    // ) -> Box<dyn Iterator<Item = usize> + 'a> {
    //     assert_ne!(0, filters.len());

    //     let filters: Vec<_> = filters.map(|(id, f)| (self.get(id).unwrap(), f)).collect();
    //     let (key, mut rest) = self.pk.supports(filters.into_iter());

    //     let mut first = if !key.is_empty() {
    //         Box::new(
    //             if let Some(m) = self.pk.get(key.into_iter()) {
    //                 vec![*m]
    //             } else {
    //                 vec![]
    //             }
    //             .into_iter(),
    //         )
    //     } else {
    //         let (c, f) = rest.pop().unwrap();
    //         c.scan(f)
    //     };

    //     // Assume only index is pk for now
    //     // Seek the other columns
    //     for (c, f) in rest {
    //         first = c.seek(first.into_iter(), f);
    //     }

    //     first
    // }

    /// Get column view by id
    pub fn get(&self, id: &str) -> Option<&Column<SEGMENT_SIZE>> {
        self.cols.iter().find(|c| c.id() == id)
    }

    /// Get mutable column view by id
    pub fn get_mut(&mut self, id: &str) -> Option<&mut Column<SEGMENT_SIZE>> {
        self.cols.iter_mut().find(|c| c.id() == id)
    }
}

/// REMEMBER TO UPDATE INDEXES
#[macro_export]
macro_rules! push_row {
    ($table:expr, $($ty:ident : $val:expr),+ $(,)?) => {{
        let mut __i: usize = 0;
        $(
            $crate::storage::__push_row::$ty(&mut $table.cols[__i]).push(std::iter::once($val));
            __i += 1;
        )+
    }};
}

pub mod __push_row {
    use crate::storage::{Column, ColumnGen};
    use crate::types::prelude::*;

    pub fn Bool<const LEN: usize>(col: &mut Column<LEN>) -> &mut ColumnGen<LEN, Bool> {
        col.as_Bool_mut()
    }
    pub fn Integer<const LEN: usize>(col: &mut Column<LEN>) -> &mut ColumnGen<LEN, Integer> {
        col.as_Integer_mut()
    }
    pub fn Numeric<const LEN: usize>(col: &mut Column<LEN>) -> &mut ColumnGen<LEN, Numeric> {
        col.as_Numeric_mut()
    }
    pub fn Text<const LEN: usize>(col: &mut Column<LEN>) -> &mut ColumnGen<LEN, Text> {
        col.as_Text_mut()
    }
    pub fn Timestamp<const LEN: usize>(col: &mut Column<LEN>) -> &mut ColumnGen<LEN, Timestamp> {
        col.as_Timestamp_mut()
    }
}
