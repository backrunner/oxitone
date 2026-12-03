//! Shared periodic LFO ducking envelope for dynamics effects (`compressor`, `limiter`).
//! Tempo-synced `rateBeats` is converted to `rateSeconds` by the graph builder;
//! DSP reads `rateSeconds` only.

use super::controls::{Control as C, Controls};
use oxitone_graph::ParameterEvent;
use std::f64::consts::TAU;

pub(super) const LFO_CONTROLS: [C; 5] = [
    C::beats("rateBeats", "Rate (beats)", 0.0625, 16., 1.),
    C::seconds("rateSeconds", "Rate (seconds)", 0.02, 10., 0.5),
    C::linear("lfoDepth", "LFO Depth", 0., 1., 0.),
    C::choice("lfoShape", "LFO Shape", 3., 0.),
    C::linear("lfoPhase", "LFO Phase", 0., 1., 0.),
];

/// Normalized LFO ducking curve in `[0, 1]` for cycle phase `p` in `[0, 1)`.
/// `0.0` is deepest duck at downbeat `p = 0`; `1.0` is full recovery.
#[inline]
pub fn lfo_wave(shape: u8, phase: f64) -> f64 {
    let p = phase.rem_euclid(1.0);
    match shape {
        1 => 0.5 - 0.5 * (TAU * p).cos(),
        2 => 1.0 - (2.0 * p - 1.0).abs(),
        3 => {
            if p < 0.5 {
                0.0
            } else {
                1.0
            }
        }
        _ => p * (2.0 - p),
    }
}

pub(super) struct LfoDucker {
    rate: f64,
    controls: Controls<5>,
    phase: f64,
    mod_gain: f64,
    smooth_c: f64,
    preroll_samples: usize,
    preroll_remaining: usize,
}

impl LfoDucker {
    pub(super) fn new(rate: f64) -> Self {
        Self::with_preroll(rate, 0)
    }

    pub(super) fn with_preroll(rate: f64, preroll_samples: usize) -> Self {
        Self {
            rate,
            controls: Controls::new(&LFO_CONTROLS, rate),
            phase: 0.0,
            mod_gain: 1.0,
            smooth_c: 1.0 - (-1.0 / (0.0015 * rate)).exp(),
            preroll_samples,
            preroll_remaining: preroll_samples,
        }
    }

    pub(super) fn events(&mut self, events: &[ParameterEvent<'_>]) {
        self.controls.events(events);
    }

    #[inline]
    pub(super) fn next(&mut self) -> f32 {
        let v = self.controls.next();
        if self.preroll_remaining > 0 {
            self.preroll_remaining -= 1;
            return 1.0;
        }
        let p = (self.phase + v[4]).rem_euclid(1.0);
        let wave = lfo_wave(v[3].round() as u8, p);
        let target_mod = 1.0 - v[2] * (1.0 - wave);
        self.mod_gain += (target_mod - self.mod_gain) * self.smooth_c;
        if (target_mod - self.mod_gain).abs() < 1e-12 {
            self.mod_gain = target_mod;
        }
        self.phase = (self.phase + 1.0 / (v[1].max(0.02) * self.rate)).rem_euclid(1.0);
        self.mod_gain as f32
    }

    pub(super) fn reset(&mut self) {
        self.controls.reset();
        self.phase = 0.0;
        self.mod_gain = 1.0;
        self.preroll_remaining = self.preroll_samples;
    }

    pub(super) fn set_rate_with_preroll(&mut self, rate: f64, preroll_samples: usize) {
        self.rate = rate;
        self.smooth_c = 1.0 - (-1.0 / (0.0015 * rate)).exp();
        self.controls.set_rate(rate);
        self.preroll_samples = preroll_samples;
        self.phase = 0.0;
        self.mod_gain = 1.0;
        self.preroll_remaining = preroll_samples;
    }
}
