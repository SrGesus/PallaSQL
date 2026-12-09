use std::{alloc, io::IoSlice, sync::mpsc, thread::JoinHandle};

pub mod fx_hash;
pub mod lazy_hashmap;
pub mod smallbox;
pub mod sort;

pub use sort::ExtraParallelSorts;

pub trait Output: Send {
    fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> Result<(), String>;
}

impl<T: std::io::Write + Send> Output for T {
    fn write_all_vectored(&mut self, mut bufs: &mut [IoSlice<'_>]) -> Result<(), String> {
        while !bufs.is_empty() {
            match self.write_vectored(bufs) {
                Ok(0) => Err("failed to write whole buffer".to_string())?,
                Ok(n) => IoSlice::advance_slices(&mut bufs, n),
                Err(e) => Err(e.to_string())?,
            }
        }
        Ok(())
    }
}

/// UB if `T` is not valid when all bits are zero (e.g. `&T`, `Box`, `bool`, `char`, `NonZero*`).
unsafe fn zeroed_vec<T>(len: usize) -> Vec<T> {
    let layout = alloc::Layout::array::<T>(len).unwrap();
    let ptr = unsafe { alloc::alloc(layout) };
    if ptr.is_null() {
        alloc::handle_alloc_error(layout);
    }
    unsafe { Vec::from_raw_parts(ptr.cast::<T>(), len, len) }
}

// The only reason these traits exist is in codegen we want a take method with the same
// name that for normal iterators takes the first n and for paralel iterators takes any n
// because only when we have a normal iterator things are sorted
pub trait TakeableIter<I>: Sized {
    fn take_any(self, n: usize) -> std::iter::Take<Self>;
}

impl<I, T: Iterator<Item = I>> TakeableIter<I> for T {
    fn take_any(self, n: usize) -> std::iter::Take<Self> {
        self.take(n)
    }
}

// impl<I, T: ParallelIterator<Item = I>> TakeablePar<I> for T {
//     fn take_(self, n: usize) -> rayon::iter::TakeAny<Self> {
//         if let Ok(indexed) = cast!(self, IndexedParallelIterator<Item = I>) {
//             indexed.take(n)
//         } else {
//             self.take_any(n)
//         }
//     }
// }

pub fn spawn_print_thread(
    mut out: &'static mut (dyn std::io::Write + Send),
) -> (mpsc::Sender<Box<str>>, JoinHandle<Result<(), String>>) {
    let (out_send, out_recv) = std::sync::mpsc::channel::<Box<str>>();

    let handle = std::thread::spawn(move || {
        let mut buf = Vec::with_capacity(1024);
        while let Ok(first) = out_recv.recv() {
            buf.clear();
            buf.push(first);
            for another in out_recv.try_iter().take(1023) {
                buf.push(another);
            }
            Output::write_all_vectored(
                &mut out,
                &mut buf
                    .iter()
                    .map(|b| IoSlice::new(b.as_bytes()))
                    .collect::<Box<_>>(),
            )
            .map_err(|e| e.to_string())?;
        }
        Ok::<(), String>(())
    });

    (out_send, handle)
}

/// `panic!()` in debug builds, optimization hint in release.
#[macro_export]
macro_rules! debug_unreachable {
    () => {
        debug_unreachable!("entered unreachable code")
    };
    ($e:expr) => {
        if cfg!(debug_assertions) {
            panic!($e);
        } else {
            unsafe { std::hint::unreachable_unchecked() }
        }
    };
}

/// `std::iter::zip()` but for arbitrary number of arguments, like from itertools.
#[macro_export]
macro_rules! zip {
    (@closure $p:pat => $tup:expr) => {
        |$p| $tup
    };
    ( @closure $p:pat => ( $($tup:tt)* ) , $_iter:expr $( , $tail:expr )* ) => {
        $crate::zip!(@closure (b, $p) => ( b, $($tup)* ) $( , $tail )*)
    };

    (@no_map $first:expr $(,)?) => {
        $crate::zip!($first)
    };
    ( @no_map $first:expr, $($rest:expr),+ $(,)? ) => {
        $first.zip($crate::zip!(@no_map $($rest),+))
    };

    // base cases
    ($x:expr) => ($x);
    ($x:expr, $y:expr $(,)?) => ($x.zip($y));

    // 2 >
    ( $x:expr, $($y:expr),+ $(,)? ) => {
        $x.zip($crate::zip!(@no_map $($y),+))
            .map($crate::zip!(@closure a => (a) $( , $y )+))
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_zip() {
        for a in zip!(["a"].iter()) {
            assert_eq!(&"a", a);
        }

        for (a, b) in zip!(["a"].iter(), ["b"].iter()) {
            assert_eq!(&"a", a);
            assert_eq!(&"b", b);
        }

        for (a, b, c) in zip!(["a"].iter(), ["b"].iter(), ["c"].iter()) {
            assert_eq!(&"a", a);
            assert_eq!(&"b", b);
            assert_eq!(&"c", c);
        }

        for (a, b, c, d) in zip!(["a"].iter(), ["b"].iter(), ["c"].iter(), ["d"].iter()) {
            assert_eq!(&"a", a);
            assert_eq!(&"b", b);
            assert_eq!(&"c", c);
            assert_eq!(&"d", d);
        }

        for (a, b, c, d, e) in zip!(
            ["a"].iter(),
            ["b"].iter(),
            ["c"].iter(),
            ["d"].iter(),
            ["e"].iter()
        ) {
            assert_eq!(&"a", a);
            assert_eq!(&"b", b);
            assert_eq!(&"c", c);
            assert_eq!(&"d", d);
            assert_eq!(&"e", e);
        }
    }
}
