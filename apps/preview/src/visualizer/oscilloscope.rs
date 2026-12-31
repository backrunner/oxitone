//! Real-time oscilloscope waveform analyzer state and trigger detection.
use std::collections::VecDeque;

const MAX_RING_FRAMES: usize = 192_000;

#[derive(Default)]
pub struct OscilloscopeState {
    ring: VecDeque<[f32; 2]>,
    sample_rate: f64,
}

impl OscilloscopeState {
    pub(super) fn restart_window(&mut self) {
        self.ring.clear();
    }

    pub fn push(&mut self, interleaved: &[f32], sample_rate: f64) {
        if self.sample_rate != sample_rate {
            *self = Self {
                sample_rate,
                ..Self::default()
            };
        }
        let frames = interleaved.as_chunks::<2>().0;
        let tail = &frames[frames.len().saturating_sub(MAX_RING_FRAMES)..];
        self.ring
            .drain(..(self.ring.len() + tail.len()).saturating_sub(MAX_RING_FRAMES));
        self.ring.extend(tail);
    }

    pub fn window_slice(
        &self,
        sync_mode: i32,
        win_frames: usize,
        trigger_level: f32,
        channel_mode: i32,
    ) -> Vec<[f32; 2]> {
        if self.ring.is_empty() || win_frames == 0 {
            return vec![];
        }
        let available = self.ring.len();
        let len = win_frames.min(available);
        let start = if sync_mode == 0 && available > len {
            find_rising_trigger(
                &self.ring,
                len,
                trigger_level,
                channel_mode,
                (self.sample_rate * 0.05) as usize,
            )
            .unwrap_or(available - len)
        } else {
            available - len
        };
        self.ring.iter().skip(start).take(len).copied().collect()
    }

    pub(super) fn has_signal(&self) -> bool {
        self.ring
            .iter()
            .rev()
            .take(1024)
            .any(|[l, r]| l.abs().max(r.abs()) > 1e-4)
    }
}

/// Peak, stereo RMS and mid DC over the very same samples shown on the ruler.
pub(super) fn levels(frames: &[[f32; 2]]) -> (f32, f32, f32) {
    let mut peak = 0_f32;
    let mut energy = 0.;
    let mut sum = 0.;
    for &[l, r] in frames {
        peak = peak.max(l.abs()).max(r.abs());
        energy += f64::from(l).powi(2) + f64::from(r).powi(2);
        sum += f64::from(l) + f64::from(r);
    }
    let n = (2 * frames.len().max(1)) as f64;
    (peak, (energy / n).sqrt() as f32, (sum / n) as f32)
}

pub(super) fn channels([l, r]: [f32; 2], mode: i32) -> [f32; 2] {
    if mode == 2 {
        [l * 0.5 + r * 0.5, l * 0.5 - r * 0.5]
    } else {
        [l, r]
    }
}

pub(crate) fn active(sync: i32, parameter: &str) -> bool {
    match parameter {
        "windowMs" => sync != 2,
        "windowBeats" => sync == 2,
        "triggerLevel" => sync == 0,
        _ => true,
    }
}

pub fn find_rising_trigger(
    ring: &VecDeque<[f32; 2]>,
    win_frames: usize,
    level: f32,
    channel_mode: i32,
    lookback: usize,
) -> Option<usize> {
    let available = ring.len();
    if available <= win_frames || win_frames == 0 {
        return None;
    }
    let latest_start = available - win_frames;
    let search_start = latest_start.saturating_sub(lookback.max(win_frames));
    let sample_at = |idx: usize| -> f32 {
        let [l, r] = ring[idx];
        if channel_mode == 1 {
            l
        } else {
            l * 0.5 + r * 0.5
        }
    };
    let hyst = level - 0.02;
    let mut armed = false;
    let mut match_idx = None;
    for idx in search_start..=latest_start {
        let s = sample_at(idx);
        if s <= hyst {
            armed = true;
        } else if armed && s >= level {
            match_idx = Some(idx);
            armed = false;
        }
    }
    match_idx
}
