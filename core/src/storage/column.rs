#![allow(clippy::assertions_on_constants)]

use std::{mem::MaybeUninit, ops::Range, slice::SliceIndex};

use rayon::{iter::plumbing::Producer, prelude::*};

use crate::{
    debug_unreachable,
    types::{ToType, prelude::*},
};

// Add min and max in segments to skip entire segments in scans
const MIN_MAX_SEG: bool = false;

#[derive(Debug)]
struct Segment<const LEN: usize, T: TypeTrait> {
    items: [MaybeUninit<T>; LEN],
    min: usize,
    max: usize,
}

impl<const LEN: usize, T: TypeTrait> Segment<LEN, T> {
    /// # Leaks
    /// Assumes there is no value at given idx, if there is it will be leaked
    fn write(&mut self, idx: usize, val: T) {
        // SAFETY: Must be uninited
        unsafe {
            self.items[idx].as_mut_ptr().write(val);
        }
        if MIN_MAX_SEG {
            // SAFETY: idx is inited for sure
            unsafe { self.update_min_max(idx) };
        }
    }

    /// # Safety
    /// Assumes there is a value at given idx, if there isn't if T implements Drop it's UB
    unsafe fn overwrite(&mut self, idx: usize, val: T) {
        // SAFETY: Must be inited
        unsafe { *self.items[idx].assume_init_mut() = val };

        if MIN_MAX_SEG {
            // SAFETY: idx is inited for sure
            unsafe { self.update_min_max(idx) };
        }
    }

    /// # Safety
    /// There must exist a segment with this seg_idx
    /// and slice 0..slice_idx must be initialized while slice_idx..slice_idx+values.len()
    /// not.
    unsafe fn push_unchecked(&mut self, slice_idx: usize, values: impl Iterator<Item = T>) {
        for (i, value) in values.enumerate() {
            // SAFETY: slice_idx + i must be inside bounds and uninit
            self.write(slice_idx + i, value);
        }
    }

    /// # Safety
    /// Calling this method if this segment is empty is undefined behaviour.
    unsafe fn min(&self) -> &T {
        assert!(MIN_MAX_SEG);
        unsafe { self.get_unchecked(self.min) }
    }

    /// # Safety
    /// Calling this method if this segment is empty is undefined behaviour.
    unsafe fn max(&self) -> &T {
        assert!(MIN_MAX_SEG);
        unsafe { self.get_unchecked(self.max) }
    }

    /// # Safety
    /// Calling this method with an index that includes uninitialized items or
    /// out-of-bounds is undefined behaviour.
    unsafe fn get_unchecked<I: SliceIndex<[T]>>(&self, index: I) -> &I::Output {
        unsafe { self.items.assume_init_ref().get_unchecked(index) }
    }

    /// # Safety
    /// Row idx must be a valid initialized value
    unsafe fn update_min_max(&mut self, idx: usize) {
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
}

impl<const LEN: usize, T: TypeTrait> Default for Segment<LEN, T> {
    /// Create new segment
    fn default() -> Self {
        Self {
            // SAFETY: to avoid leaks items must be dropped manually, done in Table
            items: [const { MaybeUninit::uninit() }; LEN],
            min: 0,
            max: 0,
        }
    }
}

pub struct ColumnIterator<'a, const LEN: usize, T: TypeTrait> {
    segs: &'a [Segment<LEN, T>],
    seg_idx: usize,
    slice_idx: usize,
    count: usize,
}

impl<'a, const LEN: usize, T: TypeTrait> Iterator for ColumnIterator<'a, LEN, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        if self.len() == 0 {
            None
        } else {
            let value =
                Some(unsafe { self.segs[self.seg_idx].items[self.slice_idx].assume_init_ref() });
            self.slice_idx += 1;
            if self.slice_idx >= LEN {
                self.slice_idx = 0;
                self.seg_idx += 1;
            }
            value
        }
    }
}

impl<'a, const LEN: usize, T: TypeTrait> DoubleEndedIterator for ColumnIterator<'a, LEN, T> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.count > 0 {
            self.count -= 1;
            Some(unsafe { self.segs[self.count / LEN].items[self.count % LEN].assume_init_ref() })
        } else {
            None
        }
    }
}

impl<'a, const LEN: usize, T: TypeTrait> ExactSizeIterator for ColumnIterator<'a, LEN, T> {
    fn len(&self) -> usize {
        self.count - (self.seg_idx * LEN + self.slice_idx)
    }
}

pub struct ParallelColumnIterator<'a, const LEN: usize, T: TypeTrait>(ColumnIterator<'a, LEN, T>);

impl<'a, const LEN: usize, T: TypeTrait> Producer for ParallelColumnIterator<'a, LEN, T> {
    type Item = &'a T;

    type IntoIter = ColumnIterator<'a, LEN, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.0
    }

    fn split_at(self, index: usize) -> (Self, Self) {
        assert!(index <= self.len());
        let slice2_idx = self.0.slice_idx + index;
        let seg2_idx = self.0.seg_idx + slice2_idx / LEN;
        let slice2_idx = slice2_idx % LEN;
        (
            Self(ColumnIterator {
                segs: self.0.segs,
                seg_idx: self.0.seg_idx,
                slice_idx: self.0.slice_idx,
                count: (self.0.seg_idx * LEN + self.0.slice_idx) + index,
            }),
            Self(ColumnIterator {
                segs: self.0.segs,
                seg_idx: seg2_idx,
                slice_idx: slice2_idx,
                count: self.0.count,
            }),
        )
    }
}

impl<'a, const LEN: usize, T: TypeTrait> ParallelIterator for ParallelColumnIterator<'a, LEN, T> {
    type Item = &'a T;

    fn drive_unindexed<C>(self, consumer: C) -> C::Result
    where
        C: rayon::iter::plumbing::UnindexedConsumer<Self::Item>,
    {
        rayon::iter::plumbing::bridge(self, consumer)
    }

    fn opt_len(&self) -> Option<usize> {
        Some(self.len())
    }
}

impl<'a, const LEN: usize, T: TypeTrait> IndexedParallelIterator
    for ParallelColumnIterator<'a, LEN, T>
{
    fn len(&self) -> usize {
        self.0.len()
    }

    fn drive<C: rayon::iter::plumbing::Consumer<Self::Item>>(self, consumer: C) -> C::Result {
        rayon::iter::plumbing::bridge(self, consumer)
    }

    fn with_producer<CB: rayon::iter::plumbing::ProducerCallback<Self::Item>>(
        self,
        callback: CB,
    ) -> CB::Output {
        callback.callback(self)
    }
}

#[derive(Debug)]
pub struct ColumnGen<const LEN: usize, T: TypeTrait> {
    // Column name
    pub id: String,
    // Column type
    pub r#type: Type,
    /// Segments in column
    segs: Vec<Segment<LEN, T>>,
    /// Number of rows in table
    pub count: usize, // for simplifying the interface
}

impl<const LEN: usize, T: TypeTrait> Clone for ColumnGen<LEN, T> {
    fn clone(&self) -> Self {
        Self {
            id: self.id.clone(),
            r#type: self.r#type,
            segs: Vec::new(),
            count: 0,
        }
    }
}

impl<const LEN: usize, T: TypeTrait> ColumnGen<LEN, T> {
    pub fn new(id: String, r#type: Type) -> Self {
        Self {
            id,
            r#type,
            segs: vec![],
            count: 0,
        }
    }

    pub fn iter(&self) -> ColumnIterator<'_, LEN, T> {
        ColumnIterator {
            segs: &self.segs,
            seg_idx: 0,
            slice_idx: 0,
            count: self.count,
        }
    }

    pub fn par_iter(&self) -> ParallelColumnIterator<'_, LEN, T> {
        ParallelColumnIterator(self.iter())
    }

    pub fn iter_range(&self, range: Range<usize>) -> impl Iterator<Item = &T> {
        let start_seg = range.start / LEN;
        unsafe {
            self.segs.get_unchecked(start_seg).items.assume_init_ref()[range.start % LEN..]
                .iter()
                .chain(
                    self.segs[start_seg + 1..]
                        .iter()
                        .flat_map(|s| s.items.assume_init_ref()),
                )
        }
        .take(range.end - range.start)
    }

    pub fn get(&self, row_id: usize) -> &T {
        debug_assert!(row_id < self.count);

        unsafe {
            self.segs
                .get_unchecked(row_id / LEN)
                .get_unchecked(row_id % LEN)
        }
    }

    pub fn seg_rem(&self) -> usize {
        LEN - (self.count % LEN)
    }

    pub fn reserve(&mut self, needed: usize) {
        for _ in self.segs.len()..needed {
            self.segs.push(Segment::default());
        }
    }

    pub fn push(&mut self, mut values: impl ExactSizeIterator<Item = T>) {
        self.reserve((self.count + values.len()) / LEN + 1);

        while values.len() > 0 {
            let seg_rem = self.seg_rem();

            let values = values.by_ref().take(seg_rem);

            self.push_unchecked(values);
        }
    }

    /// Pushes an amount of values that is guaranteed to fit in the first non-full segment
    pub fn push_unchecked(&mut self, values: impl ExactSizeIterator<Item = T>) {
        debug_assert!(values.len() <= self.seg_rem());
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

    pub fn update(&mut self, row_id: usize, val: T) {
        debug_assert!(row_id < self.count);
        unsafe {
            self.segs
                .get_unchecked_mut(row_id / LEN)
                .overwrite(row_id % LEN, val)
        };
    }

    pub fn seek_eq<'a>(
        &'a self,
        val: &'a T,
        rows: impl Iterator<Item = usize> + 'a,
    ) -> impl Iterator<Item = usize> + 'a {
        rows.filter(move |row_id| self.get(*row_id) == val)
    }

    pub fn scan_eq(&self, val: &T) -> impl Iterator<Item = usize> {
        self.iter()
            .enumerate()
            .filter_map(move |(idx, v)| if val == v { Some(idx) } else { None })
    }
}

impl<const LEN: usize, T: TypeTrait> Drop for ColumnGen<LEN, T> {
    fn drop(&mut self) {
        for v in self
            .segs
            .iter_mut()
            .flat_map(|s| s.items.iter_mut())
            .take(self.count)
        {
            // Drop
            unsafe { v.assume_init_drop() };
        }
    }
}

/// A Column of any type.
///
/// A sequence of Segments that each have LEN elements
#[derive(Debug, Clone)]
pub enum Column<const LEN: usize> {
    Bool(ColumnGen<LEN, Bool>),
    Integer(ColumnGen<LEN, Integer>),
    Numeric(ColumnGen<LEN, Numeric>),
    Text(ColumnGen<LEN, Text>),
    Timestamp(ColumnGen<LEN, Timestamp>),
}

impl<const LEN: usize> Column<LEN> {
    pub fn new(id: String, r#type: Type) -> Self {
        match r#type.r#type() {
            Tag::Bool => Self::Bool(<ColumnGen<LEN, Bool>>::new(id, r#type)),
            Tag::Integer => Self::Integer(<ColumnGen<LEN, Integer>>::new(id, r#type)),
            Tag::Numeric => Self::Numeric(<ColumnGen<LEN, Numeric>>::new(id, r#type)),
            Tag::VarChar | Tag::Char | Tag::Text => {
                Self::Text(<ColumnGen<LEN, Text>>::new(id, r#type))
            }
            Tag::Timestamp => Self::Timestamp(<ColumnGen<LEN, Timestamp>>::new(id, r#type)),
        }
    }

    pub fn as_Bool(&self) -> &ColumnGen<LEN, Bool> {
        match self {
            Column::Bool(col) => col,
            _ => debug_unreachable!(),
        }
    }
    pub fn as_Integer(&self) -> &ColumnGen<LEN, Integer> {
        match self {
            Column::Integer(col) => col,
            _ => debug_unreachable!(),
        }
    }
    pub fn as_Numeric(&self) -> &ColumnGen<LEN, Numeric> {
        match self {
            Column::Numeric(col) => col,
            _ => debug_unreachable!(),
        }
    }
    pub fn as_Text(&self) -> &ColumnGen<LEN, Text> {
        match self {
            Column::Text(col) => col,
            _ => debug_unreachable!(),
        }
    }
    pub fn as_Timestamp(&self) -> &ColumnGen<LEN, Timestamp> {
        match self {
            Column::Timestamp(col) => col,
            _ => debug_unreachable!(),
        }
    }
    pub fn as_Bool_mut(&mut self) -> &mut ColumnGen<LEN, Bool> {
        match self {
            Column::Bool(col) => col,
            _ => debug_unreachable!(),
        }
    }
    pub fn as_Integer_mut(&mut self) -> &mut ColumnGen<LEN, Integer> {
        match self {
            Column::Integer(col) => col,
            _ => debug_unreachable!(),
        }
    }
    pub fn as_Numeric_mut(&mut self) -> &mut ColumnGen<LEN, Numeric> {
        match self {
            Column::Numeric(col) => col,
            _ => debug_unreachable!(),
        }
    }
    pub fn as_Text_mut(&mut self) -> &mut ColumnGen<LEN, Text> {
        match self {
            Column::Text(col) => col,
            _ => debug_unreachable!(),
        }
    }
    pub fn as_Timestamp_mut(&mut self) -> &mut ColumnGen<LEN, Timestamp> {
        match self {
            Column::Timestamp(col) => col,
            _ => debug_unreachable!(),
        }
    }

    pub fn id(&self) -> &str {
        match self {
            Column::Bool(c) => &c.id,
            Column::Integer(c) => &c.id,
            Column::Numeric(c) => &c.id,
            Column::Text(c) => &c.id,
            Column::Timestamp(c) => &c.id,
        }
    }

    pub fn r#type(&self) -> Type {
        match self {
            Column::Bool(c) => c.r#type,
            Column::Integer(c) => c.r#type,
            Column::Numeric(c) => c.r#type,
            Column::Text(c) => c.r#type,
            Column::Timestamp(c) => c.r#type,
        }
    }

    pub fn count(&self) -> usize {
        match self {
            Column::Bool(c) => c.count,
            Column::Integer(c) => c.count,
            Column::Numeric(c) => c.count,
            Column::Text(c) => c.count,
            Column::Timestamp(c) => c.count,
        }
    }

    pub fn seg_rem(&self) -> usize {
        match self {
            Column::Bool(c) => c.seg_rem(),
            Column::Integer(c) => c.seg_rem(),
            Column::Numeric(c) => c.seg_rem(),
            Column::Text(c) => c.seg_rem(),
            Column::Timestamp(c) => c.seg_rem(),
        }
    }

    pub fn reserve(&mut self, needed: usize) {
        match self {
            Column::Bool(c) => c.reserve(needed),
            Column::Integer(c) => c.reserve(needed),
            Column::Numeric(c) => c.reserve(needed),
            Column::Text(c) => c.reserve(needed),
            Column::Timestamp(c) => c.reserve(needed),
        }
    }

    /// Get content representation (not memory representation)
    pub fn iter_bytes<'a>(
        &'a self,
        range: Range<usize>,
    ) -> Box<dyn Iterator<Item = &'a [u8]> + 'a> {
        match self {
            Column::Bool(c) => Box::new(c.iter_range(range).map(|i| i.as_bytes())),
            Column::Integer(c) => Box::new(c.iter_range(range).map(|i| i.as_bytes())),
            Column::Numeric(c) => Box::new(c.iter_range(range).map(|i| i.as_bytes())),
            Column::Text(c) => Box::new(c.iter_range(range).map(|i| i.as_bytes())),
            Column::Timestamp(c) => Box::new(c.iter_range(range).map(|i| i.as_bytes())),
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

    /// Push values into column
    pub fn push_unchecked(&mut self, values: impl ExactSizeIterator<Item: ToType>) {
        let r#type = self.r#type();
        match self {
            Column::Bool(c) => c.push_unchecked(values.map(|v| v.to_type(r#type))),
            Column::Integer(c) => c.push_unchecked(values.map(|v| v.to_type(r#type))),
            Column::Numeric(c) => c.push_unchecked(values.map(|v| v.to_type(r#type))),
            Column::Text(c) => c.push_unchecked(values.map(|v| v.to_type(r#type))),
            Column::Timestamp(c) => c.push_unchecked(values.map(|v| v.to_type(r#type))),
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_push() {
        let mut col = ColumnGen::<50, Text>::new("column".to_owned(), Type::new_text());

        let repeat: Vec<_> = std::iter::repeat_n(
            Text::input("HARO EVERYNYAN!", Type::new_text()).unwrap(),
            90,
        )
        .collect();
        col.push(repeat.clone().into_iter());

        assert_eq!(90, col.count);
        assert_eq!(90, col.iter().len());
        assert!(col.iter().all(|i| i.as_str() == "HARO EVERYNYAN!"));
        assert!(col.iter().rev().all(|i| i.as_str() == "HARO EVERYNYAN!"));
        assert_eq!(
            repeat.iter().collect::<Vec<_>>(),
            col.iter().collect::<Vec<_>>()
        );
        drop(col);
    }

    #[test]
    fn test_split_at() {
        let mut col = ColumnGen::<50, Integer>::new("column".to_owned(), Type::new_integer());

        let repeat: Vec<_> = (0..90).map(|i| Integer { value: i }).collect();

        col.push(repeat.clone().into_iter());

        assert_eq!(
            (0..10).collect::<Vec<_>>(),
            col.par_iter()
                .split_at(10)
                .0
                .0
                .map(|i| i.value)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            (10..90).collect::<Vec<_>>(),
            col.par_iter()
                .split_at(10)
                .1
                .0
                .map(|i| i.value)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            (0..0).collect::<Vec<_>>(),
            col.par_iter()
                .split_at(90)
                .1
                .0
                .map(|i| i.value)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            (0..90).collect::<Vec<_>>(),
            col.par_iter()
                .split_at(90)
                .0
                .0
                .map(|i| i.value)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            (0..1).collect::<Vec<_>>(),
            col.par_iter()
                .split_at(1)
                .0
                .0
                .map(|i| i.value)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            (1..90).collect::<Vec<_>>(),
            col.par_iter()
                .split_at(1)
                .1
                .0
                .map(|i| i.value)
                .collect::<Vec<_>>()
        );

        assert_eq!(
            (0..10).collect::<Vec<_>>(),
            col.par_iter()
                .split_at(10)
                .0
                .map(|i| i.value)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            (10..90).collect::<Vec<_>>(),
            col.par_iter()
                .split_at(10)
                .1
                .map(|i| i.value)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            (0..0).collect::<Vec<_>>(),
            col.par_iter()
                .split_at(90)
                .1
                .map(|i| i.value)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            (0..90).collect::<Vec<_>>(),
            col.par_iter()
                .split_at(90)
                .0
                .map(|i| i.value)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            (0..1).collect::<Vec<_>>(),
            col.par_iter()
                .split_at(1)
                .0
                .map(|i| i.value)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            (1..90).collect::<Vec<_>>(),
            col.par_iter()
                .split_at(1)
                .1
                .map(|i| i.value)
                .collect::<Vec<_>>()
        );
    }
}
