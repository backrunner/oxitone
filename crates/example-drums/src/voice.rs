//! Fixed one-shot voices; all storage exists before the first audio block.
use std::f64::consts::TAU;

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
    previous_noise: f64,
    wire_low: f64,
    wire_high: f64,
    wire_low_coeff: f64,
    wire_high_coeff: f64,
}

impl Voice {
    pub fn trigger(&mut self, pad: usize, velocity: f32, rate: f64, decay: f64) {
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
            wire_low_coeff: 1.0 - (-TAU * 850.0 / rate).exp(),
            wire_high_coeff: 1.0 - (-TAU * 7800.0 / rate).exp(),
            ..Self::default()
        };
    }

    pub fn choke(&mut self, rate: f64) {
        // Use the existing five-millisecond end fade even if the hat is still loud.
        self.remaining = self.remaining.min((rate * 0.005) as u64);
    }

    pub fn tick(&mut self, pad: usize, rate: f64, noise: f64, parameters: &[f64; 10]) -> f64 {
        if self.remaining == 0 {
            return 0.0;
        }
        let attack = (self.age as f64 / (rate * 0.001)).min(1.0);
        let fade = (self.remaining as f64 / (rate * 0.005)).min(1.0);
        let high_noise = (noise - self.previous_noise) * 0.5;
        self.previous_noise = noise;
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
                let tone = body * self.attack_env + self.wire_high * (0.42 + snap * 1.3);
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
        let result = tone * self.envelope * attack * fade;
        self.envelope *= self.falloff;
        self.remaining -= 1;
        self.age += 1;
        result
    }
}
