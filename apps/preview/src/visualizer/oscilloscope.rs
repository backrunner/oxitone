//! Real-time oscilloscope waveform analyzer state and trigger detection.
use std::collections::VecDeque;

const MAX_RING_FRAMES: usize = 192_000;

#[derive(Default)]
pub struct OscilloscopeState {
    ring: VecDeque<[f32; 2]>,
    sample_rate: f64,
    peak: f32,
    rms: f32,
    dc: f32,
}

impl OscilloscopeState {
    pub fn push(&mut self, interleaved: &[f32], sample_rate: f64) {
        if self.sample_rate != sample_rate {
            *self = Self {
                sample_rate,
                ..Self::default()
            };
        }
        let mut peak = 0.0_f32;
        let mut sq = 0.0_f64;
        let mut sum = 0.0_f64;
        let mut count = 0usize;
        for frame in interleaved.chunks_exact(2) {
            if self.ring.len() >= MAX_RING_FRAMES {
                self.ring.pop_front();
            }
            let [l, r] = [frame[0], frame[1]];
            self.ring.push_back([l, r]);
            peak = peak.max(l.abs()).max(r.abs());
            sq += f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r);
            sum += f64::from(l + r) * 0.5;
            count += 1;
        }
        if count > 0 {
            self.peak = peak.max(self.peak * 0.85);
            self.rms = (sq / (count * 2) as f64).sqrt() as f32;
            self.dc = (sum / count as f64) as f32;
        } else {
            self.peak *= 0.85;
            self.rms *= 0.8;
        }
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
        let start = if sync_mode == 0 && available > len + 2 {
            find_rising_trigger(&self.ring, len, trigger_level, channel_mode)
                .unwrap_or(available - len)
        } else {
            available - len
        };
        self.ring.iter().skip(start).take(len).copied().collect()
    }

    pub(super) fn peak(&self) -> f32 {
        self.peak
    }

    pub(super) fn rms(&self) -> f32 {
        self.rms
    }

    pub(super) fn dc(&self) -> f32 {
        self.dc
    }
}

pub(super) fn channels([l, r]: [f32; 2], mode: i32) -> [f32; 2] {
    if mode == 2 {
        [(l + r) * 0.5, (l - r) * 0.5]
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
) -> Option<usize> {
    let available = ring.len();
    if available <= win_frames + 1 {
        return None;
    }
    let latest_start = available - win_frames;
    let search_start = latest_start.saturating_sub(win_frames);
    let sample_at = |idx: usize| -> f32 {
        let [l, r] = ring[idx];
        if channel_mode == 1 {
            l
        } else {
            0.5 * (l + r)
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
