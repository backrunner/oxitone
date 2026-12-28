//! Lock-free wakeup token shared between the render worker, HAL pull closure,
//! and control thread.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::thread::Thread;

#[repr(align(128))]
struct CachePadded<T>(T);

/// Buffered pulls signal a parked worker when a complete block fits in
/// the ring. Control messages always wake it, even while the ring is full.
pub(crate) struct WorkerWake {
    parked: CachePadded<AtomicBool>,
    thread: OnceLock<Thread>,
}

impl WorkerWake {
    pub(crate) fn new() -> Self {
        Self {
            parked: CachePadded(AtomicBool::new(false)),
            thread: OnceLock::new(),
        }
    }

    pub(crate) fn register(&self, thread: Thread) {
        let _ = self.thread.set(thread);
    }

    #[inline]
    pub(crate) fn mark_parked(&self) {
        self.parked.0.store(true, Ordering::SeqCst);
    }

    #[cfg(test)]
    pub(super) fn is_parked(&self) -> bool {
        self.parked.0.load(Ordering::SeqCst)
    }

    #[inline]
    pub(crate) fn clear_parked(&self) {
        self.parked.0.store(false, Ordering::Relaxed);
    }

    #[inline]
    pub(crate) fn notify_if_parked(&self) {
        if self.parked.0.swap(false, Ordering::SeqCst) {
            if let Some(thread) = self.thread.get() {
                thread.unpark();
            }
        }
    }

    pub(crate) fn notify_force(&self) {
        self.parked.0.store(false, Ordering::SeqCst);
        if let Some(thread) = self.thread.get() {
            thread.unpark();
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/realtime/wake.rs"]
mod tests;
