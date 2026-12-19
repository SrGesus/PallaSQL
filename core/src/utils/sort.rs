use std::{cmp::Reverse, collections::BinaryHeap, fmt::Debug, num::NonZero};

use rand::seq::IndexedRandom;
use rayon::{
    iter::{
        IndexedParallelIterator, IntoParallelIterator, IntoParallelRefIterator, ParallelIterator,
    },
    slice::ParallelSliceMut,
};

use crate::utils::zeroed_vec;

pub trait ExtraParallelSorts<T, K, F> {
    fn pmm_sort_by_key(&mut self, f: F);
    fn rsrp_sort_by_key(&mut self, f: F);
}

impl<T: Send, K, F> ExtraParallelSorts<T, K, F> for Vec<T>
where
    T: Send + Sync + Debug,
    K: Ord + Debug + Sync,
    F: Fn(&T) -> K + Sync + Send,
{
    fn pmm_sort_by_key(&mut self, f: F) {
        let len = self.as_parallel_slice_mut().len();

        if len == 0 {
            return;
        }

        let chunk_size = len.div_ceil(rayon::current_num_threads());

        // println!("Sort chunks of size {chunk_size}");
        // Sort chunks of size ceil(n/p)
        let chunks: Vec<_> = self
            .par_chunks_mut(chunk_size)
            .map(|chunk| {
                chunk.sort_by_key(&f);
                &*chunk
            })
            .collect();

        for (i, c) in chunks.iter().enumerate() {
            println!("Partition (Merge) {i:02} sized {}", c.len());
        }

        // Find indexes of each chunk below value with rank n/p, 2*n/p, ... and p-1*n/p
        // println!("Find indexes");
        let indexes: Vec<Vec<usize>> = (1..chunks.len())
            .into_par_iter()
            .map(|i| indices_below_rank(&chunks, i * chunk_size, &f))
            .collect();

        // println!("Multiway Merge");
        // Multiway merge into a out-of-place chunk based on the given
        let mut result = unsafe { zeroed_vec(len) };
        result
            .par_chunks_mut(chunk_size)
            .enumerate()
            .for_each(|(i, out_chunk)| {
                multi_way_merge(&segment_split(&chunks, &indexes, i), &f, out_chunk)
            });

        // Leak elements because they were bitwise copied in an unsafe way
        unsafe { self.set_len(0) };

        *self = result
    }

    fn rsrp_sort_by_key(&mut self, f: F) {
        let p = std::thread::available_parallelism()
            .unwrap_or(NonZero::new(rayon::current_num_threads()).unwrap())
            .get();
        let n = 10; // how many samples per thread

        // edge case
        if self.len() < n * p {
            self.sort_by_key(f);
            return;
        }

        let mut samples: Vec<K> = self
            .sample(&mut rand::rng(), n * p - 1)
            .map(|v| f(v))
            .collect();
        samples.sort();
        let splits: Vec<K> = samples.into_iter().skip(n - 1).step_by(n).collect();
        println!("splits.len() {}", splits.len());

        // let sorted = (0..p)
        //     .into_par_iter()
        //     .flat_map_iter(|i| sort_partition(&self, &splits, &f, i))
        //     .collect();

        partition_sort(self, &splits, f);

        // // Leak elements because they were bitwise copied in an unsafe way
        // unsafe { self.set_len(0) };

        // *self = sorted;
    }
}

// msSelect from wikipedia
pub fn indices_below_rank<T, K, F>(chunks: &[&[T]], rank: usize, f: F) -> Vec<usize>
where
    K: Ord + Debug,
    F: Fn(&T) -> K + Sync + Send,
{
    let (mut l, mut r): (Vec<_>, Vec<_>) = chunks.iter().map(|c| (0, c.len())).unzip();

    while l.iter().zip(&r).any(|(l, r)| !(l..r).is_empty()) {
        let pivot = &f(pick_pivot(chunks, &l, &r));
        let m: Vec<usize> = chunks.iter().map(|c| binary_search(c, pivot, &f)).collect();
        let pivot_rank = m.iter().sum::<usize>();
        // println!("pivot_rank: {pivot_rank}, rank: {rank}");
        if pivot_rank > rank {
            r = m;
        } else if pivot_rank < rank {
            l = m;
        } else {
            return m;
        }
    }
    l
}

// pub fn histogram<T, K, F>(data: &[T], splitters: &[K], f: F) -> Vec<usize>
// where
//     K: Ord + Debug,
//     F: Fn(&T) -> K + Sync + Send,
// {
//     let mut hist = vec![0; splitters.len() + 1];
//     data.iter().for_each(|v| {
//         let key = &f(v);
//         for (i, split) in splitters.iter().enumerate() {
//             if key < split {
//                 hist[i] += 1;
//                 return;
//             }
//         }
//         hist[splitters.len()] += 1;
//     });
//     hist
// }

// pub fn histogram<T, K, F>(data: &[T], splitters: &[K], f: F) -> Vec<usize>
// where
//     T: Send + Sync,
//     K: Ord + Debug + Send + Sync,
//     F: Fn(&T) -> K + Sync + Send,
// {
//     let n = splitters.len() + 1;

//     data.par_iter()
//         .fold(
//             || vec![0; n], // local histogram per task/thread
//             |mut hist, v| {
//                 let key = &f(v);
//                 for (i, split) in splitters.iter().enumerate() {
//                     if key < split {
//                         hist[i] += 1;
//                         return hist;
//                     }
//                 }
//                 hist[n - 1] += 1;
//                 hist
//             },
//         )
//         .reduce(
//             || vec![0; n],
//             |mut a, b| {
//                 for (x, y) in a.iter_mut().zip(b) {
//                     *x += y;
//                 }
//                 a
//             },
//         )
// }

pub fn partition_sort<T, K, F>(data: &mut [T], splitters: &[K], f: F)
where
    T: Send + Sync + Debug,
    K: Ord + Debug + Sync,
    F: Fn(&T) -> K + Sync + Send,
{
    let n = splitters.len() + 1;

    let mut partitioned: Vec<_> = data
        .par_iter()
        .fold(
            || (0..n).map(|_| Vec::new()).collect::<Vec<_>>(), // local histogram per task/thread
            |mut hist: Vec<Vec<T>>, v| {
                let key = &f(v);
                for (i, split) in splitters.iter().enumerate() {
                    if key < split {
                        hist[i].push(unsafe { std::ptr::read(v as *const T) });
                        return hist;
                    }
                }
                hist[n - 1].push(unsafe { std::ptr::read(v as *const T) });
                hist
            },
        )
        .map(|mut list| {
            list.iter_mut().for_each(|p| p.sort_by_key(&f));
            list
        })
        .collect();

    // let mut out = unsafe { zeroed_vec(data.len()) };
    // let mut out = data.as_mut_slice();
    // let mut out: Vec<T> = Vec::with_capacity(data.len());

    let mut out_chunks = Vec::with_capacity(n);
    let mut last_chunk = data;
    let mut partitions: Vec<Vec<Vec<T>>> = (|| (0..n).map(|_| Vec::new()).collect::<Vec<_>>())();
    for i in 0..n {
        let a: Vec<_> = partitioned
            .iter_mut()
            .flat_map(|list| {
                let l = std::mem::take(&mut list[i]);
                if l.is_empty() { None } else { Some(l) }
            })
            .collect();
        let count = a.iter().map(|list| list.len()).sum();
        partitions[i] = a;
        println!("Partition {i:02} sized {}", count);
        let (l, r) = last_chunk.split_at_mut(count);
        out_chunks.push((i, l));
        last_chunk = r;
    }
    drop(partitioned);

    out_chunks.into_par_iter().for_each(|(i, out_chunk)| {
        multi_way_merge_vec(&partitions[i], &f, out_chunk);
    });

    // leak object because they are owned by data
    partitions
        .iter_mut()
        .flatten()
        .for_each(|l| unsafe { l.set_len(0) });
    drop(partitions);
}

pub fn pick_pivot<'a, T>(chunks: &[&'a [T]], l: &[usize], r: &[usize]) -> &'a T {
    let mut i = rand::random_range(0..chunks.len());
    while (l[i]..r[i]).is_empty() {
        i = (i + 1) % chunks.len();
    }
    &chunks[i][rand::random_range(l[i]..r[i])]
}

pub fn binary_search<T, K, F>(chunk: &[T], pivot: &K, f: F) -> usize
where
    K: Ord,
    F: Fn(&T) -> K + Sync + Send,
{
    chunk.partition_point(|v| &f(v) < pivot)
}

// sorted chunks
pub fn multi_way_merge<T, K, F>(chunks: &Vec<&[T]>, f: F, out: &mut [T])
where
    K: Ord,
    F: Fn(&T) -> K + Sync + Send,
{
    // min-heap of (min key, chunk index)
    let mut heap: BinaryHeap<Reverse<(K, usize)>> = BinaryHeap::new();
    for (ci, &chunk) in chunks.iter().enumerate() {
        if let Some(min) = chunk.first() {
            heap.push(Reverse((f(min), ci)));
        }
    }

    let mut out_i = 0;
    let mut positions = vec![0usize; chunks.len()]; // cursor over positions

    while let Some(Reverse((_, ci))) = heap.pop() {
        let chunk = chunks[ci];
        let pos = positions[ci];

        // bitwise copy
        unsafe {
            core::ptr::copy_nonoverlapping(
                chunk.get_unchecked(pos) as *const T,
                out.get_unchecked_mut(out_i) as *mut T,
                1,
            )
        };
        out_i += 1;
        positions[ci] = pos + 1;

        if let Some(next) = chunk.get(pos + 1) {
            heap.push(Reverse((f(next), ci)));
        }
    }
}

// sorted chunks
pub fn multi_way_merge_vec<T, K, F>(chunks: &Vec<Vec<T>>, f: F, out: &mut [T])
where
    K: Ord,
    F: Fn(&T) -> K + Sync + Send,
{
    // min-heap of (min key, chunk index)
    let mut heap: BinaryHeap<Reverse<(K, usize)>> = BinaryHeap::new();
    for (ci, chunk) in chunks.iter().enumerate() {
        if let Some(min) = chunk.first() {
            heap.push(Reverse((f(min), ci)));
        }
    }

    let mut out_i = 0;
    let mut positions = vec![0usize; chunks.len()]; // cursor over positions

    while let Some(Reverse((_, ci))) = heap.pop() {
        let chunk = &chunks[ci];
        let pos = positions[ci];

        // bitwise copy
        unsafe {
            core::ptr::copy_nonoverlapping(
                chunk.get(pos).unwrap() as *const T,
                out.get_mut(out_i).unwrap() as *mut T,
                1,
            )
        };
        out_i += 1;
        positions[ci] = pos + 1;

        if let Some(next) = chunk.get(pos + 1) {
            heap.push(Reverse((f(next), ci)));
        }
    }
}

pub fn sort_partition<'a, T, K, F>(data: &'a [T], splitters: &[K], f: F, i: usize) -> Vec<T>
where
    K: Ord,
    F: Fn(&T) -> K + Sync + Send,
{
    let mut partition: Vec<T> = if i == 0 {
        let end = &splitters[0];
        data.iter()
            .filter_map(|v| {
                if &f(v) < end {
                    Some(unsafe { std::ptr::read(v) })
                } else {
                    None
                }
            })
            .collect()
    } else if i == splitters.len() {
        let start = &splitters[i - 1];
        data.iter()
            .filter_map(|v| {
                if &f(v) >= start {
                    Some(unsafe { std::ptr::read(v) })
                } else {
                    None
                }
            })
            .collect()
    } else {
        let start = &splitters[i - 1];
        let end = &splitters[i];
        data.iter()
            .filter_map(|v| {
                let k = &f(v);
                if k >= start && k < end {
                    Some(unsafe { std::ptr::read(v) })
                } else {
                    None
                }
            })
            .collect()
    };
    println!("Partition {i:02} sized {}", partition.len());
    partition.sort_by_key(f);
    partition
}

// Takes a list of chunks and a list of splitter indexes that has at least i-1 indexes
// for each chunk returns the ith sub-chunk based on the index
pub fn segment_split<'a, T>(chunks: &[&'a [T]], indexes: &[Vec<usize>], i: usize) -> Vec<&'a [T]> {
    // This is not elegant but
    // get the relevant segment from each chunk
    if i == 0 {
        chunks
            .iter()
            .zip(&indexes[0])
            .map(|(c, end)| &c[..*end])
            .collect()
    } else if i == indexes.len() {
        chunks
            .iter()
            .zip(&indexes[i - 1])
            .map(|(c, start)| &c[*start..])
            .collect()
    } else {
        chunks
            .iter()
            .zip(&indexes[i - 1])
            .zip(&indexes[i])
            .map(|((c, start), end)| &c[*start..*end])
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    pub fn test_rank() {
        let values: Vec<_> = (0..10).collect::<Vec<_>>();
        let chunks: Vec<_> = values.chunks(2).collect();
        assert_eq!(indices_below_rank(&chunks, 0, |i| *i), vec![0, 0, 0, 0, 0]);
        assert_eq!(indices_below_rank(&chunks, 2, |i| *i), vec![2, 0, 0, 0, 0]);

        let mut values: Vec<_> = (0..10).rev().collect::<Vec<_>>();
        values.chunks_mut(2).for_each(|c| c.sort());
        let chunks: Vec<_> = values.chunks(2).collect();
        assert_eq!(indices_below_rank(&chunks, 0, |i| *i), vec![0, 0, 0, 0, 0]);
        assert_eq!(indices_below_rank(&chunks, 2, |i| *i), vec![0, 0, 0, 0, 2]);
        assert_eq!(indices_below_rank(&chunks, 3, |i| *i), vec![0, 0, 0, 1, 2]);
        assert_eq!(indices_below_rank(&chunks, 5, |i| *i), vec![0, 0, 1, 2, 2]);

        let mut values: Vec<_> = (0..10).rev().collect::<Vec<_>>();
        values.chunks_mut(1).for_each(|c| c.sort());
        let chunks: Vec<_> = values.chunks(1).collect();
        assert_eq!(
            indices_below_rank(&chunks, 0, |i| *i),
            vec![0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(
            indices_below_rank(&chunks, 2, |i| *i),
            vec![0, 0, 0, 0, 0, 0, 0, 0, 1, 1]
        );
        assert_eq!(
            indices_below_rank(&chunks, 3, |i| *i),
            vec![0, 0, 0, 0, 0, 0, 0, 1, 1, 1]
        );
        assert_eq!(
            indices_below_rank(&chunks, 5, |i| *i),
            vec![0, 0, 0, 0, 0, 1, 1, 1, 1, 1]
        );

        let mut values: Vec<_> = (0..25).rev().collect::<Vec<_>>();
        values.chunks_mut(5).for_each(|c| c.sort());
        let chunks: Vec<_> = values.chunks(5).collect();
        assert_eq!(indices_below_rank(&chunks, 0, |i| *i), vec![0, 0, 0, 0, 0]);
        assert_eq!(indices_below_rank(&chunks, 5, |i| *i), vec![0, 0, 0, 0, 5]);
        assert_eq!(indices_below_rank(&chunks, 11, |i| *i), vec![0, 0, 1, 5, 5]);
    }

    #[test]
    pub fn test_split() {
        let values: Vec<usize> = (0..10).collect::<Vec<_>>();
        let indexes = vec![vec![2], vec![4], vec![9]];
        assert_eq!(segment_split(&[&values], &indexes.clone(), 0), &[&[0, 1]]);
        assert_eq!(segment_split(&[&values], &indexes.clone(), 1), &[&[2, 3]]);
        assert_eq!(
            segment_split(&[&values], &indexes.clone(), 2),
            &[&[4, 5, 6, 7, 8]]
        );
        assert_eq!(segment_split(&[&values], &indexes, 3), &[&[9]]);
    }

    #[test]
    pub fn test_pmm() {
        let mut slice = (1..10).rev().collect::<Vec<_>>();
        slice.pmm_sort_by_key(|&i| i);
        assert!(slice.is_sorted());

        let mut slice = (1..10_000).rev().collect::<Vec<_>>();
        slice.pmm_sort_by_key(|&i| i);
        assert!(slice.is_sorted());

        let mut slice = rand::random_iter().take(10_000).collect::<Vec<u64>>();
        slice.pmm_sort_by_key(|&i| i);
        assert!(slice.is_sorted());
    }

    #[test]
    pub fn test_rsrp() {
        let mut slice = (1..20).rev().collect::<Vec<_>>();
        slice.rsrp_sort_by_key(|&i| i);
        assert!(slice.is_sorted());

        let mut slice = (1..500).rev().collect::<Vec<_>>();
        slice.rsrp_sort_by_key(|&i| i);
        assert!(slice.is_sorted());

        let mut slice = (1..10_000).rev().collect::<Vec<_>>();
        slice.rsrp_sort_by_key(|&i| i);
        assert!(slice.is_sorted());

        let mut slice = rand::random_iter().take(10_000).collect::<Vec<u64>>();
        slice.rsrp_sort_by_key(|&i| i);
        assert!(slice.is_sorted());
    }
}
