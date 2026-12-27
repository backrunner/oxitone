//! Fixed-buffer 97-tap Kaiser half-band 2x polyphase oversampler with 48-frame dry alignment.

use std::sync::OnceLock;

#[cfg(test)]
#[path = "../tests/unit/oversample.rs"]
mod tests;

pub(crate) const TAPS: usize = 97;
pub(crate) const LATENCY_2X: usize = (TAPS - 1) / 2;
const ODD_TAPS: usize = LATENCY_2X;
// Match the shared DSP half-band response in this standalone OXP.
const KAISER_BETA: f64 = 7.03;

struct HalfBandTaps {
    center_up: f64,
    center_down: f64,
    odd: [f64; ODD_TAPS],
}

fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..40 {
        term *= (x / (2.0 * k as f64)).powi(2);
        sum += term;
    }
    sum
}

fn taps() -> &'static HalfBandTaps {
    static CACHE: OnceLock<HalfBandTaps> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut full = [0.0f64; TAPS];
        let fc = 0.25;
        let denom = bessel_i0(KAISER_BETA);
        for (i, slot) in full.iter_mut().enumerate() {
            let n = i as isize - LATENCY_2X as isize;
            let sinc = if n == 0 {
                2.0 * fc
            } else if n % 2 == 0 {
                0.0
            } else {
                let nf = n as f64;
                (2.0 * std::f64::consts::PI * fc * nf).sin() / (std::f64::consts::PI * nf)
            };
            let pos = n as f64 / LATENCY_2X as f64;
            let win = bessel_i0(KAISER_BETA * (1.0 - pos * pos).max(0.0).sqrt()) / denom;
            *slot = sinc * win;
        }
        let mut odd = [0.0f64; ODD_TAPS];
        let mut odd_sum = 0.0;
        for j in 0..ODD_TAPS {
            odd[j] = full[2 * j + 1];
            odd_sum += odd[j];
        }
        for h in &mut odd {
            *h *= 0.5 / odd_sum;
        }
        HalfBandTaps {
            center_up: 1.0,
            center_down: 0.5,
            odd,
        }
    })
}

/// Allocation-free single-channel 2x oversampler + 48-frame dry delay line.
#[derive(Clone)]
pub(crate) struct ChannelOversampler {
    taps: &'static HalfBandTaps,
    /// Double-copied circular base-rate history (`2 * ODD_TAPS`) for branch-free contiguous dot products.
    up_ring: [f64; ODD_TAPS * 2],
    up_pos: usize,
    /// Double-copied circular 2x-rate history (`2 * TAPS`) for branch-free contiguous decimation.
    down_ring: [f64; TAPS * 2],
    down_pos: usize,
    /// Exact `LATENCY_2X` (48-frame) dry delay line for phase-coherent wet/dry blending.
    dry_ring: [f64; LATENCY_2X],
    dry_pos: usize,
}

impl Default for ChannelOversampler {
    fn default() -> Self {
        Self::new()
    }
}

impl ChannelOversampler {
    pub fn new() -> Self {
        Self {
            taps: taps(),
            up_ring: [0.0; ODD_TAPS * 2],
            up_pos: 0,
            down_ring: [0.0; TAPS * 2],
            down_pos: 0,
            dry_ring: [0.0; LATENCY_2X],
            dry_pos: 0,
        }
    }

    pub fn reset(&mut self) {
        self.up_ring.fill(0.0);
        self.up_pos = 0;
        self.down_ring.fill(0.0);
        self.down_pos = 0;
        self.dry_ring.fill(0.0);
        self.dry_pos = 0;
    }

    #[inline]
    fn push_down(&mut self, sample: f64) {
        let p = if self.down_pos == 0 {
            TAPS - 1
        } else {
            self.down_pos - 1
        };
        self.down_pos = p;
        self.down_ring[p] = sample;
        self.down_ring[p + TAPS] = sample;
    }

    /// Process one base-rate sample through `shaper` at 2x rate, returning `(delayed_dry, wet)`.
    #[inline]
    pub fn process_sample(&mut self, x: f64, mut shaper: impl FnMut(f64) -> f64) -> (f64, f64) {
        let delayed_dry = self.dry_ring[self.dry_pos];
        self.dry_ring[self.dry_pos] = x;
        self.dry_pos += 1;
        if self.dry_pos == LATENCY_2X {
            self.dry_pos = 0;
        }

        // Write newest base-rate sample at `up_pos` so `up_ring[up_pos .. up_pos + ODD_TAPS]`
        // holds `[x[n], x[n - 1], ..., x[n - 47]]` contiguously without modulo indexing!
        let up_p = if self.up_pos == 0 {
            ODD_TAPS - 1
        } else {
            self.up_pos - 1
        };
        self.up_pos = up_p;
        self.up_ring[up_p] = x;
        self.up_ring[up_p + ODD_TAPS] = x;

        let hist = &self.up_ring[up_p..up_p + ODD_TAPS];
        let even_2x = self.taps.center_up * hist[LATENCY_2X / 2];
        let mut odd_acc = 0.0;
        for (h, &s) in self.taps.odd.iter().zip(hist.iter()) {
            odd_acc += h * s;
        }
        let odd_2x = 2.0 * odd_acc;

        // Chronological 2x order: `even_2x` is w[2n], `odd_2x` is w[2n + 1].
        let w_even = shaper(even_2x);
        self.push_down(w_even);

        // Decimate at index `2n` (when `down_ring[down_pos]` is `w[2n]`):
        // `down_ring[down_pos + k]` equals `w[2n - k]` for `k = 0..97`!
        let win = &self.down_ring[self.down_pos..self.down_pos + TAPS];
        let mut wet = self.taps.center_down * win[LATENCY_2X];
        for (j, &h) in self.taps.odd.iter().enumerate() {
            wet += h * win[2 * j + 1];
        }

        let w_odd = shaper(odd_2x);
        self.push_down(w_odd);

        (delayed_dry, wet)
    }
}
