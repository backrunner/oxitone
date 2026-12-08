//! Pad bank lookup, role parameter mapping, and stereo tilt EQ helpers for `oxitone.drumkit`.

use std::sync::Arc;

use oxitone_dsp::biquad::{design, Biquad, BiquadKind};
use oxitone_dsp::gain_pan::OnePoleSmoother;
use oxitone_graph::drumkit::Role;
use oxitone_samples::PreparedSample;

use super::params as p;

const TILT_HZ: f64 = 1000.0;
const TILT_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;
const TILT_MAX_DB: f64 = 6.0;

pub(crate) struct DrumRegion {
    pub sample: Arc<PreparedSample>,
    pub root: f64,
    pub role: Role,
    pub gain: f64,
    pub pan: f64,
    pub tune_semitones: f64,
    pub choke_group: u8,
}

pub(crate) struct DrumBank {
    pub regions: Vec<DrumRegion>,
    pub lookup: Vec<u16>,
}

impl DrumBank {
    pub fn select(&self, key: u8, velocity: f32) -> Option<usize> {
        let v = (velocity.clamp(0.0, 1.0) * 127.0).round().clamp(1.0, 127.0) as usize;
        let index = *self.lookup.get(key as usize * 128 + v)?;
        (index != u16::MAX).then_some(index as usize)
    }
}

pub(crate) struct StereoTiltEq {
    channels: [[Biquad; 2]; 2],
    smoother: OnePoleSmoother,
    tone: f32,
}

impl StereoTiltEq {
    pub fn new(sample_rate: f64, tone: f32) -> Self {
        let gain = f64::from(tone) * TILT_MAX_DB;
        let make = |kind, g| Biquad::new(design(kind, sample_rate, TILT_HZ, TILT_Q, g));
        let mut smoother = OnePoleSmoother::new(sample_rate, 5.0);
        smoother.snap(tone);
        Self {
            channels: [
                [
                    make(BiquadKind::LowShelf, -gain),
                    make(BiquadKind::HighShelf, gain),
                ],
                [
                    make(BiquadKind::LowShelf, -gain),
                    make(BiquadKind::HighShelf, gain),
                ],
            ],
            smoother,
            tone,
        }
    }

    pub fn process(&mut self, sample_rate: f64, tone: f32, out_l: &mut [f32], out_r: &mut [f32]) {
        self.smoother.set_target(tone);
        if self.smoother.is_settled() && self.tone.abs() < 1e-6 && tone.abs() < 1e-6 {
            return;
        }
        let frames = out_l.len();
        let mut k = 0usize;
        while k < frames {
            let end = (k + 16).min(frames);
            for _ in k..end {
                self.smoother.next_sample();
            }
            let current = self.smoother.value();
            if (current - self.tone).abs() > 1e-6 {
                let gain = f64::from(current) * TILT_MAX_DB;
                let lo = design(BiquadKind::LowShelf, sample_rate, TILT_HZ, TILT_Q, -gain);
                let hi = design(BiquadKind::HighShelf, sample_rate, TILT_HZ, TILT_Q, gain);
                for ch in &mut self.channels {
                    ch[0].set_coeffs(lo);
                    ch[1].set_coeffs(hi);
                }
                self.tone = current;
            }
            if self.smoother.is_settled() && self.tone.abs() < 1e-6 && tone.abs() < 1e-6 {
                self.reset();
                return;
            }
            self.channels[0][0].process(&mut out_l[k..end]);
            self.channels[0][1].process(&mut out_l[k..end]);
            self.channels[1][0].process(&mut out_r[k..end]);
            self.channels[1][1].process(&mut out_r[k..end]);
            k = end;
        }
    }

    pub fn reset(&mut self) {
        for ch in &mut self.channels {
            for biquad in ch {
                biquad.reset();
            }
        }
        self.smoother.snap(self.tone);
    }
}

pub(crate) fn role_level(values: &[f64], role: Role) -> f64 {
    match role {
        Role::Kick => values[p::KICK_LEVEL],
        Role::Snare => values[p::SNARE_LEVEL],
        Role::Hat => values[p::HAT_LEVEL],
        Role::Tom => values[p::TOM_LEVEL],
        Role::Cymbal => values[p::CYMBAL_LEVEL],
        Role::Perc => values[p::PERC_LEVEL],
    }
}

pub(crate) fn role_tune(values: &[f64], role: Role) -> f64 {
    match role {
        Role::Kick => values[p::KICK_TUNE],
        Role::Snare => values[p::SNARE_TUNE],
        Role::Hat => values[p::HAT_TUNE],
        Role::Tom => values[p::TOM_TUNE],
        Role::Cymbal | Role::Perc => 0.0,
    }
}

pub(crate) fn role_decay(values: &[f64], role: Role) -> f64 {
    match role {
        Role::Kick => values[p::KICK_DECAY],
        Role::Snare => values[p::SNARE_DECAY],
        Role::Hat => values[p::HAT_DECAY],
        Role::Cymbal => values[p::CYMBAL_DECAY],
        Role::Tom | Role::Perc => 1.0,
    }
}
