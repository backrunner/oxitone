//! Host-supplied parallel batch runner for independent mixer DAG levels.
//! Keeps `oxitone-mixer` free of OS thread dependencies (Wasm-safe) while
//! allowing native hosts (`oxitone-render`) to execute independent buses in
//! parallel without changing deterministic send/master summation order.

use oxitone_core::OxitoneError;

/// Runs `f(0..count)` where each index `i` is executed exactly once.
/// Implementations must be RT-safe (no allocations or locks on the happy path)
/// and must finish all invocations before returning.
pub trait ParallelRunner {
    fn for_each(
        &self,
        count: usize,
        f: &(dyn Fn(usize) -> Result<(), OxitoneError> + Sync),
    ) -> Result<(), OxitoneError>;
}

/// Default single-threaded runner (used by direct tests and Wasm builds).
pub struct SequentialRunner;

impl ParallelRunner for SequentialRunner {
    #[inline]
    fn for_each(
        &self,
        count: usize,
        f: &(dyn Fn(usize) -> Result<(), OxitoneError> + Sync),
    ) -> Result<(), OxitoneError> {
        for i in 0..count {
            f(i)?;
        }
        Ok(())
    }
}

/// Disjoint mutable accessor for parallel execution of independent buses in a
/// single topological DAG level.
pub(crate) struct DisjointBuses<T> {
    ptr: *mut T,
    len: usize,
}

// SAFETY: only grants `&mut T` for distinct bus indices within one DAG level,
// and `T: Send`.
unsafe impl<T: Send> Sync for DisjointBuses<T> {}

impl<T: Send> DisjointBuses<T> {
    pub(crate) fn new(slice: &mut [T]) -> Self {
        Self {
            ptr: slice.as_mut_ptr(),
            len: slice.len(),
        }
    }

    /// Borrow element `index` mutably.
    ///
    /// # Safety
    /// Caller guarantees `index < self.len` and no two concurrent calls pass
    /// the same `index`.
    #[inline]
    #[allow(clippy::mut_from_ref)]
    pub(crate) unsafe fn get_mut(&self, index: usize) -> &mut T {
        debug_assert!(index < self.len);
        // SAFETY: `index < self.len` and caller ensures disjoint indices.
        unsafe { &mut *self.ptr.add(index) }
    }
}
