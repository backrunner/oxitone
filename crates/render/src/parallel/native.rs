//! Native lock-free fork-join dispatcher for `RtPool`.

use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, Thread};

use oxitone_core::OxitoneError;
#[cfg(target_os = "macos")]
use oxitone_io_macos::AudioWorkgroup;

use super::worker::{desired_helpers, worker_loop};

/// Cache-line padding (128 bytes for Apple Silicon L1/L2 lines).
#[repr(align(128))]
pub(super) struct CachePadded<T>(pub(super) T);

pub(super) type ErasedFn = unsafe fn(*const (), usize) -> Result<(), OxitoneError>;

pub(super) struct PoolInner {
    pub(super) in_use: CachePadded<AtomicBool>,
    pub(super) epoch: CachePadded<AtomicU64>,
    pub(super) next_item: CachePadded<AtomicUsize>,
    pub(super) active_workers: CachePadded<AtomicUsize>,
    pub(super) parked_mask: CachePadded<AtomicU64>,
    pub(super) item_count: AtomicUsize,
    pub(super) worker_limit: AtomicUsize,
    pub(super) task_fn: AtomicPtr<()>,
    pub(super) task_data: AtomicPtr<()>,
    pub(super) has_error: AtomicBool,
    pub(super) error: Mutex<Option<OxitoneError>>,
    pub(super) shutdown: AtomicBool,
    pub(super) ready_workers: AtomicUsize,
    #[cfg(target_os = "macos")]
    pub(super) workgroup_gen: AtomicU64,
    #[cfg(target_os = "macos")]
    pub(super) workgroup: Mutex<Option<AudioWorkgroup>>,
    /// Threads are written once at pool creation and read-only afterwards.
    pub(super) threads: UnsafeCell<Vec<Thread>>,
}

// SAFETY: `threads` is initialized before any thread reads it and never
// mutated afterwards; all mutable fields use atomics or cold-path mutexes.
unsafe impl Send for PoolInner {}
unsafe impl Sync for PoolInner {}

pub struct RtPool {
    inner: Arc<PoolInner>,
    helper_count: usize,
}

struct ClaimGuard<'a>(&'a AtomicBool);

impl Drop for ClaimGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl RtPool {
    fn new() -> Self {
        let helper_count = desired_helpers();
        let inner = Arc::new(PoolInner {
            in_use: CachePadded(AtomicBool::new(false)),
            epoch: CachePadded(AtomicU64::new(0)),
            next_item: CachePadded(AtomicUsize::new(0)),
            active_workers: CachePadded(AtomicUsize::new(0)),
            parked_mask: CachePadded(AtomicU64::new(0)),
            item_count: AtomicUsize::new(0),
            worker_limit: AtomicUsize::new(0),
            task_fn: AtomicPtr::new(std::ptr::null_mut()),
            task_data: AtomicPtr::new(std::ptr::null_mut()),
            has_error: AtomicBool::new(false),
            error: Mutex::new(None),
            shutdown: AtomicBool::new(false),
            ready_workers: AtomicUsize::new(0),
            #[cfg(target_os = "macos")]
            workgroup_gen: AtomicU64::new(0),
            #[cfg(target_os = "macos")]
            workgroup: Mutex::new(None),
            threads: UnsafeCell::new(Vec::with_capacity(helper_count)),
        });
        let mut handles = Vec::with_capacity(helper_count);
        for id in 0..helper_count {
            let worker_inner = inner.clone();
            let join = thread::Builder::new()
                .name(format!("oxitone-dsp-{id}"))
                .spawn(move || worker_loop(id, worker_inner))
                .expect("failed to spawn DSP worker");
            handles.push(join.thread().clone());
        }
        // SAFETY: no dispatch can occur before `Self::new` returns.
        unsafe {
            *inner.threads.get() = handles;
        }
        while inner.ready_workers.load(Ordering::Acquire) < helper_count {
            thread::yield_now();
        }
        Self {
            inner,
            helper_count,
        }
    }

    /// Ensure the pool threads are spawned off the audio thread (control
    /// thread only).
    pub fn warm() {
        let _ = Self::global();
    }

    pub fn global() -> &'static Self {
        static POOL: OnceLock<RtPool> = OnceLock::new();
        POOL.get_or_init(RtPool::new)
    }

    /// Attach or clear the CoreAudio Audio Workgroup for all helper threads.
    /// Control thread only.
    #[cfg(target_os = "macos")]
    pub fn set_workgroup(&self, workgroup: Option<AudioWorkgroup>) {
        if let Ok(mut slot) = self.inner.workgroup.lock() {
            *slot = workgroup;
        }
        self.inner.workgroup_gen.fetch_add(1, Ordering::Release);
        let parked = self.inner.parked_mask.0.load(Ordering::SeqCst);
        // SAFETY: `threads` is immutable after construction.
        let threads = unsafe { &*self.inner.threads.get() };
        for (id, thread) in threads.iter().enumerate() {
            if parked & (1u64 << id) != 0 {
                thread.unpark();
            }
        }
    }

    /// Execute `f(0..count)` across the calling thread and helper threads.
    /// Allocation-free and lock-free on the happy path; falls back immediately
    /// to sequential execution if `count <= 1`, there are no helper threads,
    /// or the pool is already busy.
    pub fn for_each<F>(&self, count: usize, f: &F) -> Result<(), OxitoneError>
    where
        F: Fn(usize) -> Result<(), OxitoneError> + Sync,
    {
        if count <= 1 || self.helper_count == 0 {
            for i in 0..count {
                f(i)?;
            }
            return Ok(());
        }
        if self
            .inner
            .in_use
            .0
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            for i in 0..count {
                f(i)?;
            }
            return Ok(());
        }
        let _claim = ClaimGuard(&self.inner.in_use.0);
        let helpers_needed = (count - 1).min(self.helper_count);
        unsafe fn trampoline<F: Fn(usize) -> Result<(), OxitoneError> + Sync>(
            data: *const (),
            index: usize,
        ) -> Result<(), OxitoneError> {
            // SAFETY: `data` points to `&F` on the caller's stack, which
            // outlives every participating worker via `active_workers`.
            let f = unsafe { &*(data as *const F) };
            f(index)
        }
        let erased: ErasedFn = trampoline::<F>;
        self.inner
            .task_fn
            .store(erased as *const () as *mut (), Ordering::Relaxed);
        self.inner
            .task_data
            .store((f as *const F).cast::<()>().cast_mut(), Ordering::Relaxed);
        self.inner.item_count.store(count, Ordering::Relaxed);
        self.inner.next_item.0.store(0, Ordering::Relaxed);
        self.inner
            .worker_limit
            .store(helpers_needed, Ordering::Relaxed);
        self.inner
            .active_workers
            .0
            .store(helpers_needed, Ordering::Relaxed);
        self.inner.has_error.store(false, Ordering::Relaxed);

        // Publish batch to helpers and wake any participating helper that parked.
        self.inner.epoch.0.fetch_add(1, Ordering::SeqCst);
        let parked = self.inner.parked_mask.0.load(Ordering::SeqCst);
        if parked != 0 {
            // SAFETY: `threads` is immutable after `RtPool::new`.
            let threads = unsafe { &*self.inner.threads.get() };
            for (id, thread) in threads.iter().enumerate().take(helpers_needed) {
                if parked & (1u64 << id) != 0 {
                    thread.unpark();
                }
            }
        }

        let mut local_err: Option<OxitoneError> = None;
        loop {
            let idx = self.inner.next_item.0.fetch_add(1, Ordering::Relaxed);
            if idx >= count {
                break;
            }
            if local_err.is_none() && !self.inner.has_error.load(Ordering::Relaxed) {
                if let Err(err) = f(idx) {
                    self.inner.has_error.store(true, Ordering::Relaxed);
                    local_err = Some(err);
                }
            }
        }

        // Wait until every participating helper finishes before `f` goes out of scope.
        while self.inner.active_workers.0.load(Ordering::Acquire) != 0 {
            core::hint::spin_loop();
        }

        self.inner
            .task_fn
            .store(std::ptr::null_mut(), Ordering::Relaxed);
        self.inner
            .task_data
            .store(std::ptr::null_mut(), Ordering::Relaxed);

        if let Some(err) = local_err {
            if let Ok(mut slot) = self.inner.error.lock() {
                *slot = None;
            }
            return Err(err);
        }
        if self.inner.has_error.load(Ordering::Acquire) {
            if let Ok(mut slot) = self.inner.error.lock() {
                if let Some(err) = slot.take() {
                    return Err(err);
                }
            }
        }
        Ok(())
    }
}
