//! One band-limited wavetable cycle: guarded storage, interpolated reads and the
//! half-cycle mean that phase warps need. Built on the control thread; `read` is RT-safe.

use std::sync::OnceLock;

/// Samples weighted by a wide read.
const TAPS: usize = 8;
/// Tabulated positions between two samples. Rounding to the nearest one leaves the error of a
/// bass saw below -90 dB.
const POSITIONS: usize = 512;
/// Guard samples around the cycle, so a wide read never wraps.
const BEFORE: usize = TAPS / 2 - 1;
const AFTER: usize = TAPS / 2;

/// Image energy, relative to the cycle, above which two-point reads are not clean enough.
const MAX_IMAGE_ENERGY: f64 = 1e-9;

type Kernel = [[f32; TAPS]; POSITIONS + 1];

/// Seventh-order Lagrange weights, flat at low harmonics where a cycle holds most of its energy.
fn kernel() -> &'static Kernel {
    static CACHE: OnceLock<Box<Kernel>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut rows = Box::new([[0.; TAPS]; POSITIONS + 1]);
        for (position, row) in rows.iter_mut().enumerate() {
            let x = BEFORE as f64 + position as f64 / POSITIONS as f64;
            for (tap, weight) in row.iter_mut().enumerate() {
                *weight = (0..TAPS)
                    .filter(|&other| other != tap)
                    .map(|other| (x - other as f64) / (tap as f64 - other as f64))
                    .product::<f64>() as f32;
            }
        }
        rows
    })
}

pub(super) struct Cycle {
    samples: Vec<f32>,
    /// Set when harmonics reach far enough into the table that two-point reads leave images.
    wide: Option<&'static Kernel>,
    skew: f32,
}

impl Cycle {
    /// `energies` lists the energy of each harmonic in the cycle, starting at the fundamental.
    pub fn new(cycle: &[f32], energies: impl Iterator<Item = f64>) -> Self {
        let n = cycle.len();
        // Offset by a whole cycle multiple: short cycles can be smaller than the guard.
        let samples = (0..BEFORE + n + AFTER)
            .map(|i| cycle[(i + n * BEFORE - BEFORE) % n])
            .collect();
        Self {
            samples,
            wide: (image_energy(energies, n) > MAX_IMAGE_ENERGY).then(kernel),
            skew: half_cycle_skew(cycle),
        }
    }

    /// The cycle followed by its first sample.
    pub fn samples(&self) -> &[f32] {
        &self.samples[BEFORE..=self.samples.len() - AFTER]
    }

    /// Mean of the first half cycle minus the mean of the whole cycle.
    pub fn skew(&self) -> f32 {
        self.skew
    }

    /// Value between samples `i` and `i + 1` of the cycle.
    #[inline(always)]
    pub fn read(&self, i: usize, frac: f32) -> f32 {
        if let Some(kernel) = self.wide {
            if let Some(window) = self.samples[i..].first_chunk() {
                let position = (frac * POSITIONS as f32 + 0.5) as usize;
                return dot(window, &kernel[position.min(POSITIONS)]);
            }
        }
        let (a, b) = (self.samples[i + BEFORE], self.samples[i + BEFORE + 1]);
        a + (b - a) * frac
    }
}

/// Four fixed lanes keep the summation order identical across scalar and SIMD builds.
#[inline(always)]
fn dot(window: &[f32; TAPS], weights: &[f32; TAPS]) -> f32 {
    let lanes: [f32; TAPS / 2] = core::array::from_fn(|lane| {
        let next = lane + TAPS / 2;
        window[lane] * weights[lane] + window[next] * weights[next]
    });
    (lanes[0] + lanes[1]) + (lanes[2] + lanes[3])
}

/// Two-point reads weight harmonic `h` by `sinc²`, which leaves its strongest image, at
/// `n - h`, `(h / (n - h))²` below the harmonic itself. Returns that energy for the whole cycle.
fn image_energy(energies: impl Iterator<Item = f64>, n: usize) -> f64 {
    let (mut total, mut images) = (0., 0.);
    for (index, energy) in energies.enumerate() {
        let h = (index + 1) as f64;
        total += energy;
        images += energy * (h / (n as f64 - h)).powi(4);
    }
    if total > 0. {
        images / total
    } else {
        0.
    }
}

fn half_cycle_skew(cycle: &[f32]) -> f32 {
    let half = cycle.len() / 2;
    let sum = |part: &[f32]| part.iter().map(|&x| f64::from(x)).sum::<f64>();
    let ends = 0.5 * (f64::from(cycle[half]) - f64::from(cycle[0]));
    let first = (sum(&cycle[..half]) + ends) / half as f64;
    (first - sum(cycle) / cycle.len() as f64) as f32
}
