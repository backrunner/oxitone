//! Compact control-plane sorting helpers.
//!
//! `slice::sort_by` monomorphizes Rust's driftsort per `(T, F)` pair, which adds
//! substantial code size across compile, validation, and export paths in Wasm.
//! Sorting an index table through one non-generic `usize` sort and applying the
//! resulting permutation in place keeps exact stability and `O(n log n)` time
//! while collapsing monomorphizations across the workspace.
//!
//! Do not use these helpers on hard-realtime audio callbacks because sorting
//! allocates a temporary index buffer.

use std::cmp::Ordering;

/// Deterministically stable-sort `slice` in ascending `Ord` order on non-realtime paths.
pub fn stable_sort<T: Ord>(slice: &mut [T]) {
    stable_sort_by(slice, Ord::cmp);
}

/// Deterministically stable-sort `slice` with comparator `cmp` on non-realtime paths.
pub fn stable_sort_by<T>(slice: &mut [T], mut cmp: impl FnMut(&T, &T) -> Ordering) {
    if slice.len() <= 1 {
        return;
    }
    let mut order: Vec<usize> = (0..slice.len()).collect();
    stable_sort_indices(&mut order, &mut |a, b| cmp(&slice[a], &slice[b]));
    apply_permutation(slice, &mut order);
}

/// Deterministically stable-sort `slice` by key `key` on non-realtime paths.
pub fn stable_sort_by_key<T, K: Ord>(slice: &mut [T], mut key: impl FnMut(&T) -> K) {
    stable_sort_by(slice, |a, b| key(a).cmp(&key(b)));
}

/// Deterministically stable-sort an existing `usize` index slice via a single
/// non-generic comparator instantiation.
#[inline(never)]
pub fn stable_sort_indices(order: &mut [usize], cmp: &mut dyn FnMut(usize, usize) -> Ordering) {
    order.sort_by(|&a, &b| cmp(a, b));
}

fn apply_permutation<T>(slice: &mut [T], order: &mut [usize]) {
    for start in 0..order.len() {
        let mut current = start;
        loop {
            let next = order[current];
            order[current] = current;
            if next == start {
                break;
            }
            slice.swap(current, next);
            current = next;
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/sort.rs"]
mod tests;
