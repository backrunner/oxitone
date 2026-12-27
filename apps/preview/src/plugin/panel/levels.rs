//! Output level of the owning channel or bus, taken from the analysis the mixer already shows.
//! It is measured after the complete chain; there is no tap at an individual insert.
use super::window::PluginWindow;
use crate::app::preview::Preview;

/// Bottom of the nameplate ladder.
pub(crate) const FLOOR_DB: f32 = -48.;

pub(crate) struct Levels {
    pub peak: [f32; 2],
    pub hold: [f32; 2],
    /// Recent stereo frames for the miniature trace.
    pub wave: Vec<[f32; 2]>,
    /// Slow average used by needle meters, in dBFS.
    pub needle: f32,
}

impl Default for Levels {
    fn default() -> Self {
        Self {
            peak: [0.; 2],
            hold: [0.; 2],
            wave: Vec::new(),
            needle: FLOOR_DB,
        }
    }
}

impl Levels {
    fn step(&mut self, wave: Option<&[[f32; 2]]>) -> bool {
        let before = (self.peak, self.hold, self.needle);
        let had_trace = !self.wave.is_empty();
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
            self.peak[channel] = settle(self.peak[channel], 0.80);
            self.hold[channel] = settle(self.hold[channel], 0.965);
        }
        let target = decibels(energy.sqrt() as f32).clamp(FLOOR_DB, 6.);
        // About 300 ms to settle at the 33 ms display interval, like a mechanical movement.
        self.needle += (target - self.needle) * 0.24;
        if (self.needle - target).abs() < 0.02 {
            self.needle = target;
        }
        self.wave.clear();
        if let Some(frames) = wave {
            self.wave.extend_from_slice(frames);
        }
        had_trace || wave.is_some() || before != (self.peak, self.hold, self.needle)
    }
}

pub(crate) fn decibels(linear: f32) -> f32 {
    20. * linear.max(1e-6).log10()
}

impl PluginWindow {
    pub(super) fn observe_levels(&mut self, owner: &Preview) -> bool {
        if !self.nameplate() {
            return false;
        }
        let wave = owner
            .playback
            .playing
            .then(|| owner.analysis.get(self.target.owner()))
            .flatten()
            .map(|node| node.wave.as_slice());
        self.levels.step(wave)
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/plugin/panel/levels.rs"]
mod tests;
