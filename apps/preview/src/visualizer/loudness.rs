//! Real-time ITU-R BS.1770-5 K-weighted Momentary / Short-term / Integrated LUFS & True Peak state.
use oxitone_dsp::meter::{integrated_lufs, window_lufs, LoudnessAccumulator, LoudnessHop};
use oxitone_mixer::TruePeakMeter;
use std::collections::VecDeque;

pub(super) const MAX_HISTORY: usize = 600;
const MAX_INTEGRATED_HOPS: usize = 36_000;

pub struct LoudnessState {
    sample_rate: u32,
    weighting: LoudnessAccumulator,
    hops: Vec<LoudnessHop>,
    history: VecDeque<(f32, f32)>,
    true_peak_meter: TruePeakMeter,
    true_peak_max: f32,
    crest_db: f32,
    momentary: f32,
    short_term: f32,
    integrated: f32,
    left_scratch: Vec<f32>,
    right_scratch: Vec<f32>,
}

impl Default for LoudnessState {
    fn default() -> Self {
        Self::new(48_000)
    }
}

impl LoudnessState {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate: sample_rate.max(8000),
            weighting: LoudnessAccumulator::new(sample_rate),
            hops: Vec::with_capacity(600),
            history: VecDeque::with_capacity(MAX_HISTORY),
            true_peak_meter: TruePeakMeter::new(8192),
            true_peak_max: 0.0,
            crest_db: 0.0,
            momentary: f32::NEG_INFINITY,
            short_term: f32::NEG_INFINITY,
            integrated: f32::NEG_INFINITY,
            left_scratch: Vec::with_capacity(4096),
            right_scratch: Vec::with_capacity(4096),
        }
    }

    pub fn reset(&mut self) {
        let sr = self.sample_rate;
        *self = Self::new(sr);
    }

    pub fn push(&mut self, interleaved: &[f32], sample_rate: u32) {
        if sample_rate.max(8000) != self.sample_rate {
            *self = Self::new(sample_rate);
        }
        if interleaved.len() < 2 {
            return;
        }
        self.left_scratch.clear();
        self.right_scratch.clear();
        let mut peak = 0.0_f32;
        let mut sq = 0.0_f64;
        for frame in interleaved.chunks_exact(2) {
            let (xl, xr) = (frame[0], frame[1]);
            self.left_scratch.push(xl);
            self.right_scratch.push(xr);
            peak = peak.max(xl.abs()).max(xr.abs());
            sq += f64::from(xl) * f64::from(xl) + f64::from(xr) * f64::from(xr);

            if let Some(hop) = self.weighting.add_frame(xl, xr) {
                if self.hops.len() >= MAX_INTEGRATED_HOPS {
                    self.hops.remove(0);
                }
                self.hops.push(hop);
                self.update_loudness_metrics();
            }
        }
        for (cl, cr) in self
            .left_scratch
            .chunks(8192)
            .zip(self.right_scratch.chunks(8192))
        {
            self.true_peak_meter.add_block(cl, cr);
        }
        self.true_peak_max = self.true_peak_max.max(self.true_peak_meter.true_peak());
        let rms = (sq / self.left_scratch.len().max(1) as f64 / 2.0).sqrt() as f32;
        if peak > 1e-6 && rms > 1e-6 {
            let crest = (20.0 * (peak / rms).log10()).clamp(0.0, 40.0);
            self.crest_db = if self.crest_db == 0.0 {
                crest
            } else {
                self.crest_db * 0.7 + crest * 0.3
            };
        }
    }

    fn update_loudness_metrics(&mut self) {
        let n = self.hops.len();
        if n >= 4 {
            self.momentary = window_lufs(&self.hops[n - 4..]) as f32;
        }
        if n >= 30 {
            self.short_term = window_lufs(&self.hops[n - 30..]) as f32;
        }
        self.integrated = integrated_lufs(&self.hops) as f32;
        if self.history.len() >= MAX_HISTORY {
            self.history.pop_front();
        }
        self.history.push_back((self.momentary, self.short_term));
    }

    pub fn metrics(&self) -> (f32, f32, f32, f32, f32) {
        let tp_db = if self.true_peak_max > 0.0 {
            20.0 * self.true_peak_max.log10()
        } else {
            f32::NEG_INFINITY
        };
        (
            self.momentary,
            self.short_term,
            self.integrated,
            tp_db,
            self.crest_db,
        )
    }

    pub(super) fn tail_history(&self, max_pts: usize) -> Vec<(f32, f32)> {
        let skip = self.history.len().saturating_sub(max_pts);
        self.history.iter().skip(skip).copied().collect()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/visualizer/loudness.rs"]
mod tests;
