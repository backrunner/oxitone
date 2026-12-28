//! Lock-free, zero-allocation realtime fork-join pool for parallel graph
//! execution (03-audio-runtime-spec.md §CPU 尖峰防线).
//!
//! Design invariants:
//! - Persistent worker threads sized to performance cores (`P-cores - 1`),
//!   with FTZ/DAZ enabled, Mach `THREAD_TIME_CONSTRAINT_POLICY` on macOS,
//!   and optional CoreAudio `AudioWorkgroup` membership.
//! - Zero heap allocation and zero mutex acquisition on the dispatch path:
//!   work items are distributed via an atomic work-stealing counter and
//!   stack-borrowed type-erased closures whose lifetime is strictly bounded
//!   by the completion barrier. Only helpers that claimed the batch can
//!   access the closure. The owner withdraws unused invitations.
//! - Single-owner `try_claim`: if another graph in the process is already
//!   executing a batch concurrently, the caller falls back immediately to
//!   sequential execution without blocking or deadlocking.
//! - Deterministic output: callers only parallelize strictly independent
//!   nodes and perform all summation sequentially in fixed ID order.

use oxitone_core::OxitoneError;
use oxitone_mixer::ParallelRunner;

#[cfg(not(target_family = "wasm"))]
mod batch;
#[cfg(not(target_family = "wasm"))]
mod native;
#[cfg(not(target_family = "wasm"))]
mod worker;

#[cfg(not(target_family = "wasm"))]
pub use native::RtPool;

#[cfg(target_family = "wasm")]
mod wasm_stub {
    use oxitone_core::OxitoneError;

    pub struct RtPool;

    impl RtPool {
        pub fn warm() {}

        pub fn global() -> &'static Self {
            static POOL: RtPool = RtPool;
            &POOL
        }

        pub fn for_each<F>(&self, count: usize, f: &F) -> Result<(), OxitoneError>
        where
            F: Fn(usize) -> Result<(), OxitoneError> + Sync,
        {
            for i in 0..count {
                f(i)?;
            }
            Ok(())
        }
    }
}

#[cfg(target_family = "wasm")]
pub use wasm_stub::RtPool;

impl ParallelRunner for RtPool {
    fn for_each(
        &self,
        count: usize,
        f: &(dyn Fn(usize) -> Result<(), OxitoneError> + Sync),
    ) -> Result<(), OxitoneError> {
        RtPool::for_each(self, count, &|idx| f(idx))
    }
}

/// Safe disjoint mutable element accessor for parallel slice processing.
/// Callers guarantee each `index` in `0..len` is visited at most once per
/// parallel batch.
pub(crate) struct DisjointSlice<T> {
    ptr: *mut T,
    len: usize,
}

// SAFETY: `DisjointSlice<T>` only grants `&mut T` for distinct indices across
// threads when `T: Send`.
unsafe impl<T: Send> Sync for DisjointSlice<T> {}

impl<T: Send> DisjointSlice<T> {
    pub(crate) fn new(slice: &mut [T]) -> Self {
        Self {
            ptr: slice.as_mut_ptr(),
            len: slice.len(),
        }
    }

    /// Borrow element `index` mutably.
    ///
    /// # Safety
    /// Caller must ensure no two threads call `get_mut` with the same `index`
    /// concurrently and `index < self.len`.
    #[inline]
    #[allow(clippy::mut_from_ref)]
    pub(crate) unsafe fn get_mut(&self, index: usize) -> &mut T {
        debug_assert!(index < self.len);
        // SAFETY: `index < self.len` and caller ensures disjoint indices.
        unsafe { &mut *self.ptr.add(index) }
    }
}
