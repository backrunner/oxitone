//! Pitch drift (stereo Wow & Flutter via 3rd-order Lagrange delay) and magnetic oxide Dropouts.

#[cfg(test)]
#[path = "../tests/unit/drift.rs"]
mod tests;

const DROPOUT_SEED: u64 = 0x517C_C1B7_2722_0A95;

#[derive(Clone, Copy)]
pub(crate) struct DriftParams {
    pub wow: f64,
    pub flutter: f64,
    pub drift_rate: f64,
    pub dropout: f64,
    pub stereo_spread: f64,
}

impl DriftParams {
    #[inline]
    pub fn from_controls(c: &[f64; crate::controls::PARAM_COUNT]) -> Self {
        use crate::controls::*;
        Self {
            wow: c[IDX_WOW],
            flutter: c[IDX_FLUTTER],
            drift_rate: c[IDX_DRIFT_RATE],
            dropout: c[IDX_DROPOUT],
            stereo_spread: c[IDX_WIDTH],
        }
    }
}

#[derive(Clone)]
pub(crate) struct DriftStage {
    ring: Vec<[f64; 2]>,
    mask: usize,
    write_pos: usize,
    center_delay: usize,
    rate: f64,
    wow_phase: f64,
    wander_phase: f64,
    flut_phase_a: f64,
    flut_phase_b: f64,
    rng: u64,
    cooldown: u32,
    event_pos: u32,
    event_len: u32,
    event_depth: f64,
    muffle_lp: [f64; 2],
}

impl Default for DriftStage {
    fn default() -> Self {
        let mut s = Self {
            ring: vec![[0.0; 2]; 1024],
            mask: 1023,
            write_pos: 0,
            center_delay: 240,
            rate: 48_000.0,
            wow_phase: 0.0,
            wander_phase: 0.25,
            flut_phase_a: 0.0,
            flut_phase_b: 0.13,
            rng: DROPOUT_SEED,
            cooldown: 12_000,
            event_pos: 0,
            event_len: 0,
            event_depth: 0.0,
            muffle_lp: [0.0; 2],
        };
        s.prepare(48_000.0);
        s
    }
}

#[inline]
fn next_u64(rng: &mut u64) -> u64 {
    let mut x = *rng;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *rng = x;
    x.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

#[inline]
fn next_unit(rng: &mut u64) -> f64 {
    ((next_u64(rng) >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
}

impl DriftStage {
    pub fn prepare(&mut self, sample_rate: f64) {
        self.rate = sample_rate;
        self.center_delay = (sample_rate * 0.005).round().max(8.0) as usize;
        let needed = (self.center_delay * 2 + 16).next_power_of_two().max(64);
        if self.ring.len() != needed {
            self.ring.resize(needed, [0.0; 2]);
        }
        self.mask = needed - 1;
        self.reset();
    }

    pub fn latency_frames(&self) -> usize {
        self.center_delay
    }

    pub fn reset(&mut self) {
        self.ring.fill([0.0; 2]);
        self.write_pos = 0;
        self.wow_phase = 0.0;
        self.wander_phase = 0.25;
        self.flut_phase_a = 0.0;
        self.flut_phase_b = 0.13;
        self.rng = DROPOUT_SEED;
        self.cooldown = (self.rate * 0.18).round() as u32;
        self.event_pos = 0;
        self.event_len = 0;
        self.event_depth = 0.0;
        self.muffle_lp = [0.0; 2];
    }

    /// Passive 3rd-order Lagrange fractional-delay interpolation in `f64` around
    /// `delay_samples` (`>= 1.0`). At exact integer delays (`d == 0`), returns `s1` bit-identically.
    #[inline]
    fn read_channel(&self, ch: usize, delay_samples: f64) -> f64 {
        let max_d = (self.mask.saturating_sub(4)) as f64;
        let delay = delay_samples.clamp(1.0, max_d);
        let base = delay.floor() as usize;
        let d = delay - base as f64;
        let i0 = (self.write_pos + self.ring.len() - base) & self.mask;
        if d <= 1e-12 {
            return self.ring[i0][ch];
        }
        let s0 = self.ring[(i0 + 1) & self.mask][ch];
        let s1 = self.ring[i0][ch];
        let s2 = self.ring[(i0 + self.mask) & self.mask][ch];
        let s3 = self.ring[(i0 + self.mask - 1) & self.mask][ch];
        let dm1 = d - 1.0;
        let dm2 = d - 2.0;
        let dp1 = d + 1.0;
        let c0 = -d * dm1 * dm2 * (1.0 / 6.0);
        let c1 = dp1 * dm1 * dm2 * 0.5;
        let c2 = -dp1 * d * dm2 * 0.5;
        let c3 = dp1 * d * dm1 * (1.0 / 6.0);
        c0 * s0 + c1 * s1 + c2 * s2 + c3 * s3
    }

    #[inline]
    fn step_dropout(&mut self, amount: f64) -> f64 {
        if amount <= 1e-6 && self.event_len == 0 {
            return 0.0;
        }
        if self.event_len > 0 {
            let progress = f64::from(self.event_pos) / f64::from(self.event_len);
            let bell = 0.5 * (1.0 - (std::f64::consts::TAU * progress).cos());
            self.event_pos += 1;
            if self.event_pos >= self.event_len {
                self.event_len = 0;
                self.event_pos = 0;
                let wait_sec = 0.14 + (1.25 - 0.85 * amount).max(0.08) * next_unit(&mut self.rng);
                self.cooldown = (self.rate * wait_sec).round().max(32.0) as u32;
            }
            return (self.event_depth * bell).clamp(0.0, 0.92);
        }
        if self.cooldown > 0 {
            self.cooldown -= 1;
            return 0.0;
        }
        if amount > 1e-6 {
            let dur_sec = 0.035 + 0.115 * next_unit(&mut self.rng);
            self.event_len = (self.rate * dur_sec).round().max(16.0) as u32;
            self.event_pos = 0;
            self.event_depth = amount * (0.45 + 0.55 * next_unit(&mut self.rng));
        }
        0.0
    }

    #[inline]
    pub fn process(&mut self, frame: [f64; 2], p: &DriftParams) -> [f64; 2] {
        self.ring[self.write_pos] = frame;
        let center = self.center_delay as f64;
        let mut out = if p.wow <= 1e-7 && p.flutter <= 1e-7 {
            [self.read_channel(0, center), self.read_channel(1, center)]
        } else {
            let tau = std::f64::consts::TAU;
            let wow_excursion = p.wow * p.wow.sqrt() * (0.0028 * self.rate);
            let flut_excursion = p.flutter * (0.00042 * self.rate);
            let phase_off = 0.09 * p.stereo_spread.clamp(0.0, 1.0);
            let mut ch_out = [0.0; 2];
            for (ch, slot) in ch_out.iter_mut().enumerate() {
                let off = if ch == 0 { 0.0 } else { phase_off };
                let wow_mod = 0.78 * (tau * (self.wow_phase + off)).sin()
                    + 0.22 * (tau * (self.wander_phase + off * 1.7)).sin();
                let flut_mod = 0.72 * (tau * (self.flut_phase_a + off * 2.3)).sin()
                    + 0.28 * (tau * (self.flut_phase_b - off * 1.9)).sin();
                let delay = center + wow_excursion * wow_mod + flut_excursion * flut_mod;
                *slot = self.read_channel(ch, delay);
            }
            ch_out
        };

        let inv_r = p.drift_rate / self.rate;
        self.wow_phase = (self.wow_phase + 0.43 * inv_r).fract();
        self.wander_phase = (self.wander_phase + 0.17 * inv_r).fract();
        self.flut_phase_a = (self.flut_phase_a + 6.23 * inv_r).fract();
        self.flut_phase_b = (self.flut_phase_b + 11.37 * inv_r).fract();

        let dip = self.step_dropout(p.dropout);
        if dip > 1e-7 {
            // Oxide wear muffles high frequencies earlier and deeper than midband level.
            let cutoff = (18_000.0 * (1.0 - dip).powf(2.2) + 850.0).min(self.rate * 0.44);
            let c = 1.0 - (-std::f64::consts::TAU * cutoff / self.rate).exp();
            let gain = 1.0 - 0.80 * dip;
            for (ch, sample) in out.iter_mut().enumerate() {
                self.muffle_lp[ch] += c * (*sample - self.muffle_lp[ch]);
                let muffled = *sample + (dip * 1.15).min(1.0) * (self.muffle_lp[ch] - *sample);
                *sample = muffled * gain;
            }
        } else {
            self.muffle_lp = out;
        }

        self.write_pos = (self.write_pos + 1) & self.mask;
        out
    }
}
