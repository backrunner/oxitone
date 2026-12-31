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
    crest_db: f32,
    hop_peak: f32,
    hop_energy: f64,
    hop_frames: usize,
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
            crest_db: f32::NEG_INFINITY,
            hop_peak: 0.,
            hop_energy: 0.,
            hop_frames: 0,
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
        for &[xl, xr] in interleaved.as_chunks::<2>().0 {
            self.left_scratch.push(xl);
            self.right_scratch.push(xr);
            self.hop_peak = self.hop_peak.max(xl.abs()).max(xr.abs());
            self.hop_energy += f64::from(xl).powi(2) + f64::from(xr).powi(2);
            self.hop_frames += 1;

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
    }

    fn update_loudness_metrics(&mut self) {
        let rms = (self.hop_energy / (2 * self.hop_frames) as f64).sqrt();
        self.crest_db = if rms > 0. {
            (20. * (f64::from(self.hop_peak) / rms).log10()) as f32
        } else {
            f32::NEG_INFINITY
        };
        self.hop_peak = 0.;
        self.hop_energy = 0.;
        self.hop_frames = 0;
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
        let peak = self.true_peak_meter.true_peak();
        let tp_db = if peak > 0.0 {
            (20. * peak.log10()) as f32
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
