//! HAL buffer transfer. All configuration and allocation happen before start.
use crate::stream::Pull;
use coreaudio_sys::{AudioBuffer, AudioBufferList, AudioDeviceID, AudioTimeStamp, OSStatus};
use std::ptr;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

pub(crate) struct CallbackState {
    pull: Pull,
    channels: usize,
    max_frames: usize,
    scratch: Vec<f32>,
    ftz_done: bool,
    pub(crate) invalidated: Arc<AtomicBool>,
}

impl CallbackState {
    pub(crate) fn new(pull: Pull, channels: usize, max_frames: usize) -> Self {
        Self {
            pull,
            channels,
            max_frames,
            scratch: vec![0.0; max_frames * channels],
            ftz_done: false,
            invalidated: Arc::new(AtomicBool::new(false)),
        }
    }

    // Each HAL buffer is interleaved within its own group. Planar output is
    // the special case of one channel per buffer. Validate before consuming
    // any audio so a device format transition cannot leak stale samples.
    fn frames(&self, buffers: &[AudioBuffer]) -> Option<usize> {
        // A change from float32 to integer PCM can preserve the byte layout.
        // Once notified, only a freshly validated callback may pull more PCM.
        if self.invalidated.load(Ordering::Acquire) {
            return None;
        }
        let mut frames = None;
        let mut channels = 0;
        for buf in buffers {
            let width = buf.mNumberChannels as usize;
            let bytes = buf.mDataByteSize as usize;
            if width == 0 || buf.mData.is_null() || !bytes.is_multiple_of(width * 4) {
                return None;
            }
            let n = bytes / (width * 4);
            if n == 0 || n > self.max_frames || frames.is_some_and(|k| k != n) {
                return None;
            }
            frames = Some(n);
            channels += width;
        }
        if channels != self.channels {
            return None;
        }
        frames
    }

    /// SAFETY: non-null buffer data must be distinct writable regions of
    /// at least mDataByteSize bytes, exclusively owned for this call.
    unsafe fn fill(&mut self, buffers: &mut [AudioBuffer]) {
        let Some(frames) = self.frames(buffers) else {
            for buf in buffers {
                if !buf.mData.is_null() {
                    // SAFETY: byte writes require no alignment.
                    unsafe {
                        ptr::write_bytes(buf.mData.cast::<u8>(), 0, buf.mDataByteSize as usize)
                    }
                }
            }
            return;
        };
        let samples = frames * self.channels;
        if let [buf] = buffers {
            let dst = buf.mData.cast::<f32>();
            if dst.is_aligned() {
                // SAFETY: frame count, alignment and the complete layout are checked.
                let out = unsafe { std::slice::from_raw_parts_mut(dst, samples) };
                (self.pull)(out);
                return;
            }
            (self.pull)(&mut self.scratch[..samples]);
            // SAFETY: copy bytes. A typed f32 copy requires aligned data.
            unsafe {
                ptr::copy_nonoverlapping(
                    self.scratch.as_ptr().cast::<u8>(),
                    dst.cast::<u8>(),
                    samples * 4,
                )
            };
            return;
        }

        (self.pull)(&mut self.scratch[..samples]);
        let mut offset = 0;
        for buf in buffers {
            let width = buf.mNumberChannels as usize;
            let dst = buf.mData.cast::<f32>();
            for frame in 0..frames {
                for c in 0..width {
                    let value = self.scratch[frame * self.channels + offset + c];
                    // SAFETY: this group holds exactly frames * width f32s.
                    unsafe { dst.add(frame * width + c).write_unaligned(value) };
                }
            }
            offset += width;
        }
    }
}

/// SAFETY: the stream owns a live CallbackState until HAL has stopped and
/// destroyed the serial IOProc. HAL owns the output list for this call.
pub(crate) unsafe extern "C" fn io_proc(
    _device: AudioDeviceID,
    _now: *const AudioTimeStamp,
    _input: *const AudioBufferList,
    _input_time: *const AudioTimeStamp,
    output: *mut AudioBufferList,
    _output_time: *const AudioTimeStamp,
    client_data: *mut std::ffi::c_void,
) -> OSStatus {
    if output.is_null() {
        return 0;
    }
    // SAFETY: see the IOProc lifetime above.
    let state = unsafe { &mut *client_data.cast::<CallbackState>() };
    if !state.ftz_done {
        oxitone_dsp::ftz::set_ftz_daz(true);
        state.ftz_done = true;
    }
    // SAFETY: HAL appends mNumberBuffers AudioBuffers to the flexible array.
    // Form a raw pointer without borrowing the one-element bindgen field.
    unsafe {
        let count = (*output).mNumberBuffers as usize;
        let slots = ptr::addr_of_mut!((*output).mBuffers).cast::<AudioBuffer>();
        state.fill(std::slice::from_raw_parts_mut(slots, count));
    }
    0
}

#[cfg(test)]
#[path = "../tests/unit/callback.rs"]
mod tests;
