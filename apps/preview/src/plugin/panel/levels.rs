//! Output level of the owning channel or bus, taken from the analysis the mixer already shows.
//! It is measured after the complete chain; there is no tap at an individual insert.
use super::window::PluginWindow;
use crate::app::preview::Preview;
use std::time::Instant;

const POINTS: usize = 48;

/// Bottom of the nameplate ladder.
pub(crate) const FLOOR_DB: f32 = -48.;

pub(crate) struct Levels {
    pub peak: [f32; 2],
    pub hold: [f32; 2],
    /// Mid samples displayed in the miniature trace. Peak and average still use every frame.
    pub wave: Option<[f32; POINTS]>,
    observed: Option<Instant>,
    /// Slow average used by needle meters, in dBFS.
    pub needle: f32,
}

impl Default for Levels {
    fn default() -> Self {
        Self {
            peak: [0.; 2],
            hold: [0.; 2],
            wave: None,
            observed: None,
            needle: FLOOR_DB,
        }
    }
}

impl Levels {
    fn observe(&mut self, wave: Option<&[[f32; 2]]>, now: Instant) -> bool {
        // Gestures and animation also notify the workspace. The same analysis
        // frame must never accelerate the meter's release.
        let previous = self.observed.replace(now);
        if previous == Some(now) {
            return false;
        }
        let intervals = previous.map_or(1., |last| {
            now.saturating_duration_since(last).as_secs_f32() / 0.033
        });
        self.step(wave, intervals)
    }

    fn step(&mut self, wave: Option<&[[f32; 2]]>, intervals: f32) -> bool {
        let before = (self.peak, self.hold, self.needle);
        let had_trace = self.wave.is_some();
        let peak_release = 0.80_f32.powf(intervals);
        let hold_release = 0.965_f32.powf(intervals);
        let mut energy = 0_f64;
        for channel in 0..2 {
            let next = wave.map_or(0., |frames| {
                energy += frames
                    .iter()
                    .map(|f| f64::from(f[channel]).powi(2))
                    .sum::<f64>()
                    / (2 * frames.len().max(1)) as f64;
                frames
                    .iter()
                    .fold(0_f32, |max, f| max.max(f[channel].abs()))
            });
            let settle = |old: f32, rate: f32| {
                let value = next.max(old * rate);
                if value < 1e-4 {
                    0.
                } else {
                    value
                }
            };
            self.peak[channel] = settle(self.peak[channel], peak_release);
            self.hold[channel] = settle(self.hold[channel], hold_release);
        }
        let target = decibels(energy.sqrt() as f32).clamp(FLOOR_DB, 6.);
        // About 300 ms to settle at the 33 ms display interval, like a mechanical movement.
        self.needle += (target - self.needle) * (1. - 0.76_f32.powf(intervals));
        if (self.needle - target).abs() < 0.02 {
            self.needle = target;
        }
        self.wave = wave.filter(|frames| frames.len() > 1).map(|frames| {
            std::array::from_fn(|i| {
                let [l, r] = frames[i * (frames.len() - 1) / (POINTS - 1)];
                ((l + r) * 0.5).clamp(-1., 1.)
            })
        });
        had_trace || self.wave.is_some() || before != (self.peak, self.hold, self.needle)
    }
}

pub(crate) fn decibels(linear: f32) -> f32 {
    20. * linear.max(1e-6).log10()
}

impl PluginWindow {
    pub(super) fn has_output_meter(&self) -> bool {
        self.nameplate()
            && (crate::plugin::skin::nameplate::shows_output(self)
                || crate::plugin::plot::view::has_companion(self))
    }

    pub(super) fn observe_levels(&mut self, owner: &Preview) -> bool {
        if !self.has_output_meter() {
            return false;
        }
        let wave = owner
            .playback
            .playing
            .then(|| owner.analysis.get(self.target.owner()))
            .flatten()
            .map(|node| node.wave.as_slice());
        self.levels.observe(wave, owner.analysis_updated)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/panel/levels.rs"]
mod tests;
