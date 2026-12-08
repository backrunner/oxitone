//! Lock-free SPSC audio tap for DAW visualizer inserts.
//! Zero external dependencies (Wasm-compatible); `capture` is hard-realtime safe.

use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering};

/// Cache-line padding (128 bytes covers Apple Silicon L1/L2 lines and x86_64
/// adjacent-line prefetchers) so producer and consumer cursors never false-share.
#[repr(align(128))]
struct CachePadded<T>(T);

/// Lock-free stereo SPSC ring + atomic peak/RMS meters for one insert tap.
pub struct AudioTap {
    buffer: UnsafeCell<Box<[f32]>>,
    capacity: usize,
    storage_len: usize,
    storage_mask: usize,
    writing: CachePadded<AtomicBool>,
    write: CachePadded<AtomicUsize>,
    reading: CachePadded<AtomicBool>,
    read: CachePadded<AtomicUsize>,
    peak: AtomicU32,
    rms: AtomicU32,
    dropped: AtomicU64,
    /// `0` = follow graph `slot.bypass`, `1` = force active, `2` = force bypassed.
    bypass_override: AtomicU8,
}

// SAFETY: one audio producer calls `capture` and one UI consumer calls
// `read_frames`. `writing`/`reading` guards reject concurrent access on either
// side, and `[write, write + samples)` never overlaps `[read, write)`.
unsafe impl Send for AudioTap {}
unsafe impl Sync for AudioTap {}

impl AudioTap {
    pub fn new(frames: usize) -> Self {
        assert!(frames > 0);
        let capacity = frames * 2;
        let storage_len = capacity.next_power_of_two();
        Self {
            buffer: UnsafeCell::new(vec![0.0f32; storage_len].into_boxed_slice()),
            capacity,
            storage_len,
            storage_mask: storage_len - 1,
            writing: CachePadded(AtomicBool::new(false)),
            write: CachePadded(AtomicUsize::new(0)),
            reading: CachePadded(AtomicBool::new(false)),
            read: CachePadded(AtomicUsize::new(0)),
            peak: AtomicU32::new(0),
            rms: AtomicU32::new(0),
            dropped: AtomicU64::new(0),
            bypass_override: AtomicU8::new(0),
        }
    }

    pub fn capacity_frames(&self) -> usize {
        self.capacity / 2
    }

    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    pub fn set_bypass_override(&self, bypass: Option<bool>) {
        let code = match bypass {
            None => 0,
            Some(false) => 1,
            Some(true) => 2,
        };
        self.bypass_override.store(code, Ordering::Relaxed);
    }

    #[inline]
    pub fn effective_bypass(&self, graph_bypass: bool) -> bool {
        match self.bypass_override.load(Ordering::Relaxed) {
            1 => false,
            2 => true,
            _ => graph_bypass,
        }
    }

    pub fn meter(&self) -> (f32, f32) {
        (
            f32::from_bits(self.peak.swap(0, Ordering::Relaxed)),
            f32::from_bits(self.rms.load(Ordering::Relaxed)),
        )
    }

    pub fn reset_meters(&self) {
        self.peak.store(0, Ordering::Relaxed);
        self.rms.store(0, Ordering::Relaxed);
    }

    /// Producer (audio thread): capture stereo slices without allocating or locking.
    pub fn capture(&self, left: &[f32], right: &[f32]) {
        let total = left.len().min(right.len());
        if total == 0 {
            return;
        }
        let mut buffer = [0.0f32; 512];
        let mut peak = 0.0f32;
        let mut square = 0.0f64;
        for start in (0..total).step_by(256) {
            let frames = (total - start).min(256);
            for i in 0..frames {
                let l = sanitize(left[start + i]);
                let r = sanitize(right[start + i]);
                peak = peak.max(l.abs()).max(r.abs());
                square += f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r);
                buffer[2 * i] = l;
                buffer[2 * i + 1] = r;
            }
            let wrote = self.write_frames(&buffer[..frames * 2]);
            self.dropped
                .fetch_add((frames - wrote) as u64, Ordering::Relaxed);
        }
        self.peak.fetch_max(peak.to_bits(), Ordering::Relaxed);
        let rms = (square / (total * 2) as f64).sqrt() as f32;
        self.rms.store(rms.to_bits(), Ordering::Relaxed);
    }

    /// Write interleaved stereo frames into the ring. Returns frames written.
    pub fn write_frames(&self, input: &[f32]) -> usize {
        if self.writing.0.swap(true, Ordering::Acquire) {
            return 0;
        }
        let write = self.write.0.load(Ordering::Relaxed);
        let read = self.read.0.load(Ordering::Acquire);
        let occupied = write.wrapping_sub(read).min(self.capacity);
        let free_frames = (self.capacity - occupied) / 2;
        let frames = (input.len() / 2).min(free_frames);
        if frames == 0 {
            self.writing.0.store(false, Ordering::Release);
            return 0;
        }
        let samples = frames * 2;
        let start = write & self.storage_mask;
        let first = samples.min(self.storage_len - start);
        // SAFETY: `[write, write + samples)` is disjoint from `[read, write)`
        // and `writing` excludes concurrent producers.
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

    /// Consumer (UI thread): read up to `out.len() / 2` interleaved stereo frames.
    pub fn read_frames(&self, out: &mut [f32]) -> usize {
        if self.reading.0.swap(true, Ordering::Acquire) {
            return 0;
        }
        let read = self.read.0.load(Ordering::Relaxed);
        let write = self.write.0.load(Ordering::Acquire);
        let available_frames = write.wrapping_sub(read).min(self.capacity) / 2;
        let frames = (out.len() / 2).min(available_frames);
        if frames == 0 {
            self.reading.0.store(false, Ordering::Release);
            return 0;
        }
        let samples = frames * 2;
        let start = read & self.storage_mask;
        let first = samples.min(self.storage_len - start);
        // SAFETY: `[read, read + samples)` was published by `write.store(..., Release)`
        // and `reading` excludes concurrent consumers.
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

#[inline]
fn sanitize(value: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}
