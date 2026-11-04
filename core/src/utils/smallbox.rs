//! A Box that stores small amount of bytes inline, inspired by smallvec

use core::hash;
use core::{
    ops,
    ptr::{NonNull, slice_from_raw_parts, slice_from_raw_parts_mut},
};

/// Box that stores an array of u8 which is inlined if it has less than 16 bytes
#[derive(Debug)]
pub enum SmallBox<const INLINE: usize = 16> {
    Inline([u8; INLINE], usize),
    Heap(NonNull<u8>, usize),
}

impl<const INLINE: usize> SmallBox<INLINE> {
    fn heap_from_box(value: Box<[u8]>) -> Self {
        let len = value.len();
        Self::Heap(NonNull::new(Box::leak(value).as_mut_ptr()).unwrap(), len)
    }

    #[inline]
    fn as_slice(&self) -> &[u8] {
        match self {
            SmallBox::Inline(slice, len) => &slice[..*len],
            SmallBox::Heap(ptr, len) => unsafe {
                slice_from_raw_parts(ptr.as_ptr(), *len).as_ref_unchecked()
            },
        }
    }
}

impl<const INLINE: usize> FromIterator<u8> for SmallBox<INLINE> {
    #[inline]
    fn from_iter<I: IntoIterator<Item = u8>>(iterable: I) -> SmallBox<INLINE> {
        let mut iter = iterable.into_iter().peekable();
        let mut inlined = [0; INLINE];
        let mut i = 0;
        for r in &mut inlined {
            if let Some(v) = iter.next() {
                *r = v;
                i += 1;
            } else {
                break;
            }
        }
        if iter.peek().is_some() {
            let value: Box<[u8]> = inlined.into_iter().chain(iter).collect();
            Self::heap_from_box(value)
        } else {
            Self::Inline(inlined, i)
        }
    }
}

impl<'a, const INLINE: usize> FromIterator<&'a u8> for SmallBox<INLINE> {
    #[inline]
    fn from_iter<I: IntoIterator<Item = &'a u8>>(iterable: I) -> SmallBox<INLINE> {
        iterable.into_iter().copied().collect()
    }
}

impl<const INLINE: usize> Drop for SmallBox<INLINE> {
    fn drop(&mut self) {
        if let SmallBox::Heap(ptr, len) = self {
            let slice = slice_from_raw_parts_mut(ptr.as_ptr(), *len);
            drop(unsafe { Box::from_raw(slice) });
        }
    }
}

impl<const INLINE: usize> From<Box<[u8]>> for SmallBox<INLINE> {
    #[inline]
    fn from(value: Box<[u8]>) -> Self {
        let len = value.len();
        if len > INLINE {
            Self::heap_from_box(value)
        } else {
            let mut inlined = [0; INLINE];
            inlined[..len].copy_from_slice(&value);
            Self::Inline(inlined, len)
        }
    }
}

impl<const INLINE: usize> ops::Deref for SmallBox<INLINE> {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &Self::Target {
        self.as_slice()
    }
}

impl<const INLINE: usize> hash::Hash for SmallBox<INLINE> {
    #[inline]
    fn hash<H: hash::Hasher>(&self, state: &mut H) {
        (**self).hash(state);
    }
}

impl<const INLINE: usize> PartialEq for SmallBox<INLINE> {
    #[inline]
    fn eq(&self, other: &SmallBox<INLINE>) -> bool {
        self[..] == other[..]
    }
}

impl<const INLINE: usize> PartialOrd for SmallBox<INLINE> {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(Ord::cmp(&self[..], &other[..]))
    }
}

impl<const INLINE: usize> Eq for SmallBox<INLINE> {}

impl<const INLINE: usize> Ord for SmallBox<INLINE> {
    #[inline]
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        Ord::cmp(&self[..], &other[..])
    }
}

impl<const INLINE: usize> Clone for SmallBox<INLINE> {
    fn clone(&self) -> Self {
        match self {
            Self::Inline(arg0, len) => Self::Inline(*arg0, *len),
            Self::Heap(_, _) => {
                let value = Box::from(self.as_slice());
                Self::heap_from_box(value)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, iter};

    use crate::utils::smallbox::SmallBox;

    fn suc(n: usize) -> impl Iterator<Item = u8> {
        iter::repeat(())
            .enumerate()
            .map(|(i, ())| i as u8 + 1)
            .take(n)
    }

    #[test]
    fn test_collect() {
        let smallbox: SmallBox = [1, 2, 3].iter().collect();
        match smallbox {
            SmallBox::Inline(arr, 3) => {
                assert_eq!(1, arr[0]);
                assert_eq!(2, arr[1]);
                assert_eq!(3, arr[2]);
                assert_eq!(0, arr[3]);
            }
            _ => unreachable!(),
        }

        let smallbox: SmallBox = suc(20).collect();
        match smallbox {
            SmallBox::Heap(ptr, 20) => {
                assert_eq!(20, *unsafe { ptr.add(19).as_ref() });
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn test_hash() {
        let smallbox: SmallBox = [1, 2, 3].iter().collect();

        let smallbox_2: SmallBox = suc(20).collect();

        let mut hashmap = HashMap::new();
        hashmap.insert(smallbox, 1);
        hashmap.insert(smallbox_2, 2);

        assert_eq!(1, *hashmap.get(&suc(3).collect()).unwrap());
        assert_eq!(2, *hashmap.get(&suc(20).collect()).unwrap());
    }
}
