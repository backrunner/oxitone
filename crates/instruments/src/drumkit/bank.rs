//! Pad bank lookup, role parameter mapping, and stereo tilt EQ helpers for `oxitone.drumkit`.

use std::sync::Arc;

use oxitone_dsp::biquad::{design, Biquad, BiquadKind};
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
    tone: f32,
}

impl StereoTiltEq {
    pub fn new(sample_rate: f64, tone: f32) -> Self {
        let gain = f64::from(tone) * TILT_MAX_DB;
        let make = |kind, g| Biquad::new(design(kind, sample_rate, TILT_HZ, TILT_Q, g));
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
            tone,
        }
    }

    pub fn process(&mut self, sample_rate: f64, tone: f32, out_l: &mut [f32], out_r: &mut [f32]) {
        if (tone - self.tone).abs() > 1e-6 {
            let gain = f64::from(tone) * TILT_MAX_DB;
            let lo = design(BiquadKind::LowShelf, sample_rate, TILT_HZ, TILT_Q, -gain);
            let hi = design(BiquadKind::HighShelf, sample_rate, TILT_HZ, TILT_Q, gain);
            for ch in &mut self.channels {
                ch[0].set_coeffs(lo);
                ch[1].set_coeffs(hi);
            }
            self.tone = tone;
        }
        if self.tone.abs() >= 1e-6 {
            self.channels[0][0].process(out_l);
            self.channels[0][1].process(out_l);
            self.channels[1][0].process(out_r);
            self.channels[1][1].process(out_r);
        } else if (tone - self.tone).abs() > 1e-6 {
            self.reset();
        }
    }

    pub fn reset(&mut self) {
        for ch in &mut self.channels {
            for biquad in ch {
                biquad.reset();
            }
        }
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
