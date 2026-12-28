//! Stereo K-weighting and loudness windows shared by file and preview meters.
//! Each boundary rounds the absolute 100 ms position to the nearest frame.

use crate::biquad::{BiquadCoeffs, BiquadF64};

/// One channel of ITU-R BS.1770-5 K-weighting (Annex 1, Tables 1–2).
/// Derive both poles at the working rate. The first stage specifies
/// separate high and band gains, the RLB numerator remains [1, -2, 1].
fn k_weighting(sample_rate: u32) -> [BiquadF64; 2] {
    const RLB_HZ: f64 = 38.13547087602444;
    const RLB_Q: f64 = 0.5003270373238773;
    let rate = f64::from(sample_rate.max(8000));
    let g48 = (std::f64::consts::PI * RLB_HZ / 48_000.0).tan();
    let rlb_ref_gain = 1. + g48 / RLB_Q + g48 * g48;
    let section = |hz: f64, q: f64, gains: Option<(f64, f64)>| {
        let g = (std::f64::consts::PI * hz / rate).tan();
        let k = g / q;
        let g2 = g * g;
        let scale = (1. + k + g2).recip();
        let [b0, b1, b2] = match gains {
            Some((high, band)) => [
                (high + g2 + band * k) * scale,
                2. * (g2 - high) * scale,
                (high + g2 - band * k) * scale,
            ],
            None => {
                let g_rlb = if sample_rate == 48_000 {
                    1.0
                } else {
                    rlb_ref_gain * scale
                };
                [g_rlb, -2. * g_rlb, g_rlb]
            }
        };
        BiquadF64::new(BiquadCoeffs {
            b0,
            b1,
            b2,
            a1: 2. * (g2 - 1.) * scale,
            a2: (1. - k + g2) * scale,
        })
    };
    let high = 10f64.powf(3.999843853973347 / 20.);
    let band = high.powf(0.4996667741545416);
    [
        section(1681.974450955533, 0.7071752369554196, Some((high, band))),
        section(RLB_HZ, RLB_Q, None),
    ]
}

struct HopClock {
    rate: u64,
    tenths: u64,
}

impl HopClock {
    fn new(sample_rate: u32) -> Self {
        Self {
            rate: u64::from(sample_rate.max(8000)),
            tenths: 5,
        }
    }

    fn next_frames(&mut self) -> u32 {
        // Carry the remainder so ten hops always consume exactly one second.
        // The initial half-frame rounds ties up, as on the project timeline.
        let total = self.rate + self.tenths;
        self.tenths = total % 10;
        (total / 10) as u32
    }
}

/// One completed 100 ms interval of stereo K-weighted energy.
#[derive(Clone, Copy)]
pub struct LoudnessHop {
    energy: f64,
    frames: u32,
}

/// Allocation-free stereo meter. The caller owns the history and decides
/// when to evaluate the gates. Incomplete hops are never published.
pub struct LoudnessAccumulator {
    filters: [[BiquadF64; 2]; 2],
    clock: HopClock,
    frames: u32,
    remaining: u32,
    sums: [f64; 2],
}

impl LoudnessAccumulator {
    pub fn new(sample_rate: u32) -> Self {
        let mut clock = HopClock::new(sample_rate);
        let frames = clock.next_frames();
        Self {
            filters: std::array::from_fn(|_| k_weighting(sample_rate)),
            clock,
            frames,
            remaining: frames,
            sums: [0.; 2],
        }
    }

    #[inline]
    pub fn add_frame(&mut self, left: f32, right: f32) -> Option<LoudnessHop> {
        // Interleave the independent recurrences. Keep the shelf output
        // in f64 through the RLB stage and squaring, even for hot float PCM.
        let [[shelf_l, rlb_l], [shelf_r, rlb_r]] = &mut self.filters;
        let l = rlb_l.next_f64(shelf_l.next_f64(f64::from(left)));
        let r = rlb_r.next_f64(shelf_r.next_f64(f64::from(right)));
        self.sums[0] += l * l;
        self.sums[1] += r * r;

        self.remaining -= 1;
        if self.remaining != 0 {
            return None;
        }
        let complete = LoudnessHop {
            energy: self.sums[0] + self.sums[1],
            frames: self.frames,
        };
        self.sums = [0.; 2];
        self.frames = self.clock.next_frames();
        self.remaining = self.frames;
        Some(complete)
    }
}

fn mean_square(hops: &[LoudnessHop]) -> f64 {
    let mut energy = 0.;
    let mut frames = 0_u64;
    for hop in hops {
        energy += hop.energy;
        frames += u64::from(hop.frames);
    }
    energy / frames as f64
}

fn lufs(power: f64) -> f64 {
    -0.691 + 10. * power.log10()
}

/// Ungated LUFS of a complete momentary or short-term window.
pub fn window_lufs(hops: &[LoudnessHop]) -> f64 {
    if hops.is_empty() {
        return f64::NEG_INFINITY;
    }
    lufs(mean_square(hops))
}

/// Integrated LUFS over 400 ms windows stepped by 100 ms. Compute
/// both gates in linear energy using the actual length of each window.
pub fn integrated_lufs(hops: &[LoudnessHop]) -> f64 {
    if hops.len() < 4 {
        return f64::NEG_INFINITY;
    }
    let absolute = 10f64.powf((-70. + 0.691) / 10.);
    let mean_above = |threshold: f64| {
        let mut sum = 0.;
        let mut count = 0usize;
        for window in hops.windows(4) {
            let energy = mean_square(window);
            if energy > threshold {
                sum += energy;
                count += 1;
            }
        }
        sum / count.max(1) as f64
    };
    let relative = mean_above(absolute) * 0.1;
    lufs(mean_above(absolute.max(relative)))
}

#[cfg(test)]
#[path = "../../tests/unit/meter/loudness.rs"]
mod tests;
