//! Real-time ITU-R BS.1770-4 K-weighted Momentary / Short-term / Integrated LUFS & True Peak state.
use oxitone_dsp::biquad::{design, Biquad, BiquadKind};
use oxitone_mixer::TruePeakMeter;
use std::collections::VecDeque;

const SHELF_HZ: f64 = 1681.974450955533;
const SHELF_Q: f64 = 0.7071752369554196;
const SHELF_GAIN_DB: f64 = 3.99984385397;
const HP_HZ: f64 = 38.13547087602444;
const HP_Q: f64 = 0.5003270373238773;
pub(super) const MAX_HISTORY: usize = 600;
const MAX_INTEGRATED_HOPS: usize = 36_000;

pub struct LoudnessState {
    sample_rate: u32,
    k: [[Biquad; 2]; 2],
    hop: usize,
    hop_pos: usize,
    acc: [f64; 2],
    hops: Vec<f64>,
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
        let sr = f64::from(sample_rate.max(8000));
        let stage = |kind, hz, q, gain| Biquad::new(design(kind, sr, hz, q, gain));
        Self {
            sample_rate: sample_rate.max(8000),
            k: [
                [
                    stage(BiquadKind::HighShelf, SHELF_HZ, SHELF_Q, SHELF_GAIN_DB),
                    stage(BiquadKind::Highpass, HP_HZ, HP_Q, 0.0),
                ],
                [
                    stage(BiquadKind::HighShelf, SHELF_HZ, SHELF_Q, SHELF_GAIN_DB),
                    stage(BiquadKind::Highpass, HP_HZ, HP_Q, 0.0),
                ],
            ],
            hop: ((sample_rate.max(8000) as usize) / 10).max(1),
            hop_pos: 0,
            acc: [0.0; 2],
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

            let sl = self.k[0][0].next(xl);
            let yl = self.k[0][1].next(sl);
            let sr_f = self.k[1][0].next(xr);
            let yr = self.k[1][1].next(sr_f);
            self.acc[0] += f64::from(yl) * f64::from(yl);
            self.acc[1] += f64::from(yr) * f64::from(yr);
            self.hop_pos += 1;
            if self.hop_pos == self.hop {
                self.hop_pos = 0;
                if self.hops.len() >= MAX_INTEGRATED_HOPS {
                    self.hops.remove(0);
                }
                self.hops.push(self.acc[0] + self.acc[1]);
                self.acc = [0.0; 2];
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
        let lufs = |z: f64| -> f32 {
            if z > 0.0 {
                (-0.691 + 10.0 * z.log10()) as f32
            } else {
                f32::NEG_INFINITY
            }
        };
        let hop = self.hop as f64;
        if self.hops.len() >= 4 {
            let z: f64 = self.hops[self.hops.len() - 4..].iter().sum::<f64>() / (4.0 * hop);
            self.momentary = lufs(z);
        }
        if self.hops.len() >= 30 {
            let z: f64 = self.hops[self.hops.len() - 30..].iter().sum::<f64>() / (30.0 * hop);
            self.short_term = lufs(z);
        }
        self.integrated = compute_integrated(&self.hops, self.hop);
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

pub fn compute_integrated(hops: &[f64], hop_frames: usize) -> f32 {
    if hops.len() < 4 || hop_frames == 0 {
        return f32::NEG_INFINITY;
    }
    let denom = 4.0 * hop_frames as f64;
    let lufs = |z: f64| -0.691 + 10.0 * z.log10();
    let mut sum_gated = 0.0_f64;
    let mut count_gated = 0usize;
    for w in hops.windows(4) {
        let z = w.iter().sum::<f64>() / denom;
        if z > 0.0 && lufs(z) >= -70.0 {
            sum_gated += z;
            count_gated += 1;
        }
    }
    if count_gated == 0 {
        return f32::NEG_INFINITY;
    }
    let threshold = lufs(sum_gated / count_gated as f64) - 10.0;
    let mut sum_final = 0.0_f64;
    let mut count_final = 0usize;
    for w in hops.windows(4) {
        let z = w.iter().sum::<f64>() / denom;
        if z > 0.0 && lufs(z) > threshold {
            sum_final += z;
            count_final += 1;
        }
    }
    if count_final == 0 {
        f32::NEG_INFINITY
    } else {
        lufs(sum_final / count_final as f64) as f32
    }
}
