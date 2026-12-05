//! Stereo multi-color noise generator core (white, pink, brown, blue, violet, crackle),
//! sample-and-hold density decimation, and constant-power stereo width blending.

use std::f64::consts::FRAC_1_SQRT_2;

use oxitone_dsp::ftz::flush_denormal_f64;

pub const COLOR_WHITE: usize = 0;
pub const COLOR_PINK: usize = 1;
pub const COLOR_BROWN: usize = 2;
pub const COLOR_BLUE: usize = 3;
pub const COLOR_VIOLET: usize = 4;
pub const COLOR_CRACKLE: usize = 5;

#[derive(Clone, Copy)]
struct Prng32 {
    state: u32,
}

impl Prng32 {
    fn from_seed(raw: u32) -> Self {
        let mut z = raw.wrapping_add(0x9E37_79B9);
        z = (z ^ (z >> 16)).wrapping_mul(0x85EB_CA6B);
        z = (z ^ (z >> 13)).wrapping_mul(0xC2B2_AE35);
        let state = z ^ (z >> 16);
        Self {
            state: if state == 0 { 0x6D2B_79F5 } else { state },
        }
    }

    #[inline]
    fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }

    /// Uniform random value in `[0.0, 1.0)`.
    #[inline]
    fn next_unit01(&mut self) -> f64 {
        f64::from(self.next_u32() >> 8) * (1.0 / 16_777_216.0)
    }

    /// Uniform bipolar value in `[-1.0, 1.0)`.
    #[inline]
    fn next_bipolar(&mut self) -> f64 {
        self.next_unit01() * 2.0 - 1.0
    }
}

#[derive(Clone, Copy)]
struct ChannelColorState {
    rng: Prng32,
    b0: f64,
    b1: f64,
    b2: f64,
    b3: f64,
    b4: f64,
    b5: f64,
    b6: f64,
    brown: f64,
    prev_pink: f64,
    prev_white: f64,
    held: f64,
    hold_acc: f64,
}

impl ChannelColorState {
    fn new(seed: u32) -> Self {
        Self {
            rng: Prng32::from_seed(seed),
            b0: 0.0,
            b1: 0.0,
            b2: 0.0,
            b3: 0.0,
            b4: 0.0,
            b5: 0.0,
            b6: 0.0,
            brown: 0.0,
            prev_pink: 0.0,
            prev_white: 0.0,
            held: 0.0,
            hold_acc: 1.0,
        }
    }

    fn reset(&mut self, seed: u32) {
        *self = Self::new(seed);
    }

    #[inline]
    fn step_pink(&mut self, w: f64, chunk: &NoiseChunkParams) -> f64 {
        self.b0 = flush_denormal_f64(chunk.pink_poles[0] * self.b0 + w * chunk.pink_gains[0]);
        self.b1 = flush_denormal_f64(chunk.pink_poles[1] * self.b1 + w * chunk.pink_gains[1]);
        self.b2 = flush_denormal_f64(chunk.pink_poles[2] * self.b2 + w * chunk.pink_gains[2]);
        self.b3 = flush_denormal_f64(chunk.pink_poles[3] * self.b3 + w * chunk.pink_gains[3]);
        self.b4 = flush_denormal_f64(chunk.pink_poles[4] * self.b4 + w * chunk.pink_gains[4]);
        self.b5 = flush_denormal_f64(chunk.pink_b5_pole * self.b5 + w * chunk.pink_b5_gain);
        let pink = (self.b0
            + self.b1
            + self.b2
            + self.b3
            + self.b4
            + self.b5
            + self.b6
            + w * chunk.pink_direct)
            * 0.11;
        self.b6 = flush_denormal_f64(w * chunk.pink_b6_gain);
        pink
    }

    #[inline]
    fn next_colored(&mut self, color: usize, chunk: &NoiseChunkParams) -> f64 {
        if color == COLOR_CRACKLE {
            return if self.rng.next_unit01() < chunk.crackle_prob {
                self.rng.next_bipolar()
            } else {
                0.0
            };
        }
        let w = self.rng.next_bipolar();
        match color {
            COLOR_WHITE => w,
            COLOR_PINK => (self.step_pink(w, chunk) * 1.15).clamp(-1.0, 1.0),
            COLOR_BROWN => {
                self.brown =
                    flush_denormal_f64(self.brown * chunk.brown_pole + w * chunk.brown_gain);
                (self.brown * 0.95).clamp(-1.0, 1.0)
            }
            COLOR_BLUE => {
                let pink = self.step_pink(w, chunk);
                let diff = (pink - self.prev_pink) * 2.6 * chunk.diff_scale;
                self.prev_pink = pink;
                diff.clamp(-1.0, 1.0)
            }
            COLOR_VIOLET => {
                let diff = (w - self.prev_white) * 0.5 * chunk.diff_scale;
                self.prev_white = w;
                diff.clamp(-1.0, 1.0)
            }
            _ => w,
        }
    }

    #[inline]
    fn next_sample(&mut self, color: usize, chunk: &NoiseChunkParams) -> f64 {
        if color == COLOR_CRACKLE || chunk.step_rate >= 1.0 {
            self.held = self.next_colored(color, chunk);
            return self.held;
        }
        self.hold_acc += chunk.step_rate;
        if self.hold_acc >= 1.0 {
            self.hold_acc -= 1.0;
            self.held = self.next_colored(color, chunk);
        }
        self.held
    }
}

/// Independent L/R noise generator with constant-power mono-to-stereo width crossfade.
#[derive(Clone, Copy)]
pub struct StereoNoiseCore {
    left: ChannelColorState,
    right: ChannelColorState,
}

impl StereoNoiseCore {
    pub fn new(seed: u32, voice_salt: u32) -> Self {
        let l_seed = seed ^ 0xA5A5_1357 ^ voice_salt;
        let r_seed = seed ^ 0x5A5A_8765 ^ voice_salt.rotate_left(13);
        Self {
            left: ChannelColorState::new(l_seed),
            right: ChannelColorState::new(r_seed),
        }
    }

    pub fn reseed(&mut self, seed: u32, voice_salt: u32) {
        let l_seed = seed ^ 0xA5A5_1357 ^ voice_salt;
        let r_seed = seed ^ 0x5A5A_8765 ^ voice_salt.rotate_left(13);
        self.left.reset(l_seed);
        self.right.reset(r_seed);
    }

    #[inline]
    pub fn next_pair(&mut self, color: usize, chunk: &NoiseChunkParams) -> (f64, f64) {
        let raw_l = self.left.next_sample(color, chunk);
        let raw_r = self.right.next_sample(color, chunk);
        let mid = (raw_l + raw_r) * FRAC_1_SQRT_2;
        let side = (raw_l - raw_r) * FRAC_1_SQRT_2;
        (
            (mid + chunk.width * side) * chunk.norm,
            (mid - chunk.width * side) * chunk.norm,
        )
    }
}

#[derive(Clone, Copy)]
pub(crate) struct NoiseChunkParams {
    pub step_rate: f64,
    pub width: f64,
    pub norm: f64,
    pub crackle_prob: f64,
    pub brown_pole: f64,
    pub brown_gain: f64,
    pub diff_scale: f64,
    pub pink_poles: [f64; 5],
    pub pink_gains: [f64; 5],
    pub pink_b5_pole: f64,
    pub pink_b5_gain: f64,
    pub pink_direct: f64,
    pub pink_b6_gain: f64,
}

impl NoiseChunkParams {
    pub fn new(color: usize, density: f64, width: f64, sample_rate: f64) -> Self {
        let sr = sample_rate.max(8_000.0);
        let d = density.clamp(0.0, 1.0);
        let step_rate = if color == COLOR_CRACKLE || d >= 1.0 {
            1.0
        } else {
            (180.0 / sr).powf(1.0 - d)
        };
        let w = width.clamp(0.0, 1.0);
        let norm = 1.0 / (1.0 + w * w).sqrt();
        let ratio = 48_000.0 / sr;
        let crackle_prob = ((0.0004 + d * d * 0.06) * ratio).clamp(0.0, 0.99);
        let brown_pole = 0.992_f64.powf(ratio);
        let brown_gain = 0.08 * ratio.sqrt();
        let diff_scale = (sr / 48_000.0).sqrt();
        let base_poles: [f64; 5] = [0.99886, 0.99332, 0.96900, 0.86650, 0.55000];
        let base_gains: [f64; 5] = [0.0555179, 0.0750759, 0.1538520, 0.3104856, 0.5329522];
        let (pink_poles, pink_gains, pink_b5_pole, pink_b5_gain, pink_direct, pink_b6_gain) =
            if (sr - 48_000.0).abs() < 1.0 {
                (
                    base_poles, base_gains, -0.7616, -0.0168980, 0.5362, 0.115926,
                )
            } else {
                let g = ratio.sqrt();
                (
                    base_poles.map(|p| p.powf(ratio)),
                    base_gains.map(|k| k * g),
                    0.0,
                    0.0,
                    0.5362 * g,
                    0.115926 * g,
                )
            };
        Self {
            step_rate,
            width: w,
            norm,
            crackle_prob,
            brown_pole,
            brown_gain,
            diff_scale,
            pink_poles,
            pink_gains,
            pink_b5_pole,
            pink_b5_gain,
            pink_direct,
            pink_b6_gain,
        }
    }
}

/// Ideal spectral tilt in dB relative to 1 kHz for control-thread/UI spectrum visualization.
pub fn color_tilt_db(color: usize, freq_hz: f64) -> f64 {
    let oct = (freq_hz.max(10.0) / 1000.0).log2();
    match color {
        COLOR_WHITE | COLOR_CRACKLE => 0.0,
        COLOR_PINK => -3.0103 * oct,
        COLOR_BROWN => -6.0206 * oct,
        COLOR_BLUE => 3.0103 * oct,
        COLOR_VIOLET => 6.0206 * oct,
        _ => 0.0,
    }
}
