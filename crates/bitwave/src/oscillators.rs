//! PolyBLEP pulse edges, integrated staircase DAC and clocked binary noise.

#[cfg(test)]
#[path = "../tests/unit/oscillators.rs"]
mod tests;

#[derive(Clone, Copy, Default)]
pub(crate) struct Phase(f64);

impl Phase {
    fn advance(&mut self, step: f64) -> f64 {
        let start = self.0;
        self.0 = (start + step).fract();
        start
    }

    pub fn pulse(&mut self, step: f64, duty: f64) -> f64 {
        let phase = self.advance(step);
        if step * crate::FACTOR as f64 >= 0.5 {
            return 0.0;
        }
        let high = if phase < duty { 1.0 } else { 0.0 };
        let falling = (phase + 1.0 - duty).fract();
        // Remove the duty-dependent DC offset before amplitude modulation.
        let value = 2.0 * (high - duty) + blep(phase, step) - blep(falling, step);
        value * nyquist_fade(step)
    }

    pub fn triangle(&mut self, step: f64) -> f64 {
        let phase = self.advance(step);
        if step * crate::FACTOR as f64 >= 0.5 {
            return 0.0;
        }
        // Average every DAC step traversed by this sample, including wraps.
        let start = (phase + 0.25).fract();
        let area = triangle_integral((start + step).fract()) - triangle_integral(start);
        area * nyquist_fade(step) / (32.0 * 15.0 * step)
    }
}

fn nyquist_fade(step: f64) -> f64 {
    ((0.5 - step * crate::FACTOR as f64) * 10.0).min(1.0)
}

fn blep(phase: f64, step: f64) -> f64 {
    if phase < step {
        -(phase / step - 1.0).powi(2)
    } else if phase > 1.0 - step {
        ((phase - 1.0) / step + 1.0).powi(2)
    } else {
        0.0
    }
}

// A period is [-15, -13, ..., 15, 15, ..., -13, -15]. Its sum is exactly zero.
// The first n codes sum to n * (n - 16) on the rising half.
fn triangle_integral(phase: f64) -> f64 {
    let x = phase.min(1.0 - phase) * 32.0;
    let n = x.floor();
    let area = n * (n - 16.0) + (x - n) * (2.0 * n - 15.0);
    if phase < 0.5 {
        area
    } else {
        -area
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Noise {
    phase: f64,
    bits: u16,
    short: bool,
    dc: f64,
}

// This seed selects a balanced 93-clock cycle in short mode.
const SEED: u16 = 0x32a1;

impl Default for Noise {
    fn default() -> Self {
        Self {
            phase: 0.0,
            bits: SEED,
            short: false,
            dc: 0.0,
        }
    }
}

impl Noise {
    pub fn tick(&mut self, step: f64, short: bool, dc_rate: f64) -> f64 {
        if self.short != short {
            self.short = short;
            self.bits = SEED;
        }
        let value = if self.bits & 1 == 1 { 1.0 } else { -1.0 };
        self.phase += step.min(1.0);
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            let tap = if short { 6 } else { 1 };
            let feedback = (self.bits ^ (self.bits >> tap)) & 1;
            self.bits = (self.bits >> 1) | (feedback << 14);
        }
        self.dc += dc_rate * (value - self.dc);
        value - self.dc
    }
}
