//! Native lock-free fork-join dispatcher for `RtPool`.

use crossbeam_queue::ArrayQueue;
use std::any::Any;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, AtomicUsize, Ordering};
#[cfg(target_os = "macos")]
use std::sync::Mutex;
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};

use oxitone_core::OxitoneError;
#[cfg(target_os = "macos")]
use oxitone_io_macos::AudioWorkgroup;

use super::batch::Batch;
use super::worker::{desired_helpers, worker_loop};

/// Cache-line padding (128 bytes for Apple Silicon L1/L2 lines).
#[repr(align(128))]
pub(super) struct CachePadded<T>(pub(super) T);

pub(super) type ErasedFn = unsafe fn(*const (), usize) -> Result<(), OxitoneError>;

pub(super) enum Failure {
    Error(OxitoneError),
    Panic(Box<dyn Any + Send>),
}

pub(super) struct PoolInner {
    pub(super) in_use: CachePadded<AtomicBool>,
    pub(super) batch: Batch,
    pub(super) next_item: CachePadded<AtomicUsize>,
    pub(super) parked_mask: CachePadded<AtomicU64>,
    pub(super) item_count: AtomicUsize,
    pub(super) task_fn: AtomicPtr<()>,
    pub(super) task_data: AtomicPtr<()>,
    pub(super) has_error: AtomicBool,
    pub(super) failures: ArrayQueue<Failure>,
    pub(super) shutdown: AtomicBool,
    pub(super) ready_workers: AtomicUsize,
    #[cfg(target_os = "macos")]
    pub(super) workgroup_gen: AtomicU64,
    #[cfg(target_os = "macos")]
    pub(super) workgroup: Mutex<Option<AudioWorkgroup>>,
}

pub struct RtPool {
    inner: Arc<PoolInner>,
    threads: Vec<JoinHandle<()>>,
}

struct ClaimGuard<'a>(&'a PoolInner);

impl Drop for ClaimGuard<'_> {
    fn drop(&mut self) {
        // The publication guard drops first, including on caller unwind.
        self.0
            .task_fn
            .store(std::ptr::null_mut(), Ordering::Relaxed);
        self.0
            .task_data
            .store(std::ptr::null_mut(), Ordering::Relaxed);
        if self.0.has_error.load(Ordering::Relaxed) {
            while self.0.failures.pop().is_some() {}
        }
        self.0.in_use.0.store(false, Ordering::Release);
    }
}

impl RtPool {
    fn new(helper_count: usize) -> Self {
        let inner = Arc::new(PoolInner {
            in_use: CachePadded(AtomicBool::new(false)),
            batch: Batch::default(),
            next_item: CachePadded(AtomicUsize::new(0)),
            parked_mask: CachePadded(AtomicU64::new(0)),
            item_count: AtomicUsize::new(0),
            task_fn: AtomicPtr::new(std::ptr::null_mut()),
            task_data: AtomicPtr::new(std::ptr::null_mut()),
            has_error: AtomicBool::new(false),
            failures: ArrayQueue::new(helper_count.max(1)),
            shutdown: AtomicBool::new(false),
            ready_workers: AtomicUsize::new(0),
            #[cfg(target_os = "macos")]
            workgroup_gen: AtomicU64::new(0),
            #[cfg(target_os = "macos")]
            workgroup: Mutex::new(None),
        });
        let mut handles = Vec::with_capacity(helper_count);
        for id in 0..helper_count {
            let worker_inner = inner.clone();
            let join = thread::Builder::new()
                .name(format!("oxitone-dsp-{id}"))
                .spawn(move || worker_loop(id, worker_inner))
                .expect("failed to spawn DSP worker");
            handles.push(join);
        }
        while inner.ready_workers.load(Ordering::Acquire) < helper_count {
            thread::yield_now();
        }
        Self {
            inner,
            threads: handles,
        }
    }

    /// Ensure the pool threads are spawned off the audio thread (control
    /// thread only).
    pub fn warm() {
        let _ = Self::global();
    }

    pub fn global() -> &'static Self {
        static POOL: OnceLock<RtPool> = OnceLock::new();
        POOL.get_or_init(|| RtPool::new(desired_helpers()))
    }

    /// Attach or clear the CoreAudio Audio Workgroup for all helper threads.
    /// Control thread only.
    #[cfg(target_os = "macos")]
    pub fn set_workgroup(&self, workgroup: Option<AudioWorkgroup>) {
        if let Ok(mut slot) = self.inner.workgroup.lock() {
            *slot = workgroup;
        }
        // Pair with the helper's parked-mask publication and generation
        // recheck, just as Batch::publish does for task invitations.
        self.inner.workgroup_gen.fetch_add(1, Ordering::SeqCst);
        let parked = self.inner.parked_mask.0.load(Ordering::SeqCst);
        for (id, handle) in self.threads.iter().enumerate() {
            if parked & (1u64 << id) != 0 {
                handle.thread().unpark();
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
        if count <= 1 || self.threads.is_empty() {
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
        let _claim = ClaimGuard(&self.inner);
        let helpers_needed = (count - 1).min(self.threads.len());
        unsafe fn trampoline<F: Fn(usize) -> Result<(), OxitoneError> + Sync>(
            data: *const (),
            index: usize,
        ) -> Result<(), OxitoneError> {
            // SAFETY: `data` points to `&F` on the caller's stack, which
            // outlives every participant via the publication guard.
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
        self.inner.has_error.store(false, Ordering::Relaxed);

        // Publish batch to helpers and wake any participating helper that parked.
        let published = self.inner.batch.publish(helpers_needed);
        let parked = self.inner.parked_mask.0.load(Ordering::SeqCst);
        if parked != 0 {
            for (id, handle) in self.threads.iter().enumerate().take(helpers_needed) {
                if parked & (1u64 << id) != 0 {
                    handle.thread().unpark();
                }
            }
        }

        let mut local_err: Option<OxitoneError> = None;
        loop {
            let idx = self.inner.next_item.0.fetch_add(1, Ordering::Relaxed);
            if idx >= count || self.inner.has_error.load(Ordering::Relaxed) {
                break;
            }
            if let Err(err) = f(idx) {
                self.inner.has_error.store(true, Ordering::Relaxed);
                local_err = Some(err);
                break;
            }
        }

        // No new helper may take a task pointer once this returns.
        drop(published);
        if self.inner.has_error.load(Ordering::Relaxed) {
            while let Some(failure) = self.inner.failures.pop() {
                match failure {
                    Failure::Error(error) => {
                        local_err.get_or_insert(error);
                    }
                    Failure::Panic(payload) => std::panic::resume_unwind(payload),
                }
            }
        }
        local_err.map_or(Ok(()), Err)
    }
}

impl Drop for RtPool {
    fn drop(&mut self) {
        self.inner.shutdown.store(true, Ordering::Release);
        for worker in &self.threads {
            worker.thread().unpark();
        }
        for worker in self.threads.drain(..) {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/parallel/native.rs"]
mod tests;
