//! Stereo non-interleaved → device-native interleaved layout conversion
//! (03-audio-runtime-spec.md §低延迟和设备: worker 写 ring 前转成设备原生
//! 布局；mono 设备输出 (L+R)*0.5；声道数大于 2 的设备其余声道写 0).
//! Runs on the render worker (buffered mode) or, in direct mode, inside
//! the callback as the final interleave step — allocation-free either way.

/// Zero-based device routing selected on the control thread.
#[derive(Clone, Copy)]
pub struct DeviceLayout {
    pub(super) channels: usize,
    pair: [usize; 2],
}

impl DeviceLayout {
    pub fn new(channels: usize, preferred: Option<[usize; 2]>) -> Self {
        assert!(channels > 0);
        let pair = preferred
            .filter(|&[l, r]| l != r && l < channels && r < channels)
            .unwrap_or([0, 1]);
        Self { channels, pair }
    }

    /// Write an interleaved device block. Unrouted channels must be silent.
    pub fn write(self, left: &[f32], right: &[f32], out: &mut [f32]) {
        let frames = left.len().min(right.len());
        debug_assert!(out.len() >= frames * self.channels);
        let [l, r] = self.pair;
        match self.channels {
            1 => {
                for (i, slot) in out[..frames].iter_mut().enumerate() {
                    *slot = oxitone_dsp::gain_pan::stereo_to_mono(left[i], right[i]);
                }
            }
            2 => {
                for i in 0..frames {
                    out[2 * i + l] = left[i];
                    out[2 * i + r] = right[i];
                }
            }
            n => {
                for (i, frame) in out[..frames * n].chunks_exact_mut(n).enumerate() {
                    frame.fill(0.);
                    frame[l] = left[i];
                    frame[r] = right[i];
                }
            }
        }
    }
}

impl From<&oxitone_io_macos::StreamInfo> for DeviceLayout {
    fn from(info: &oxitone_io_macos::StreamInfo) -> Self {
        Self::new(info.channels as usize, info.preferred_stereo)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/realtime/layout.rs"]
mod tests;
