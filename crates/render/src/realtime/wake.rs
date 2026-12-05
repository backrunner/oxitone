//! Lock-free wakeup token shared between the render worker, HAL pull closure,
//! and control thread.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::thread::Thread;

#[repr(align(128))]
struct CachePadded<T>(T);

/// Unparks the render worker only when it actually parked, avoiding spurious
/// syscalls on the hot callback path while eliminating up to `deadline / 4`
/// polling lag when space opens in the audio ring.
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
