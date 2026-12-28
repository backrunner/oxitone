//! Preallocated voice pool with a compile-time capacity bound and
//! quietest-then-oldest stealing. No allocation after `new`; all methods are
//! RT-safe (03-audio-runtime-spec.md §CPU 尖峰防线).

/// Slot state tracked next to the caller's voice payload.
pub struct VoiceSlot<V> {
    pub voice: V,
    active: bool,
    age: u64,
    level: f32,
}

impl<V> VoiceSlot<V> {
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Last level reported via `allocate`/`update_level`; the steal metric.
    pub fn level(&self) -> f32 {
        self.level
    }
}

/// Fixed-capacity pool. `V: Default` so the backing array is built once.
pub struct VoicePool<V: Default, const N: usize> {
    slots: Box<[VoiceSlot<V>; N]>,
    clock: u64,
}

impl<V: Default, const N: usize> VoicePool<V, N> {
    pub fn new() -> Self {
        // Build one slot at a time. Boxing an already initialized array can
        // materialize several copies of a large synth pool on a host stack.
        let mut slots = Vec::with_capacity(N);
        slots.resize_with(N, || VoiceSlot {
            voice: V::default(),
            active: false,
            age: 0,
            level: 0.0,
        });
        Self {
            slots: slots
                .try_into()
                .unwrap_or_else(|_| unreachable!("fixed pool capacity")),
            clock: 0,
        }
    }

    pub const fn capacity(&self) -> usize {
        N
    }

    /// Take a free slot, or steal the quietest active voice (ties broken by
    /// oldest age). Returns the slot index. RT-safe, never allocates.
    pub fn allocate(&mut self, initial_level: f32) -> usize {
        self.clock += 1;
        let index = match self.slots.iter().position(|s| !s.active) {
            Some(i) => i,
            None => self.steal_candidate(),
        };
        let slot = &mut self.slots[index];
        slot.active = true;
        slot.age = self.clock;
        slot.level = initial_level;
        index
    }

    fn steal_candidate(&self) -> usize {
        let mut best = 0usize;
        for i in 1..N {
            let (candidate, current) = (&self.slots[i], &self.slots[best]);
            let quieter = candidate.level < current.level;
            let tie_older = candidate.level == current.level && candidate.age < current.age;
            if quieter || tie_older {
                best = i;
            }
        }
        best
    }

    /// Return a slot to the free list.
    pub fn release(&mut self, index: usize) {
        self.slots[index].active = false;
    }

    /// Deactivate all voice slots in place without re-initializing backing arrays.
    pub fn clear(&mut self) {
        self.clear_with(|_| {});
    }

    /// Deactivate all slots and reset payloads allocated since the last
    /// clear. Released slots still carry DSP history. Never-used slots
    /// retain the initial state prepared off the render thread.
    pub fn clear_with(&mut self, mut reset: impl FnMut(&mut V)) {
        for slot in self.slots.iter_mut() {
            if slot.age != 0 {
                reset(&mut slot.voice);
            }
            slot.active = false;
            slot.age = 0;
            slot.level = 0.0;
        }
        self.clock = 0;
    }

    /// Update the steal metric (e.g. current envelope level, each block).
    pub fn update_level(&mut self, index: usize, level: f32) {
        self.slots[index].level = level;
    }

    pub fn slot(&self, index: usize) -> &VoiceSlot<V> {
        &self.slots[index]
    }

    pub fn slot_mut(&mut self, index: usize) -> &mut VoiceSlot<V> {
        &mut self.slots[index]
    }

    pub fn active_count(&self) -> usize {
        self.slots.iter().filter(|s| s.active).count()
    }

    /// Indices of active slots in slot order (deterministic summation).
    pub fn iter_active(&self) -> impl Iterator<Item = usize> + '_ {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.active.then_some(i))
    }
}

impl<V: Default, const N: usize> Default for VoicePool<V, N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "../tests/unit/voice.rs"]
mod tests;
