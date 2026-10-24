//! Column for column-store
//! Represented as a vector of segments with a fixed number of rows

use std::{mem::MaybeUninit, slice::SliceIndex};

use crate::{
    db::table::filter::Filter,
    types::{AsType as _, ToType, Type, TypeTrait, prelude::*},
};

/// Represents a Column Segment
// LEN is row capacity
pub struct Segment<const LEN: usize, T: TypeTrait> {
    pub items: [MaybeUninit<T>; LEN],
    pub min: usize,
    pub max: usize,
}

impl<const LEN: usize, T: TypeTrait> Segment<LEN, T> {
    /// Create new segment
    pub fn new() -> Self {
        Self {
            // SAFETY: to avoid leaks items must be dropped manually, done in Table
            items: [const { MaybeUninit::uninit() }; LEN],
            min: 0,
            max: 0,
        }
    }

    /// # Safety
    /// Calling this method if this segment is empty is undefined behaviour.
    pub unsafe fn min(&self) -> &T {
        unsafe { self.get_unchecked(self.min) }
    }

    /// # Safety
    /// Calling this method if this segment is empty is undefined behaviour.
    pub unsafe fn max(&self) -> &T {
        unsafe { self.get_unchecked(self.max) }
    }

    /// # Safety
    /// Calling this method with an index that includes uninitialized items or
    /// out-of-bounds is undefined behaviour.
    unsafe fn get_unchecked<I: SliceIndex<[T]>>(&self, index: I) -> &I::Output {
        unsafe { self.items.assume_init_ref().get_unchecked(index) }
    }

    /// # Safety
    /// Assumes there is no value at given idx, if there is it will be leaked
    unsafe fn write(&mut self, idx: usize, val: T) {
        // SAFETY: Must be uninited
        unsafe {
            self.items[idx].as_mut_ptr().write(val);
        }
        // SAFETY: We just wrote over it
        let val = unsafe { self.items[idx].assume_init_ref() };
        // SAFETY: Calling min and max is okay here because we're assuming if this is the
        // first write to this seg then idx is 0 and we will just be reading what we wrote
        if val < unsafe { self.min() } {
            self.min = idx;
        }
        if val > unsafe { self.max() } {
            self.max = idx;
        }
    }

    /// # Safety
    /// Assumes there is a value at given idx, if there isn't if T implements Drop it's UB
    unsafe fn overwrite(&mut self, idx: usize, val: T) {
        // SAFETY: Must be inited
        unsafe { *self.items[idx].assume_init_mut() = val };

        // SAFETY: We just wrote over it
        let val = unsafe { self.items[idx].assume_init_ref() };
        // SAFETY: Calling min and max is okay here because we're assuming if this is the
        // first write to this seg then idx is 0 and we will just be reading what we wrote
        if val < unsafe { self.min() } {
            self.min = idx;
        }
        if val > unsafe { self.max() } {
            self.max = idx;
        }
    }

    /// # Safety
    /// There must exist a segment with this seg_idx
    /// and slice 0..slice_idx must be initialized while slice_idx..slice_idx+values.len()
    /// not.
    pub unsafe fn push_unchecked(&mut self, slice_idx: usize, values: impl Iterator<Item = T>) {
        for (i, value) in values.enumerate() {
            // SAFETY: slice_idx + i must be inside bounds and uninit
            unsafe { self.write(slice_idx + i, value) };
        }
    }
}

pub struct ColumnGen<const LEN: usize, T: TypeTrait> {
    pub id: String,
    pub r#type: Type,
    pub segs: Vec<Segment<LEN, T>>,
    pub count: usize,
}

impl<const LEN: usize, T: TypeTrait> ColumnGen<LEN, T> {
    pub fn new(id: String, r#type: Type) -> Self {
        Self {
            id: id,
            r#type,
            segs: Vec::new(),
            count: 0,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.segs
            .iter()
            .flat_map(|s| unsafe { s.items.assume_init_ref() })
            .take(self.count)
    }

    pub fn get(&self, row_id: usize) -> &T {
        debug_assert!(row_id < self.count);

        unsafe {
            self.segs
                .get_unchecked(row_id / LEN)
                .get_unchecked(row_id % LEN)
        }
    }

    // Move to view
    pub fn scan(
        &self,
        (predicate, in_range): (impl Fn(&T) -> bool, impl Fn(&T, &T) -> bool),
    ) -> Vec<usize> {
        self.segs
            .iter()
            .enumerate()
            .filter_map(move |(seg_idx, seg)| {
                if unsafe { in_range(seg.min(), seg.max()) } {
                    Some(
                        unsafe { seg.get_unchecked(..LEN) }
                            .iter()
                            .enumerate()
                            .map(move |(i, v)| (seg_idx + i, v)),
                    )
                } else {
                    None
                }
            })
            .flatten()
            .filter_map(move |(i, v)| {
                if i < self.count && predicate(v) {
                    Some(i)
                } else {
                    None
                }
            })
            .collect()
    }

    // Move to view
    pub fn seek(
        &self,
        row_ids: impl Iterator<Item = usize>,
        (predicate, _): (impl Fn(&T) -> bool, impl Fn(&T, &T) -> bool),
    ) -> Vec<usize> {
        row_ids
            .into_iter()
            .filter(|row_id| {
                predicate(unsafe {
                    self.segs
                        .get_unchecked(row_id / LEN)
                        .get_unchecked(row_id % LEN)
                })
            })
            .collect()
    }

    fn seg_rem(&self) -> usize {
        LEN - (self.count % LEN)
    }

    fn push(&mut self, mut values: impl ExactSizeIterator<Item = T>) {
        for _ in 0..(self.count + values.len()) / LEN {
            self.segs.push(Segment::new());
        }
        loop {
            let seg_rem = self.seg_rem();

            let values = values.by_ref().take(seg_rem);

            let seg_idx = self.count / LEN;
            let slice_idx = self.count % LEN;

            self.count += values.len();

            // SAFETY:
            unsafe {
                self.segs
                    .get_unchecked_mut(seg_idx)
                    .push_unchecked(slice_idx, values);
            };
        }
    }

    pub fn update(&mut self, row_id: usize, val: T) {
        debug_assert!(row_id < self.count);
        unsafe {
            self.segs
                .get_unchecked_mut(row_id / LEN)
                .overwrite(row_id % LEN, val)
        };
    }
}

impl<const LEN: usize, T: TypeTrait> Drop for ColumnGen<LEN, T> {
    fn drop(&mut self) {
        for _ in self
            .segs
            .iter_mut()
            .map(|s| unsafe { s.items.assume_init_drop() })
            .take(self.count)
        {
            // Drop
        }
    }
}

pub enum Column<const LEN: usize> {
    Bool(ColumnGen<LEN, Bool>),
    Integer(ColumnGen<LEN, Integer>),
    Numeric(ColumnGen<LEN, Numeric>),
    Text(ColumnGen<LEN, Text>),
    Timestamp(ColumnGen<LEN, Timestamp>),
}

impl<const LEN: usize> Column<LEN> {
    pub fn r#type(&self) -> Type {
        match self {
            Column::Bool(c) => c.r#type,
            Column::Integer(c) => c.r#type,
            Column::Numeric(c) => c.r#type,
            Column::Text(c) => c.r#type,
            Column::Timestamp(c) => c.r#type,
        }
    }

    pub fn get<T: TypeTrait>(&self, row_id: usize) -> &T {
        match self {
            Column::Bool(c) => c.get(row_id).as_type(),
            Column::Integer(c) => c.get(row_id).as_type(),
            Column::Numeric(c) => c.get(row_id).as_type(),
            Column::Text(c) => c.get(row_id).as_type(),
            Column::Timestamp(c) => c.get(row_id).as_type(),
        }
    }

    pub fn get_bytes(&self, row_id: usize) -> &[u8] {
        match self {
            Column::Bool(c) => c.get(row_id).as_bytes(),
            Column::Integer(c) => c.get(row_id).as_bytes(),
            Column::Numeric(c) => c.get(row_id).as_bytes(),
            Column::Text(c) => c.get(row_id).as_bytes(),
            Column::Timestamp(c) => c.get(row_id).as_bytes(),
        }
    }

    /// Push values into column
    pub fn push(&mut self, values: impl ExactSizeIterator<Item: ToType>) {
        let r#type = self.r#type();
        match self {
            Column::Bool(c) => c.push(values.map(|v| v.to_type(r#type))),
            Column::Integer(c) => c.push(values.map(|v| v.to_type(r#type))),
            Column::Numeric(c) => c.push(values.map(|v| v.to_type(r#type))),
            Column::Text(c) => c.push(values.map(|v| v.to_type(r#type))),
            Column::Timestamp(c) => c.push(values.map(|v| v.to_type(r#type))),
        }
    }

    pub fn update(&mut self, row_id: usize, value: impl ToType) {
        let r#type = self.r#type();
        match self {
            Column::Bool(c) => c.update(row_id, value.to_type(r#type)),
            Column::Integer(c) => c.update(row_id, value.to_type(r#type)),
            Column::Numeric(c) => c.update(row_id, value.to_type(r#type)),
            Column::Text(c) => c.update(row_id, value.to_type(r#type)),
            Column::Timestamp(c) => c.update(row_id, value.to_type(r#type)),
        }
    }

    pub fn scan(&mut self, filter: Filter<impl ToType>) -> Vec<usize> {
        match self {
            Column::Bool(c) => filter.scan(c),
            Column::Integer(c) => filter.scan(c),
            Column::Numeric(c) => filter.scan(c),
            Column::Text(c) => filter.scan(c),
            Column::Timestamp(c) => filter.scan(c),
        }
    }

    pub fn seek<'a>(
        &mut self,
        row_ids: impl Iterator<Item = usize>,
        filter: Filter<impl ToType>,
    ) -> Vec<usize> {
        match self {
            Column::Bool(c) => filter.seek(row_ids, c),
            Column::Integer(c) => filter.seek(row_ids, c),
            Column::Numeric(c) => filter.seek(row_ids, c),
            Column::Text(c) => filter.seek(row_ids, c),
            Column::Timestamp(c) => filter.seek(row_ids, c),
        }
    }
}
