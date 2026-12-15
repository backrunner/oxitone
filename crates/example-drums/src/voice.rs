//! Fixed one-shot voices; all storage exists before the first audio block.
use std::f64::consts::TAU;

const REF_RATE: f64 = 48_000.0;

#[inline]
fn bandpass_energy(p_lo: f64, p_hi: f64) -> f64 {
    // Exact discrete-time l2 energy `\sum_{n=0}^\infty h[n]^2` of 1-pole HPF (`p_lo`)
    // cascaded into 1-pole LPF (`1 - p_hi`) driven by unit-variance white noise.
    let diff = (p_lo - p_hi).abs().max(1e-9);
    let a = (1.0 - p_lo) / diff;
    let b = (1.0 - p_hi) / diff;
    let scale = p_lo * (1.0 - p_hi);
    let term = (b * b) / (1.0 - p_hi * p_hi).max(1e-12) + (a * a) / (1.0 - p_lo * p_lo).max(1e-12)
        - (2.0 * a * b) / (1.0 - p_lo * p_hi).max(1e-12);
    (scale * scale * term).max(1e-12)
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Voice {
    pub remaining: u64,
    age: u64,
    phase: f64,
    mode_phase: f64,
    envelope: f64,
    falloff: f64,
    sweep: f64,
    sweep_falloff: f64,
    attack_env: f64,
    attack_falloff: f64,
    hat_low: f64,
    hat_high: f64,
    hat_low_coeff: f64,
    hat_high_coeff: f64,
    hat_gain: f64,
    wire_low: f64,
    wire_high: f64,
    wire_low_coeff: f64,
    wire_high_coeff: f64,
    wire_gain: f64,
    carry_sample: f64,
    carry_env: f64,
    carry_step: f64,
    carry_rem: u32,
    last_sample: f64,
}

impl Voice {
    #[inline]
    pub fn is_active(&self) -> bool {
        self.remaining > 0 || self.carry_rem > 0
    }

    #[inline]
    pub fn tail_frames(&self) -> u64 {
        self.remaining.max(u64::from(self.carry_rem))
    }

    pub fn trigger(&mut self, pad: usize, velocity: f32, rate: f64, decay: f64) {
        let carry_sample = if self.is_active() {
            self.last_sample
        } else {
            0.0
        };
        let carry_rem = if carry_sample.abs() > 1e-12 {
            (rate * 0.0015).round().max(1.0) as u32
        } else {
            0
        };
        let carry_step = if carry_rem > 0 {
            1.0 / f64::from(carry_rem)
        } else {
            0.0
        };

        let f_hat_lo = 6_000.0_f64.min(rate * 0.30);
        let f_hat_hi = 19_000.0_f64.min(rate * 0.45);
        let p_hat_lo = (-TAU * f_hat_lo / rate).exp();
        let p_hat_hi = (-TAU * f_hat_hi / rate).exp();
        // Match the 48 kHz first-difference `(w[n] - w[n-1]) * 0.5` energy (`0.5 * Var(w)`).
        let hat_gain = (0.5 / bandpass_energy(p_hat_lo, p_hat_hi)).sqrt().min(4.0);

        let f_wire_lo = 850.0_f64.min(rate * 0.20);
        let f_wire_hi = 7_800.0_f64.min(rate * 0.45);
        let p_wire_lo = (-TAU * f_wire_lo / rate).exp();
        let p_wire_hi = (-TAU * f_wire_hi / rate).exp();
        let ref_wire_energy = bandpass_energy(
            (-TAU * 850.0 / REF_RATE).exp(),
            (-TAU * 7_800.0 / REF_RATE).exp(),
        );
        let wire_gain = (ref_wire_energy / bandpass_energy(p_wire_lo, p_wire_hi))
            .sqrt()
            .min(3.5);

        let duration = [0.7, 0.5, 0.12, 0.65][pad] * decay;
        let time_constant = [0.16, 0.10, 0.025, 0.15][pad] * decay;
        *self = Self {
            remaining: (duration * rate) as u64,
            envelope: f64::from(velocity),
            falloff: (-1.0 / (time_constant * rate)).exp(),
            sweep: 1.0,
            sweep_falloff: (-45.0 / rate).exp(),
            attack_env: 1.0,
            attack_falloff: (-1.0 / (rate * if pad == 0 { 0.003 } else { 0.12 * decay })).exp(),
            hat_low_coeff: 1.0 - p_hat_lo,
            hat_high_coeff: 1.0 - p_hat_hi,
            hat_gain,
            wire_low_coeff: 1.0 - p_wire_lo,
            wire_high_coeff: 1.0 - p_wire_hi,
            wire_gain,
            carry_sample,
            carry_env: if carry_rem > 0 { 1.0 - carry_step } else { 0.0 },
            carry_step,
            carry_rem,
            last_sample: carry_sample,
            ..Self::default()
        };
    }

    pub fn choke(&mut self, rate: f64) {
        // Use the existing five-millisecond end fade even if the hat is still loud.
        self.remaining = self.remaining.min((rate * 0.005) as u64);
    }

    pub fn tick(&mut self, pad: usize, rate: f64, noise: f64, parameters: &[f64; 10]) -> f64 {
        if self.remaining == 0 && self.carry_rem == 0 {
            self.last_sample = 0.0;
            return 0.0;
        }
        let carry = if self.carry_rem > 0 {
            let c = self.carry_sample * self.carry_env;
            self.carry_rem -= 1;
            self.carry_env = (self.carry_env - self.carry_step).max(0.0);
            c
        } else {
            0.0
        };
        if self.remaining == 0 {
            self.last_sample = carry;
            return carry;
        }

        let attack = (self.age as f64 / (rate * 0.001)).min(1.0);
        let fade = (self.remaining as f64 / (rate * 0.005)).min(1.0);
        self.hat_low += self.hat_low_coeff * (noise - self.hat_low);
        self.hat_high += self.hat_high_coeff * ((noise - self.hat_low) - self.hat_high);
        let high_noise = self.hat_high * self.hat_gain;

        let tone = match pad {
            0 => {
                let hz = parameters[0] + self.sweep * parameters[1];
                let tone = self.phase.sin() * 0.95 + high_noise * parameters[2] * self.attack_env;
                self.phase = (self.phase + TAU * hz / rate) % TAU;
                self.sweep *= self.sweep_falloff;
                self.attack_env *= self.attack_falloff;
                tone
            }
            1 => {
                let hz = parameters[3];
                let snap = parameters[4];
                // Two membrane modes decay into the band-limited snare wires.
                self.wire_low += self.wire_low_coeff * (noise - self.wire_low);
                self.wire_high += self.wire_high_coeff * ((noise - self.wire_low) - self.wire_high);
                let body = self.phase.sin() * 0.72 + self.mode_phase.sin() * 0.24;
                self.phase = (self.phase + TAU * hz / rate) % TAU;
                self.mode_phase = (self.mode_phase + TAU * hz * 1.47 / rate) % TAU;
                let tone = body * self.attack_env
                    + (self.wire_high * self.wire_gain) * (0.42 + snap * 1.3);
                self.attack_env *= self.attack_falloff;
                tone
            }
            _ => {
                let hz = (7320.0 - parameters[9] * 1800.).min(rate * 0.32);
                let tone = high_noise * (0.32 + parameters[9] * 0.12)
                    + self.phase.sin() * 0.07
                    + self.mode_phase.sin() * parameters[9] * 0.045;
                self.phase = (self.phase + TAU * hz / rate) % TAU;
                self.mode_phase = (self.mode_phase + TAU * hz * 1.413 / rate) % TAU;
                tone
            }
        };
        let result = tone * self.envelope * attack * fade + carry;
        self.envelope *= self.falloff;
        self.remaining -= 1;
        self.age += 1;
        self.last_sample = result;
        result
    }
}
