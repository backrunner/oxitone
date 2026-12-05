//! Lock-free single-producer/single-consumer primitives for the realtime
//! path (03-audio-runtime-spec.md §线程模型: HAL callback 只做 ring →
//! output 的 copy；transport/parameter 命令经 lock-free command queue).
//!
//! - [`SpscRing`]: frame-granular interleaved f32 audio ring. Producer is
//!   the render worker, consumer is the HAL callback pull closure.
//! - [`SpscQueue`]: bounded message queue (control → worker, worker/callback
//!   → control diagnostics). Full means drop + `queueDrops++` at the caller.
//!
//! Both are preallocated at session setup; `push`/`pop` are RT-safe.

use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[cfg(not(target_family = "wasm"))]
pub(crate) use crate::realtime::wake::WorkerWake;

/// Cache-line padding (128 bytes covers Apple Silicon L1/L2 lines and x86_64
/// adjacent-line prefetchers) so producer and consumer cursors never false-share.
#[repr(align(128))]
struct CachePadded<T>(T);

/// Frame-based SPSC ring of interleaved f32 samples.
///
/// Backing storage is rounded to a power of two for bitmask indexing, while
/// `capacity` enforces the exact requested horizon so non-power-of-two
/// `renderAheadBlocks` (e.g. 3) never silently add extra latency.
pub struct SpscRing {
    buffer: UnsafeCell<Box<[f32]>>,
    /// Logical sample capacity (`frames * channels`).
    capacity: usize,
    /// Power-of-two backing sample length (`>= capacity`).
    storage_len: usize,
    storage_mask: usize,
    channels: usize,
    /// Producer-only reentrancy guard and monotonic write cursor.
    writing: CachePadded<AtomicBool>,
    write: CachePadded<AtomicUsize>,
    /// Consumer-only reentrancy guard and monotonic read cursor.
    reading: CachePadded<AtomicBool>,
    read: CachePadded<AtomicUsize>,
}

// SAFETY: one thread only ever calls `write_frames` (producer) and one
// thread only ever calls `read_frames` (consumer); `writing`/`reading` guards
// also reject concurrent calls on either end. The producer only writes slots
// in `[write, write + samples)` where `write + samples - read <= capacity <= storage_len`,
// publishing them via `write.store(..., Release)`. The consumer only reads slots
// in `[read, read + samples)` already published by an `Acquire` load of `write`,
// publishing consumption via `read.store(..., Release)`. The index ranges modulo
// `storage_len` never overlap, so no slot is accessed concurrently.
unsafe impl Send for SpscRing {}
unsafe impl Sync for SpscRing {}

impl SpscRing {
    /// Create a ring with exact logical capacity `frames` (backing storage uses
    /// a power-of-two length for mask indexing).
    pub fn new(frames: usize, channels: usize) -> Self {
        assert!(frames > 0 && channels > 0);
        let capacity = frames * channels;
        let storage_len = capacity.next_power_of_two();
        Self {
            buffer: UnsafeCell::new(vec![0.0f32; storage_len].into_boxed_slice()),
            capacity,
            storage_len,
            storage_mask: storage_len - 1,
            channels,
            writing: CachePadded(AtomicBool::new(false)),
            write: CachePadded(AtomicUsize::new(0)),
            reading: CachePadded(AtomicBool::new(false)),
            read: CachePadded(AtomicUsize::new(0)),
        }
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    /// Exact logical capacity in frames.
    pub fn capacity_frames(&self) -> usize {
        self.capacity / self.channels
    }

    pub fn available_to_read_frames(&self) -> usize {
        self.write
            .0
            .load(Ordering::Acquire)
            .wrapping_sub(self.read.0.load(Ordering::Acquire))
            .min(self.capacity)
            / self.channels
    }

    pub fn available_to_write_frames(&self) -> usize {
        self.capacity_frames() - self.available_to_read_frames()
    }

    /// Producer: copy up to `input.len() / channels` frames in. Returns
    /// frames actually written.
    pub fn write_frames(&self, input: &[f32]) -> usize {
        if self.writing.0.swap(true, Ordering::Acquire) {
            return 0;
        }
        let write = self.write.0.load(Ordering::Relaxed);
        let read = self.read.0.load(Ordering::Acquire);
        let occupied = write.wrapping_sub(read).min(self.capacity);
        let free_frames = (self.capacity - occupied) / self.channels;
        let frames = (input.len() / self.channels).min(free_frames);
        if frames == 0 {
            self.writing.0.store(false, Ordering::Release);
            return 0;
        }
        let samples = frames * self.channels;
        let start = write & self.storage_mask;
        let first = samples.min(self.storage_len - start);
        // SAFETY: `[write, write + samples)` is disjoint from `[read, write)`
        // because `occupied + samples <= capacity <= storage_len`, and `writing`
        // excludes other producers.
        unsafe {
            let dst = (*self.buffer.get()).as_mut_ptr();
            std::ptr::copy_nonoverlapping(input.as_ptr(), dst.add(start), first);
            if first < samples {
                std::ptr::copy_nonoverlapping(input.as_ptr().add(first), dst, samples - first);
            }
        }
        self.write
            .0
            .store(write.wrapping_add(samples), Ordering::Release);
        self.writing.0.store(false, Ordering::Release);
        frames
    }

    /// Consumer: copy up to `out.len() / channels` frames out. Returns
    /// frames actually read; callers zero-fill the remainder (underrun).
    pub fn read_frames(&self, out: &mut [f32]) -> usize {
        if self.reading.0.swap(true, Ordering::Acquire) {
            return 0;
        }
        let read = self.read.0.load(Ordering::Relaxed);
        let write = self.write.0.load(Ordering::Acquire);
        let available_frames = write.wrapping_sub(read).min(self.capacity) / self.channels;
        let frames = (out.len() / self.channels).min(available_frames);
        if frames == 0 {
            self.reading.0.store(false, Ordering::Release);
            return 0;
        }
        let samples = frames * self.channels;
        let start = read & self.storage_mask;
        let first = samples.min(self.storage_len - start);
        // SAFETY: `[read, read + samples)` was published by the producer's
        // Release store to `write` observed by our Acquire load above, and
        // `reading` excludes other consumers.
        unsafe {
            let src = (*self.buffer.get()).as_ptr();
            std::ptr::copy_nonoverlapping(src.add(start), out.as_mut_ptr(), first);
            if first < samples {
                std::ptr::copy_nonoverlapping(src, out.as_mut_ptr().add(first), samples - first);
            }
        }
        self.read
            .0
            .store(read.wrapping_add(samples), Ordering::Release);
        self.reading.0.store(false, Ordering::Release);
        frames
    }
}

/// Bounded MPMC queue: control and device monitor may publish concurrently.
pub struct SpscQueue<T> {
    queue: crossbeam_queue::ArrayQueue<T>,
}

impl<T> SpscQueue<T> {
    pub fn new(capacity: usize) -> Self {
        Self {
            queue: crossbeam_queue::ArrayQueue::new(capacity.max(2)),
        }
    }
    pub fn push(&self, value: T) -> Result<(), T> {
        self.queue.push(value)
    }
    pub fn pop(&self) -> Option<T> {
        self.queue.pop()
    }
    pub fn is_full(&self) -> bool {
        self.queue.is_full()
    }
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}

#[cfg(not(target_family = "wasm"))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_roundtrip_preserves_order() {
        let ring = SpscRing::new(8, 2);
        let input: Vec<f32> = (0..16).map(|i| i as f32).collect();
        assert_eq!(ring.write_frames(&input), 8);
        assert_eq!(ring.available_to_read_frames(), 8);
        assert_eq!(ring.write_frames(&input), 0, "full ring refuses writes");
        let mut out = vec![0.0; 10];
        assert_eq!(ring.read_frames(&mut out), 5);
        assert_eq!(out, input[..10]);
        assert_eq!(ring.available_to_read_frames(), 3);
    }

    #[test]
    fn ring_wraps_around() {
        let ring = SpscRing::new(4, 2);
        let a = [1.0, 2.0, 3.0, 4.0];
        let b = [5.0, 6.0];
        assert_eq!(ring.write_frames(&a), 2);
        let mut out = vec![0.0; 2];
        assert_eq!(ring.read_frames(&mut out), 1);
        assert_eq!(ring.write_frames(&a), 2);
        assert_eq!(ring.write_frames(&b), 1);
        let mut all = vec![0.0; 10];
        assert_eq!(ring.read_frames(&mut all), 4);
        assert_eq!(all, [3.0, 4.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 0.0, 0.0]);
    }

    #[test]
    fn ring_survives_concurrent_stress() {
        // Producer/consumer threads exchange a monotonically increasing
        // sequence; any race shows up as a discontinuity.
        let ring = std::sync::Arc::new(SpscRing::new(256, 2));
        let producer_ring = ring.clone();
        let consumer_ring = ring;
        let total_frames = 2_000_000usize;
        let producer = std::thread::spawn(move || {
            let mut value = 0.0f32;
            let mut buffer = vec![0.0; 128 * 2];
            let mut sent = 0;
            while sent < total_frames {
                for slot in &mut buffer {
                    *slot = value;
                    value += 1.0;
                }
                let frames = buffer.len() / 2;
                let written = producer_ring.write_frames(&buffer);
                sent += written;
                // Rewind unwritten samples (they must be resent).
                if written < frames {
                    value -= ((frames - written) * 2) as f32;
                }
            }
        });
        let consumer = std::thread::spawn(move || {
            let mut expected = 0.0f32;
            let mut got = 0;
            let mut buffer = vec![0.0; 96 * 2];
            while got < total_frames {
                let read = consumer_ring.read_frames(&mut buffer);
                for &sample in &buffer[..read * 2] {
                    assert_eq!(sample, expected, "sequence broke");
                    expected += 1.0;
                }
                got += read;
                if read == 0 {
                    std::thread::yield_now();
                }
            }
        });
        producer.join().unwrap();
        consumer.join().unwrap();
    }

    #[test]
    fn ring_preserves_exact_non_power_of_two_capacity() {
        let ring = SpscRing::new(3, 2);
        assert_eq!(ring.capacity_frames(), 3);
        let input = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        assert_eq!(ring.write_frames(&input), 3);
        assert_eq!(ring.available_to_read_frames(), 3);
        assert_eq!(ring.available_to_write_frames(), 0);
        let mut out = [0.0; 4];
        assert_eq!(ring.read_frames(&mut out), 2);
        assert_eq!(out, [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(ring.write_frames(&input[4..]), 2);
        let mut rest = [0.0; 6];
        assert_eq!(ring.read_frames(&mut rest), 3);
        assert_eq!(rest, [5.0, 6.0, 5.0, 6.0, 7.0, 8.0]);
    }

    #[test]
    fn queue_push_pop_and_full() {
        let queue = SpscQueue::new(2);
        assert!(queue.push(1).is_ok());
        assert!(queue.push(2).is_ok());
        assert_eq!(queue.push(3), Err(3));
        assert_eq!(queue.pop(), Some(1));
        assert_eq!(queue.pop(), Some(2));
        assert_eq!(queue.pop(), None);
    }
}
