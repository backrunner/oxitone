//! Shared periodic LFO ducking envelope for dynamics effects (`compressor`, `limiter`).
//! Free-running mode integrates `rateSeconds`; beat-locked mode derives phase directly
//! from transport beats supplied per block by the host.

use crate::effects::controls::{Control as C, Controls};
use oxitone_graph::ParameterEvent;
use std::f64::consts::TAU;

pub(crate) const LFO_CONTROLS: [C; 5] = [
    C::beats("rateBeats", "Rate (beats)", 0.0625, 16., 1.),
    C::seconds("rateSeconds", "Rate (seconds)", 0.02, 10., 0.5),
    C::linear("lfoDepth", "LFO Depth", 0., 1., 0.),
    C::choice("lfoShape", "LFO Shape", 3., 0.),
    C::linear("lfoPhase", "LFO Phase", 0., 1., 0.),
];

#[derive(Debug, Clone, Copy)]
struct BeatLock {
    beat_start: f64,
    beat_per_step: f64,
    rate_beats: f64,
    step: usize,
}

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

pub(crate) struct LfoDucker {
    rate: f64,
    controls: Controls<5>,
    phase: f64,
    mod_gain: f64,
    smooth_c: f64,
    preroll_samples: usize,
    preroll_remaining: usize,
    beat_lock: Option<BeatLock>,
}

impl LfoDucker {
    pub(crate) fn new(rate: f64) -> Self {
        Self::with_preroll(rate, 0)
    }

    pub(crate) fn with_preroll(rate: f64, preroll_samples: usize) -> Self {
        Self {
            rate,
            controls: Controls::new(&LFO_CONTROLS, rate),
            phase: 0.0,
            mod_gain: 1.0,
            smooth_c: 1.0 - (-1.0 / (0.0015 * rate)).exp(),
            preroll_samples,
            preroll_remaining: preroll_samples,
            beat_lock: None,
        }
    }

    pub(crate) fn snap_map(&mut self, params: &std::collections::BTreeMap<String, f64>) {
        self.controls.snap_map(params);
    }

    pub(crate) fn events(&mut self, events: &[ParameterEvent<'_>]) {
        self.controls.events(events);
    }

    pub(crate) fn set_block_beat(&mut self, beats: Option<(f64, f64, f64)>, total_steps: usize) {
        self.beat_lock = beats.and_then(|(beat_start, beat_end, rate_beats)| {
            (rate_beats > 0.0 && total_steps > 0).then_some(BeatLock {
                beat_start,
                beat_per_step: (beat_end - beat_start) / total_steps as f64,
                rate_beats,
                step: 0,
            })
        });
    }

    /// Fast-path check when LFO ducking is inactive (`lfoDepth == 0`, settled,
    /// `mod_gain == 1.0`, no preroll remaining). Advances phase by `steps` in
    /// O(1) so callers can skip per-sample modulation completely.
    #[inline]
    pub(crate) fn try_skip_idle(&mut self, steps: usize) -> bool {
        if !self.controls.is_settled()
            || self.controls.current()[2] != 0.0
            || self.mod_gain != 1.0
            || self.preroll_remaining != 0
        {
            return false;
        }
        if let Some(lock) = &mut self.beat_lock {
            if steps > 0 {
                let last_step = lock.step + steps - 1;
                let step_beat = lock.beat_start + last_step as f64 * lock.beat_per_step;
                self.phase = (step_beat / lock.rate_beats).rem_euclid(1.0);
                lock.step += steps;
            }
        } else {
            let rate_s = self.controls.current()[1].max(0.02);
            self.phase = (self.phase + steps as f64 / (rate_s * self.rate)).rem_euclid(1.0);
        }
        true
    }

    #[inline]
    pub(crate) fn next(&mut self) -> f32 {
        let v = self.controls.next();
        if let Some(lock) = &mut self.beat_lock {
            let step_beat = lock.beat_start + lock.step as f64 * lock.beat_per_step;
            self.phase = (step_beat / lock.rate_beats).rem_euclid(1.0);
            lock.step += 1;
        }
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
        if self.beat_lock.is_none() {
            self.phase = (self.phase + 1.0 / (v[1].max(0.02) * self.rate)).rem_euclid(1.0);
        }
        self.mod_gain as f32
    }

    pub(crate) fn reset(&mut self) {
        self.controls.reset();
        self.phase = 0.0;
        self.mod_gain = 1.0;
        self.preroll_remaining = self.preroll_samples;
        self.beat_lock = None;
    }

    pub(crate) fn set_rate_with_preroll(&mut self, rate: f64, preroll_samples: usize) {
        self.rate = rate;
        self.smooth_c = 1.0 - (-1.0 / (0.0015 * rate)).exp();
        self.controls.set_rate(rate);
        self.preroll_samples = preroll_samples;
        self.phase = 0.0;
        self.mod_gain = 1.0;
        self.preroll_remaining = preroll_samples;
        self.beat_lock = None;
    }
}
