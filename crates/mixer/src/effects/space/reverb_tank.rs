//! The reverberator behind `oxitone.reverb`: each input channel is smeared by four allpasses and
//! fed into a feedback delay network of eight lines that exchange energy through a Hadamard matrix.
//!
//! - Eight loops of mutually prime length give eight times the resonances of one comb, and the
//!   matrix makes every echo spawn eight more, so the tail turns into noise instead of a flutter.
//! - Each loop length drifts slowly by a fraction of a millisecond, which keeps any single
//!   resonance from ringing on.
//! - The left output reads inside the four lines fed by the left input and the right output reads
//!   the other four, so the first reflections keep the side of their source and a mono source
//!   still leaves two unrelated channels.
//! - Every line loses the same decibels per second, at low frequencies from its gain and at high
//!   frequencies from its one-pole low-pass, so the whole tail has one decay time per frequency.
//!
//! All storage is allocated in `new`; `next` neither allocates nor branches on data.

use std::f64::consts::{PI, TAU};

use oxitone_dsp::ftz::flush_denormal;

const LINES: usize = 8;
/// Loop lengths in milliseconds. Even lines are fed by the left input, odd lines by the right.
const LINE_MS: [f64; LINES] = [31.7, 37.1, 43.3, 49.7, 58.9, 67.3, 79.1, 89.9];
/// Where each line is read for the output, as a share of its length. One tap per line: two taps
/// in one line would repeat the same sound at a fixed distance, which is a comb filter.
const TAP_AT: [f64; LINES] = [0.19, 0.23, 0.31, 0.37, 0.41, 0.47, 0.53, 0.59];
const TAP_SIGN: [f32; LINES] = [1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0];
const INPUT_SIGN: [f32; LINES] = [1.0, 1.0, -1.0, 1.0, 1.0, -1.0, -1.0, -1.0];
/// Allpass lengths in milliseconds for the left and the right input.
const DIFFUSER_MS: [[f64; 4]; 2] = [[4.77, 3.59, 12.73, 9.31], [5.11, 3.89, 11.93, 8.61]];
const DIFFUSION: f32 = 0.625;
/// Drift of each loop length: rate in Hz and depth in milliseconds.
const DRIFT_HZ: [f64; LINES] = [0.31, 0.89, 0.53, 0.43, 0.71, 0.37, 0.97, 0.61];
const DRIFT_MS: f64 = 0.2;
/// `damping` is defined by the loss it adds at this frequency.
pub(super) const DAMPING_HZ: f64 = 4_000.0;
/// Sets the level of the wet signal against the dry input.
const OUTPUT_GAIN: f32 = 0.566;

/// Power-of-two ring buffer read at whole or fractional delays behind the write position.
struct Ring {
    data: Vec<f32>,
    mask: usize,
    position: usize,
}

impl Ring {
    fn new(longest_delay: usize) -> Self {
        let length = (longest_delay + 4).next_power_of_two();
        Self {
            data: vec![0.0; length],
            mask: length - 1,
            position: 0,
        }
    }
    #[inline]
    fn write(&mut self, value: f32) {
        self.data[self.position] = flush_denormal(value);
        self.position = (self.position + 1) & self.mask;
    }
    /// The value written `delay` writes ago; `delay` is at least 1.
    #[inline]
    fn tap(&self, delay: usize) -> f32 {
        self.data[self.position.wrapping_sub(delay) & self.mask]
    }
    /// Third-order Lagrange read. It never amplifies any frequency, so it is safe in a loop.
    #[inline]
    fn read(&self, delay: f64) -> f32 {
        let whole = delay as usize;
        let d = delay - whole as f64;
        let (a, b, c, e) = (d + 1.0, d, d - 1.0, d - 2.0);
        (f64::from(self.tap(whole - 1)) * (-b * c * e / 6.0)
            + f64::from(self.tap(whole)) * (a * c * e / 2.0)
            + f64::from(self.tap(whole + 1)) * (-a * b * e / 2.0)
            + f64::from(self.tap(whole + 2)) * (a * b * c / 6.0)) as f32
    }
    fn clear(&mut self) {
        self.data.fill(0.0);
        self.position = 0;
    }
}

struct Allpass {
    ring: Ring,
    length: usize,
}

impl Allpass {
    #[inline]
    fn next(&mut self, input: f32) -> f32 {
        let delayed = self.ring.tap(self.length);
        let fed = input - delayed * DIFFUSION;
        self.ring.write(fed);
        delayed + fed * DIFFUSION
    }
}

fn next_prime(mut n: usize) -> usize {
    let is_prime = |n: usize| n > 1 && (2..).take_while(|d| d * d <= n).all(|d| n % d != 0);
    while !is_prime(n) {
        n += 1;
    }
    n
}

/// Loss in dB per second that `damping` adds at `DAMPING_HZ`. The curve is the one-pole of
/// coefficient `0.92 * damping` in a 35.3 ms loop at 48 kHz, which the first reverb used.
pub(super) fn damping_loss(damping: f64) -> f64 {
    let a = (damping * 0.92).clamp(0.0, 0.92);
    let w = TAU * DAMPING_HZ / 48_000.0;
    let power = (1.0 - a).powi(2) / (1.0 - 2.0 * a * w.cos() + a * a);
    -10.0 * power.log10() / 0.0353
}

/// Coefficient of `y = (1 - a) x + a y` whose power gain is `power` at angular frequency `w`.
fn one_pole_for(power: f64, w: f64) -> f64 {
    let (a, b) = (1.0 - power, 1.0 - power * w.cos());
    if a < 1e-9 {
        0.0
    } else {
        ((b - (b * b - a * a).max(0.0).sqrt()) / a).clamp(0.0, 0.9995)
    }
}

/// Nominal loop durations and damping coefficients for a display-thread model.
/// Use the same prime lengths and pole design as the tank, without allocating its delay lines.
pub(super) fn damping_lines(rate: f64, damping: f64) -> [(f64, f64); LINES] {
    let w = TAU * DAMPING_HZ.min(rate * 0.4) / rate;
    let loss = damping_loss(damping);
    LINE_MS.map(|ms| {
        let length = next_prime((ms * 0.001 * rate).round().max(2.0) as usize);
        let seconds = length as f64 / rate;
        let pole = one_pole_for(10f64.powf(-loss * seconds / 10.0), w);
        (seconds, pole)
    })
}

pub(super) struct Tank {
    rate: f64,
    diffusers: [[Allpass; 4]; 2],
    lines: [Ring; LINES],
    lengths: [f64; LINES],
    taps: [usize; LINES],
    gains: [f32; LINES],
    damping: [f32; LINES],
    damped: [f32; LINES],
    drift: [[f64; 2]; LINES],
    drift_step: [f64; LINES],
    drift_depth: f64,
}

impl Tank {
    pub fn new(rate: f64) -> Self {
        let frames = |ms: f64| next_prime((ms * 0.001 * rate).round().max(2.0) as usize);
        let depth = DRIFT_MS * 0.001 * rate;
        let lengths = LINE_MS.map(frames);
        let mut tank = Self {
            rate,
            diffusers: DIFFUSER_MS.map(|side| {
                side.map(|ms| Allpass {
                    ring: Ring::new(frames(ms)),
                    length: frames(ms),
                })
            }),
            lines: lengths.map(|length| Ring::new(length + depth.ceil() as usize + 2)),
            lengths: lengths.map(|length| length as f64),
            taps: std::array::from_fn(|line| {
                ((lengths[line] as f64 * TAP_AT[line]) as usize).max(1)
            }),
            gains: [0.0; LINES],
            damping: [0.0; LINES],
            damped: [0.0; LINES],
            drift: [[0.0; 2]; LINES],
            drift_step: DRIFT_HZ.map(|hz| 2.0 * (PI * hz / rate).sin()),
            drift_depth: depth,
        };
        tank.reset();
        tank
    }

    /// Set the time in seconds for low frequencies to fall 60 dB, and the high-frequency loss.
    pub fn set_decay(&mut self, decay_seconds: f64, damping: f64) {
        let loss = damping_loss(damping);
        let w = TAU * DAMPING_HZ.min(self.rate * 0.4) / self.rate;
        for line in 0..LINES {
            let seconds = self.lengths[line] as f64 / self.rate;
            self.gains[line] = 10f64.powf(-3.0 * seconds / decay_seconds) as f32;
            self.damping[line] = one_pole_for(10f64.powf(-loss * seconds / 10.0), w) as f32;
        }
    }

    /// One frame in, one fully wet frame out.
    #[inline]
    pub fn next(&mut self, left: f32, right: f32) -> [f32; 2] {
        let mut input = [left, right];
        for (sample, diffusers) in input.iter_mut().zip(&mut self.diffusers) {
            for allpass in diffusers {
                *sample = allpass.next(*sample);
            }
        }
        let mut loops = [0.0f32; LINES];
        for line in 0..LINES {
            let [sine, cosine] = &mut self.drift[line];
            *sine += self.drift_step[line] * *cosine;
            *cosine -= self.drift_step[line] * *sine;
            let delay = self.lengths[line] + self.drift_depth * *sine;
            let heard = self.lines[line].read(delay);
            let a = self.damping[line];
            self.damped[line] = flush_denormal(heard * (1.0 - a) + self.damped[line] * a);
            loops[line] = self.damped[line] * self.gains[line];
        }
        hadamard(&mut loops);
        let mut output = [0.0f32; 2];
        for line in 0..LINES {
            let side = line % 2;
            self.lines[line].write(input[side] * (0.5 * INPUT_SIGN[line]) + loops[line]);
            output[side] += self.lines[line].tap(self.taps[line]) * TAP_SIGN[line];
        }
        [output[0] * OUTPUT_GAIN, output[1] * OUTPUT_GAIN]
    }

    pub fn reset(&mut self) {
        for allpass in self.diffusers.iter_mut().flatten() {
            allpass.ring.clear();
        }
        for line in &mut self.lines {
            line.clear();
        }
        self.damped = [0.0; LINES];
        // Start every drift at a different phase so the lines never move together.
        self.drift = std::array::from_fn(|line| {
            let phase = TAU * line as f64 / LINES as f64;
            [phase.sin(), phase.cos()]
        });
    }
}

/// Orthonormal 8x8 Hadamard transform in place: every output holds an eighth of every input's power.
#[inline]
fn hadamard(v: &mut [f32; LINES]) {
    let mut span = 1;
    while span < LINES {
        let mut start = 0;
        while start < LINES {
            for i in start..start + span {
                let (a, b) = (v[i], v[i + span]);
                v[i] = a + b;
                v[i + span] = a - b;
            }
            start += span * 2;
        }
        span *= 2;
    }
    let scale = (1.0 / LINES as f32).sqrt();
    for x in v {
        *x *= scale;
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/effects/space/reverb_tank.rs"]
mod tests;
