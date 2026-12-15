//! Stereo-linked gain for simultaneous high-level voices. The FIR's existing
//! delay lets the detector react before a peak reaches the reconstructed mix.
use crate::LATENCY;

#[cfg(test)]
#[path = "../tests/unit/headroom.rs"]
mod tests;

const WINDOW: usize = LATENCY as usize * 2 / 3;
const CEILING: f64 = 0.59;
const SCALE: u64 = 1u64 << 32;
const SCALE_F64: f64 = SCALE as f64;
const UNITY_SUM: u64 = WINDOW as u64 * SCALE;
const INV_UNITY_SUM: f64 = 1.0 / (UNITY_SUM as f64);

pub(crate) struct Headroom {
    gain: f64,
    hold: u32,
    history: [u64; WINDOW],
    cursor: usize,
    sum: u64,
    hold_frames: u32,
    release: f64,
}

impl Headroom {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            gain: 1.0,
            hold: 0,
            history: [SCALE; WINDOW],
            cursor: 0,
            sum: UNITY_SUM,
            hold_frames: (sample_rate * 0.02).round() as u32,
            release: (-1.0 / (sample_rate * 0.08)).exp(),
        }
    }

    pub fn next(&mut self, peak: f32) -> f32 {
        // Never clip the two levels of a pulse independently. Doing that to
        // narrow duties would introduce DC and alter the harmonic balance.
        let target = CEILING / f64::from(peak).max(CEILING);
        if target <= self.gain {
            self.gain = target;
            self.hold = self.hold_frames;
        } else if self.hold > 0 {
            self.hold -= 1;
        } else {
            let next_gain = target + self.release * (self.gain - target);
            self.gain = if (target - next_gain).abs() < 1e-12 {
                target
            } else {
                next_gain
            };
        }
        let fixed = (self.gain.clamp(0.0, 1.0) * SCALE_F64).round() as u64;
        let old = self.history[self.cursor];
        self.sum = (self.sum - old) + fixed;
        self.history[self.cursor] = fixed;
        self.cursor = (self.cursor + 1) % WINDOW;
        (self.sum as f64 * INV_UNITY_SUM) as f32
    }
}
