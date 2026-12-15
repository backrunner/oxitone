//! Procedural vintage surface textures (Vinyl, Tape Hiss, Tube Hum, Radio Static)
//! with sample-rate-invariant spectral balance, input-envelope following, and spectral tilt.

#[cfg(test)]
#[path = "../tests/unit/texture.rs"]
mod tests;

const SEED_L: u64 = 0xD1B5_4A32_D192_ED03;
const SEED_R: u64 = 0x8CB9_2BA7_2F3D_8DD7;
const REF_RATE: f64 = 48_000.0;
const P0_REF: f64 = 0.99765;
const P1_REF: f64 = 0.96300;
const P2_REF: f64 = 0.57000;
const G0_REF: f64 = 0.0990460;
const G1_REF: f64 = 0.2965164;
const G2_REF: f64 = 1.0526913;
const G3_REF: f64 = 0.1848;

#[inline(always)]
fn flush(x: f64) -> f64 {
    if x.abs() < 1e-24 {
        0.0
    } else {
        x
    }
}

#[derive(Clone, Copy)]
pub(crate) struct TextureParams {
    pub kind: u8,
    pub level: f64,
    pub follow: f64,
    pub tone: f64,
}

#[derive(Clone, Copy)]
struct PinkCoeffs {
    p: [f64; 4],
    g: [f64; 4],
}

impl PinkCoeffs {
    fn for_rate(sample_rate: f64) -> Self {
        let rate = sample_rate.max(8_000.0);
        let inv_ratio = REF_RATE / rate;
        let p0 = P0_REF.powf(inv_ratio);
        let p1 = P1_REF.powf(inv_ratio);
        let p2 = P2_REF.powf(inv_ratio);
        let g0 = G0_REF * ((1.0 - p0 * p0) / (1.0 - P0_REF * P0_REF)).sqrt();
        let g1 = G1_REF * ((1.0 - p1 * p1) / (1.0 - P1_REF * P1_REF)).sqrt();
        let g2 = G2_REF * ((1.0 - p2 * p2) / (1.0 - P2_REF * P2_REF)).sqrt();
        // Above 48 kHz, engage an upper-octave pole at ~24 kHz so 96/192 kHz pink noise
        // retains a true -3 dB/octave slope up to 20 kHz without ultrasonic hiss bloat.
        let (p3, g3) = if rate <= REF_RATE {
            (0.0, G3_REF * (rate / REF_RATE).sqrt())
        } else {
            let p3 = (-std::f64::consts::TAU * 24_000.0 / rate).exp();
            let boost = 1.0 + 0.52 * (1.0 - inv_ratio);
            let g3 = G3_REF * boost * (1.0 - p3) * (rate / REF_RATE).sqrt();
            (p3, g3)
        };
        Self {
            p: [p0, p1, p2, p3],
            g: [g0, g1, g2, g3],
        }
    }
}

#[derive(Clone, Copy)]
struct ChannelNoise {
    rng: u64,
    pink: [f64; 4],
    air_lp: f64,
    rumble_lp: f64,
    crackle_env: f64,
    pop_env: f64,
    static_bp: f64,
    static_lp: f64,
    tilt_lp: f64,
}

impl ChannelNoise {
    const fn new(seed: u64) -> Self {
        Self {
            rng: seed,
            pink: [0.0; 4],
            air_lp: 0.0,
            rumble_lp: 0.0,
            crackle_env: 0.0,
            pop_env: 0.0,
            static_bp: 0.0,
            static_lp: 0.0,
            tilt_lp: 0.0,
        }
    }

    fn reset(&mut self, seed: u64) {
        *self = Self::new(seed);
    }

    #[inline]
    fn next_unit(&mut self) -> f64 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        let r = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
        ((r >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
    }

    #[inline]
    fn next_white(&mut self) -> f64 {
        self.next_unit() * 2.0 - 1.0
    }

    #[inline]
    fn next_pink(&mut self, white: f64, pc: &PinkCoeffs) -> f64 {
        let mut sum = 0.0;
        for k in 0..4 {
            self.pink[k] = flush(pc.p[k] * self.pink[k] + white * pc.g[k]);
            sum += self.pink[k];
        }
        sum * 0.22
    }

    #[inline]
    fn next_air(&mut self, white: f64, air_c: f64, air_drive: f64) -> f64 {
        if air_c >= 1.0 {
            white * air_drive
        } else {
            self.air_lp = flush(self.air_lp + air_c * (white * air_drive - self.air_lp));
            self.air_lp
        }
    }

    #[inline]
    fn static_bandpass_step(&mut self, src: f64, hi_c: f64, lo_c: f64) -> f64 {
        self.static_lp = flush(self.static_lp + hi_c * (src - self.static_lp));
        self.static_bp = flush(self.static_bp + lo_c * (self.static_lp - self.static_bp));
        self.static_lp - self.static_bp
    }
}

#[derive(Clone)]
pub(crate) struct TextureStage {
    ch: [ChannelNoise; 2],
    rate: f64,
    pink_c: PinkCoeffs,
    hum_phase: f64,
    whistle_phase: f64,
    rumble_c: f64,
    rumble_drive: f64,
    air_c: f64,
    air_drive: f64,
    static_drive: f64,
    crackle_decay: f64,
    pop_decay: f64,
    static_hi_c: f64,
    static_lo_c: f64,
    tilt_c: f64,
}

impl Default for TextureStage {
    fn default() -> Self {
        let mut s = Self {
            ch: [ChannelNoise::new(SEED_L), ChannelNoise::new(SEED_R)],
            rate: REF_RATE,
            pink_c: PinkCoeffs::for_rate(REF_RATE),
            hum_phase: 0.0,
            whistle_phase: 0.0,
            rumble_c: 0.005,
            rumble_drive: 1.0,
            air_c: 1.0,
            air_drive: 1.0,
            static_drive: 1.0,
            crackle_decay: 0.96,
            pop_decay: 0.85,
            static_hi_c: 0.35,
            static_lo_c: 0.06,
            tilt_c: 0.18,
        };
        s.prepare(REF_RATE);
        s
    }
}

impl TextureStage {
    pub fn prepare(&mut self, sample_rate: f64) {
        let rate = sample_rate.max(8_000.0);
        self.rate = rate;
        self.pink_c = PinkCoeffs::for_rate(rate);
        let tau = std::f64::consts::TAU;
        self.rumble_c = 1.0 - (-tau * 45.0 / rate).exp();
        let ref_rumble_c = 1.0 - (-tau * 45.0 / REF_RATE).exp();
        // Exact discrete-time variance match for `rumble_lp` across all sample rates (`~sqrt(rate / 48k)`).
        self.rumble_drive =
            ((2.0 - self.rumble_c) / self.rumble_c * (ref_rumble_c / (2.0 - ref_rumble_c))).sqrt();
        if rate <= REF_RATE {
            self.air_c = 1.0;
            self.air_drive = (rate / REF_RATE).sqrt();
        } else {
            self.air_c = 1.0 - (-tau * 22_000.0 / rate).exp();
            self.air_drive = ((2.0 - self.air_c) / self.air_c).sqrt();
        }
        self.static_drive = (rate / REF_RATE).sqrt();
        self.crackle_decay = (-1.0 / (0.0009 * rate)).exp();
        self.pop_decay = (-1.0 / (0.00022 * rate)).exp();
        self.static_hi_c = 1.0 - (-tau * 3400.0 / rate).exp();
        self.static_lo_c = 1.0 - (-tau * 480.0 / rate).exp();
        self.tilt_c = 1.0 - (-tau * 1600.0 / rate).exp();
        self.reset();
    }

    pub fn reset(&mut self) {
        self.ch[0].reset(SEED_L);
        self.ch[1].reset(SEED_R);
        self.hum_phase = 0.0;
        self.whistle_phase = 0.0;
    }

    #[inline]
    pub fn generate(&mut self, input_env: f64, p: &TextureParams) -> [f64; 2] {
        if p.level <= 1e-6 {
            return [0.0; 2];
        }
        let t = ((input_env - 1e-4).max(0.0) * 3.5).clamp(0.0, 1.0);
        let follow_env = t * t * (3.0 - 2.0 * t);
        let env_gain = (1.0 - p.follow) + p.follow * follow_env;
        if env_gain <= 1e-8 {
            return [0.0; 2];
        }
        let amp = p.level * p.level.sqrt() * 0.115 * env_gain;
        let tau = std::f64::consts::TAU;
        let hum_w = tau * self.hum_phase;
        let hum_sig = 0.58 * hum_w.sin()
            + 0.26 * (2.0 * hum_w + 0.4).sin()
            + 0.11 * (3.0 * hum_w).sin()
            + 0.05 * (4.0 * hum_w).sin();
        let whistle_sig = (tau * self.whistle_phase).sin();
        self.hum_phase = (self.hum_phase + 60.0 / self.rate).fract();
        self.whistle_phase = (self.whistle_phase + 1940.0 / self.rate).fract();

        // Scale crackle probabilities inversely with sample rate so density per second stays constant.
        let rate_scale = REF_RATE / self.rate;
        let mut out = [0.0; 2];
        for (idx, c) in self.ch.iter_mut().enumerate() {
            let white = c.next_white();
            let pink = c.next_pink(white, &self.pink_c);
            let air = c.next_air(white, self.air_c, self.air_drive);
            let raw = match p.kind {
                0 => {
                    // Vinyl: low platter rumble + pink groove friction + fine crackle + rare dust pops.
                    c.rumble_lp = flush(
                        c.rumble_lp + self.rumble_c * (white * self.rumble_drive - c.rumble_lp),
                    );
                    let u = c.next_unit();
                    if u < 0.00055 * rate_scale {
                        c.pop_env =
                            (if white >= 0.0 { 1.0 } else { -1.0 }) * (0.6 + 0.8 * c.next_unit());
                    } else if u < 0.0065 * rate_scale {
                        c.crackle_env += white * 0.45;
                    }
                    c.crackle_env = flush(c.crackle_env * self.crackle_decay);
                    c.pop_env = flush(c.pop_env * self.pop_decay);
                    c.rumble_lp * 0.55 + pink * 0.28 + c.crackle_env * 0.95 + c.pop_env * 1.15
                }
                1 => {
                    // Tape Hiss: smooth magnetic bias hiss with airy high-end sheen.
                    pink * 0.72 + air * 0.28
                }
                2 => {
                    // Tube Hum: 60/120/180 Hz heater/PSU hum + warm triode thermal air.
                    let phase_sign = if idx == 0 { 1.0 } else { 0.94 };
                    hum_sig * 0.62 * phase_sign + pink * 0.26 + air * 0.09
                }
                _ => {
                    // Radio Static: band-focused AM atmospheric static + crackle + faint heterodyne whistle.
                    if c.next_unit() < 0.004 * rate_scale {
                        c.crackle_env += white * 0.75;
                    }
                    c.crackle_env = flush(c.crackle_env * self.crackle_decay);
                    let src =
                        white * (0.65 * self.static_drive) + c.crackle_env + whistle_sig * 0.045;
                    c.static_bandpass_step(src, self.static_hi_c, self.static_lo_c)
                }
            };

            c.tilt_lp = flush(c.tilt_lp + self.tilt_c * (raw - c.tilt_lp));
            let high = raw - c.tilt_lp;
            let tilted = raw + p.tone * (0.65 * high - 0.45 * c.tilt_lp);
            out[idx] = tilted * amp;
        }
        out
    }
}
