//! Digital sampler & DAC coloration: clock decimation, clock jitter, and three quantizer curves
//! with first-order Antiderivative Anti-Aliasing (ADAA1) on the overdriven wavefolder.

#[cfg(test)]
#[path = "../tests/unit/digital.rs"]
mod tests;

const INITIAL_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
const FOLD_DRIVE: f64 = 1.45;
const ADAA_EPS: f64 = 1e-6;

#[derive(Clone, Copy)]
pub(crate) struct DigitalParams {
    pub mode: u8,
    pub bits: f64,
    pub rate_hz: f64,
    pub jitter: f64,
    pub mix: f64,
}

impl DigitalParams {
    #[inline]
    pub fn from_controls(c: &[f64; crate::controls::PARAM_COUNT]) -> Self {
        use crate::controls::*;
        Self {
            mode: c[IDX_DIGITAL_MODE] as u8,
            bits: c[IDX_BITS],
            rate_hz: c[IDX_RATE_HZ],
            jitter: c[IDX_JITTER],
            mix: c[IDX_DIGITAL_MIX],
        }
    }
}

#[derive(Clone)]
pub(crate) struct DigitalStage {
    hold: [f64; 2],
    hold_folded: [f64; 2],
    prev_u: [f64; 2],
    prev_f: [f64; 2],
    adaa_primed: bool,
    has_latch: bool,
    phase: f64,
    step_scale: f64,
    rng: u64,
}

impl Default for DigitalStage {
    fn default() -> Self {
        Self {
            hold: [0.0; 2],
            hold_folded: [0.0; 2],
            prev_u: [0.0; 2],
            prev_f: [-0.5; 2],
            adaa_primed: false,
            has_latch: false,
            phase: 1.0,
            step_scale: 1.0,
            rng: INITIAL_SEED,
        }
    }
}

#[inline]
fn next_bipolar(rng: &mut u64) -> f64 {
    let mut x = *rng;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *rng = x;
    ((x >> 11) as f64) * (2.0 / ((1u64 << 53) as f64)) - 1.0
}

#[inline]
fn wavefold(x: f64) -> f64 {
    let p = (x + 1.0).rem_euclid(4.0);
    if p <= 2.0 {
        p - 1.0
    } else {
        3.0 - p
    }
}

/// Smooth periodic piecewise-quadratic antiderivative `F(u) = \int wavefold(t) dt`
/// (`F' = wavefold`, period 4, continuous across folds and period wraps).
#[inline]
fn wavefold_antideriv(u: f64) -> f64 {
    let p = (u + 1.0).rem_euclid(4.0);
    if p <= 2.0 {
        let d = p - 1.0;
        0.5 * d * d - 0.5
    } else {
        let d = 3.0 - p;
        0.5 - 0.5 * d * d
    }
}

#[inline]
fn quantize_at_bits(x: f64, folded: f64, mode: u8, int_bits: f64) -> f64 {
    let levels = 2.0_f64.powf((int_bits - 1.0).clamp(1.0, 23.0));
    match mode {
        0 => {
            // Vintage companded R-2R sampler DAC (mu-law style transient preservation + tail grit).
            const MU: f64 = 3.0;
            const LN_1P_MU: f64 = 1.386_294_361_119_890_6;
            let clamped = x.clamp(-1.25, 1.25);
            let comp = clamped.signum() * (1.0 + MU * clamped.abs()).ln() / LN_1P_MU;
            let q = (comp * levels).round() / levels;
            q.signum() * ((q.abs() * LN_1P_MU).exp() - 1.0) / MU
        }
        1 => {
            // Raw uniform mid-tread quantizer.
            ((x.clamp(-1.0, 1.0) * levels).round() / levels).clamp(-1.0, 1.0)
        }
        _ => {
            // Overdriven ADAA1 wavefolder into uniform bit quantizer.
            ((folded * levels).round() / levels).clamp(-1.0, 1.0)
        }
    }
}

#[inline]
fn quantize_smooth(x: f64, folded: f64, mode: u8, bits: f64) -> f64 {
    let b = bits.clamp(2.0, 24.0);
    if b >= 23.999 && mode != 2 {
        return x;
    }
    let lo = b.floor();
    let frac = b - lo;
    let q0 = quantize_at_bits(x, folded, mode, lo);
    if frac <= 1e-6 || lo >= 24.0 {
        q0
    } else {
        let q1 = quantize_at_bits(x, folded, mode, (lo + 1.0).min(24.0));
        q0 + frac * (q1 - q0)
    }
}

impl DigitalStage {
    pub fn reset(&mut self) {
        self.hold = [0.0; 2];
        self.hold_folded = [0.0; 2];
        self.prev_u = [0.0; 2];
        self.prev_f = [-0.5; 2];
        self.adaa_primed = false;
        self.has_latch = false;
        self.phase = 1.0;
        self.step_scale = 1.0;
        self.rng = INITIAL_SEED;
    }

    #[inline]
    fn fold_frame(&mut self, frame: [f64; 2]) -> [f64; 2] {
        let u = [frame[0] * FOLD_DRIVE, frame[1] * FOLD_DRIVE];
        if !self.adaa_primed {
            self.adaa_primed = true;
            self.prev_u = u;
            self.prev_f = [wavefold_antideriv(u[0]), wavefold_antideriv(u[1])];
            return [wavefold(u[0]), wavefold(u[1])];
        }
        std::array::from_fn(|ch| {
            let u_n = u[ch];
            let f_n = wavefold_antideriv(u_n);
            let du = u_n - self.prev_u[ch];
            let y = if du.abs() > ADAA_EPS {
                (f_n - self.prev_f[ch]) / du
            } else {
                wavefold(0.5 * (u_n + self.prev_u[ch]))
            };
            self.prev_u[ch] = u_n;
            self.prev_f[ch] = f_n;
            y.clamp(-1.0, 1.0)
        })
    }

    #[inline]
    pub fn process(&mut self, frame: [f64; 2], sample_rate: f64, p: &DigitalParams) -> [f64; 2] {
        if p.mix <= 1e-7 {
            self.adaa_primed = false;
            return frame;
        }
        let folded = self.fold_frame(frame);
        let base_step = (p.rate_hz / sample_rate).clamp(0.002, 1.0);
        if base_step >= 0.9999 && p.jitter <= 1e-6 {
            self.hold = frame;
            self.hold_folded = folded;
            self.has_latch = true;
        } else {
            self.phase += (base_step * self.step_scale).clamp(0.001, 1.0);
            if !self.has_latch || self.phase >= 1.0 {
                self.phase -= self.phase.floor();
                self.hold = frame;
                self.hold_folded = folded;
                self.has_latch = true;
                self.step_scale = if p.jitter > 1e-6 {
                    let r = next_bipolar(&mut self.rng);
                    (1.0 + p.jitter * 0.48 * r).clamp(0.35, 1.85)
                } else {
                    1.0
                };
            }
        }
        let crushed = [
            quantize_smooth(self.hold[0], self.hold_folded[0], p.mode, p.bits),
            quantize_smooth(self.hold[1], self.hold_folded[1], p.mode, p.bits),
        ];
        [
            frame[0] + p.mix * (crushed[0] - frame[0]),
            frame[1] + p.mix * (crushed[1] - frame[1]),
        ]
    }
}
