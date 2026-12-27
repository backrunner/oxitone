//! Future host parameters must fit the graph even after the worker has
//! drained the command ring. Only control-thread graphs can grow the deque.
use crate::params::QueuedParameterEvent;
use std::collections::VecDeque;
#[cfg(not(target_family = "wasm"))]
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

#[cfg(not(target_family = "wasm"))]
#[derive(Clone)]
pub(crate) struct ParameterSlots(Arc<AtomicUsize>);

#[cfg(not(target_family = "wasm"))]
impl ParameterSlots {
    pub fn reserve(&self) -> bool {
        self.0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |free| {
                free.checked_sub(1)
            })
            .is_ok()
    }

    pub fn release(&self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

pub(crate) struct ParameterQueue {
    events: VecDeque<QueuedParameterEvent>,
    #[cfg(not(target_family = "wasm"))]
    slots: Option<ParameterSlots>,
}

impl ParameterQueue {
    pub fn new() -> Self {
        Self {
            events: VecDeque::with_capacity(4096),
            #[cfg(not(target_family = "wasm"))]
            slots: None,
        }
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    // Every graph owns a separate counter. The session switches its producer
    // handle only when ReplaceGraph is successfully published to the FIFO.
    #[cfg(not(target_family = "wasm"))]
    pub fn prepare_realtime(&mut self) -> ParameterSlots {
        let free = self.events.capacity() - self.events.len();
        let slots = ParameterSlots(Arc::new(AtomicUsize::new(free)));
        self.slots = Some(slots.clone());
        slots
    }

    pub fn insert(&mut self, event: QueuedParameterEvent) {
        let at = self.events.partition_point(|e| e.frame <= event.frame);
        self.events.insert(at, event);
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn accept_reserved(&mut self, event: QueuedParameterEvent, generation: u64) {
        if event.generation.is_some_and(|id| id != generation) {
            if let Some(slots) = &self.slots {
                slots.release();
            }
            return;
        }
        // A reservation covers time spent both in transit and in this deque.
        // Never let a faulty producer cause an allocation on an audio thread.
        if self.len() < self.events.capacity() {
            self.insert(event);
        }
    }

    pub fn next_after(&self, frame: u64) -> Option<u64> {
        let i = self.events.partition_point(|e| e.frame <= frame);
        self.events.get(i).map(|e| e.frame)
    }

    pub fn pop_due(&mut self, frame: u64) -> Option<QueuedParameterEvent> {
        if self.events.front()?.frame > frame {
            return None;
        }
        let event = self.events.pop_front()?;
        #[cfg(not(target_family = "wasm"))]
        if let Some(slots) = &self.slots {
            slots.release();
        }
        Some(event)
    }
}
