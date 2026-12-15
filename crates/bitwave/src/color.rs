//! Stereo bus after the chip mixer and before the output gain and decimation.
use crate::controls::LEVELS;

#[cfg(test)]
#[path = "../tests/unit/color.rs"]
mod tests;

#[derive(Default)]
pub(crate) struct Color {
    input: [[f64; 2]; 2],
    low: [f64; 2],
    dc: [f64; 2],
    held: [f64; 2],
    clock: f64,
    remaining: u64,
}

impl Color {
    // Bound the AC coupling tail even for a coarse quantizer holding an asymmetric pulse.
    pub fn tail(&self, rate: f64, active: bool, mix: &[f64; LEVELS]) -> u64 {
        let [.., warmth, _, _, crush, _] = *mix;
        if active && (warmth > 0.0 || crush > 0.0) {
            (0.04 * rate).round() as u64
        } else {
            self.remaining
        }
    }

    pub fn tick(
        &mut self,
        dry: [f64; 2],
        mix: &[f64; LEVELS],
        bits: u32,
        rate: f64,
        active: bool,
    ) -> [f64; 2] {
        let [.., warmth, drive, pole, crush, hz] = *mix;
        let wet = warmth + (1.0 - warmth) * crush;
        if wet == 0.0 || (!active && self.remaining == 0) {
            if self.remaining != 0 {
                *self = Self::default();
            }
            return dry;
        }
        if active {
            self.remaining = self.tail(rate, true, mix);
        } else {
            self.remaining -= 1;
        }

        // Calibrate the soft knee at a typical solo peak, so drive changes the
        // shape without a large gain jump. Filter only the analog path.
        let mut analog = [0.0; 2];
        if warmth > 0.0 {
            // Round the pulse edges *before* driving them (`rate` is the 4x oversampled clock).
            // Physical 13.44 kHz matches `0.28 * 48_000` at 48 kHz and stays rate-invariant up to 192 kHz.
            let pre_hz = 13_440.0_f64.min(rate * 0.45);
            let pre = 1.0 - (-std::f64::consts::TAU * pre_hz / rate).exp();
            let compensation = (1.0 + (drive * 0.18).powi(2)).sqrt();
            for i in 0..2 {
                let mut x = dry[i];
                for state in &mut self.input[i] {
                    x = lowpass(state, x, pre);
                }
                let saturated = x * compensation / (1.0 + (drive * x).powi(2)).sqrt();
                lowpass(&mut self.low[i], saturated, pole);
                analog[i] = self.low[i];
            }
        } else {
            self.input = [[0.0; 2]; 2];
            self.low = [0.0; 2];
        }

        // Both lanes latch on the same edge. Accumulating in Hz keeps the
        // requested average rate even when the period is not an integer.
        if crush > 0.0 {
            if self.clock <= 0.0 {
                self.clock += rate;
                for i in 0..2 {
                    self.held[i] = quantize(dry[i] + (analog[i] - dry[i]) * warmth, bits);
                }
            }
            self.clock -= hz;
        } else {
            self.clock = 0.0;
        }

        let mut result = dry;
        for i in 0..2 {
            // Estimate the bias of the wet component alone. This preserves
            // the original bass and a sample-exact bypass at zero mix.
            let colored = analog[i] * warmth * (1.0 - crush) + self.held[i] * crush;
            self.dc[i] += (std::f64::consts::TAU * 16.0 / rate) * (colored / wet - self.dc[i]);
            if !active {
                self.dc[i] *= self.remaining as f64 / (self.remaining + 1) as f64;
            }
            if self.dc[i].abs() < 1e-24 {
                self.dc[i] = 0.0;
            }
            result[i] = dry[i] * (1.0 - wet) + colored - self.dc[i] * wet;
        }
        if self.remaining == 0 {
            *self = Self::default();
        }
        result
    }
}

fn lowpass(state: &mut f64, x: f64, coefficient: f64) -> f64 {
    *state += coefficient * (x - *state);
    if state.abs() < 1e-24 {
        *state = 0.0;
    }
    *state
}

fn quantize(sample: f64, bits: u32) -> f64 {
    // One unit peak-to-peak spans all codes, with an exact zero for silence.
    let scale = f64::from(1_u32 << bits);
    (sample * scale)
        .round()
        .clamp(-0.5 * scale, 0.5 * scale - 1.0)
        / scale
}
