//! One atomic word protects the lifetime of each borrowed DSP task.
//! Each helper moves its bit from the low (invited) to the high (running)
//! half before reading any task fields. Closing clears all invitations in
//! one operation and waits only for helpers already using those fields.

use std::sync::atomic::{AtomicU64, Ordering};

const RUNNING: u64 = u64::MAX << 32;

#[derive(Default)]
#[repr(align(128))]
pub(super) struct Batch {
    state: AtomicU64,
}

pub(super) struct Published<'a>(&'a Batch);
pub(super) struct Participant<'a> {
    batch: &'a Batch,
    running: u64,
}

impl Batch {
    /// Only the unique pool owner publishes, after initializing all task
    /// fields. SeqCst pairs with the parked-mask handoff in the worker.
    pub(super) fn publish(&self, helpers: usize) -> Published<'_> {
        debug_assert!(helpers <= 32);
        debug_assert_eq!(self.state.load(Ordering::Relaxed), 0);
        self.state.store((1_u64 << helpers) - 1, Ordering::SeqCst);
        Published(self)
    }

    pub(super) fn invited(&self, bit: u64) -> bool {
        self.state.load(Ordering::SeqCst) & bit != 0
    }

    /// A delayed helper can claim a *later* invitation with the same mask.
    /// The successful acquire reads that publication and the helper has
    /// borrowed nothing from the old task, so this is safe.
    #[inline]
    pub(super) fn try_join(&self, bit: u64) -> Option<Participant<'_>> {
        debug_assert!(bit.is_power_of_two() && bit & RUNNING == 0);
        let state = self.state.load(Ordering::Relaxed);
        if state & bit == 0 {
            return None;
        }
        let running = bit << 32;
        self.state
            .compare_exchange(
                state,
                (state & !bit) | running,
                Ordering::Acquire,
                Ordering::Relaxed,
            )
            .ok()
            .map(|_| Participant {
                batch: self,
                running,
            })
    }
}

impl Drop for Participant<'_> {
    fn drop(&mut self) {
        self.batch.state.fetch_and(!self.running, Ordering::Release);
    }
}

impl Drop for Published<'_> {
    fn drop(&mut self) {
        // All changes after publication are RMWs. An acquire reading the
        // final release sequence observes every helper's PCM writes.
        let mut state = self.0.state.fetch_and(RUNNING, Ordering::AcqRel);
        while state & RUNNING != 0 {
            std::hint::spin_loop();
            state = self.0.state.load(Ordering::Acquire);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/parallel/batch.rs"]
mod tests;
