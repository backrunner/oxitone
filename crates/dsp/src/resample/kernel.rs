//! Windowed-sinc polyphase resampling kernels (64, 256, and 512 taps).
//! Kernels are computed once per quality tier and shared via `OnceLock`.

use std::sync::OnceLock;

use oxitone_core::wire::ResampleQuality;

/// Default base kernel taps (64-tap realtime tier, half-support 32 samples).
pub const SINC_TAPS: usize = 64;
/// Kernel table resolution: entries per input-sample interval.
pub const SINC_PHASES: usize = 512;
/// Default kernel cutoff, cycles per input sample (0.45 = 90% of Nyquist).
pub const CUTOFF: f64 = 0.45;

#[derive(Clone, Copy)]
pub(crate) struct KernelSpec {
    pub taps: usize,
    pub table: &'static [f32],
    /// Phase-major polyphase bank for unity/upsampling (`step <= 1.0`):
    /// row `ph` (`0..=SINC_PHASES`) stores `taps` contiguous weights for
    /// fractional offset `ph / SINC_PHASES`, eliminating stride-512 gathers.
    pub phase_taps: &'static [f32],
    pub phase_sums: &'static [f64],
}

struct CachedKernel {
    table: Vec<f32>,
    phase_taps: Vec<f32>,
    phase_sums: Vec<f64>,
}

static TABLE_64: OnceLock<CachedKernel> = OnceLock::new();
static TABLE_256: OnceLock<CachedKernel> = OnceLock::new();
static TABLE_512: OnceLock<CachedKernel> = OnceLock::new();

fn bessel_i0(x: f64) -> f64 {
    let y = x * x / 4.0;
    let (mut sum, mut term) = (1.0f64, 1.0f64);
    for k in 1..64u32 {
        term *= y / (k * k) as f64;
        sum += term;
        if term < 1e-16 * sum {
            break;
        }
    }
    sum
}

fn sinc(x: f64) -> f64 {
    if x == 0.0 {
        1.0
    } else {
        let px = core::f64::consts::PI * x;
        px.sin() / px
    }
}

fn kaiser(u: f64, beta: f64) -> f64 {
    if u.abs() >= 1.0 {
        0.0
    } else {
        bessel_i0(beta * (1.0 - u * u).sqrt()) / bessel_i0(beta)
    }
}

fn build_table(taps: usize, cutoff: f64, beta: f64) -> Vec<f32> {
    let half = (taps / 2) as f64;
    let len = taps * SINC_PHASES + 1;
    (0..len)
        .map(|i| {
            let t = i as f64 / SINC_PHASES as f64 - half;
            (sinc(2.0 * cutoff * t) * kaiser(t / half, beta)) as f32
        })
        .collect()
}

fn build_kernel(taps: usize, cutoff: f64, beta: f64) -> CachedKernel {
    let table = build_table(taps, cutoff, beta);
    let rows = SINC_PHASES + 1;
    let mut phase_taps = vec![0.0f32; rows * taps];
    let mut phase_sums = vec![0.0f64; rows];
    for ph in 0..rows {
        let row = &mut phase_taps[ph * taps..(ph + 1) * taps];
        let mut sum = 0.0f64;
        for (k, dst) in row.iter_mut().enumerate() {
            let idx = (k + 1) * SINC_PHASES - ph;
            let w = table[idx];
            *dst = w;
            sum += f64::from(w);
        }
        phase_sums[ph] = sum;
    }
    CachedKernel {
        table,
        phase_taps,
        phase_sums,
    }
}

pub(crate) fn kernel_spec(quality: ResampleQuality) -> KernelSpec {
    let (taps, cached) = match quality {
        ResampleQuality::Sinc64 => (64, TABLE_64.get_or_init(|| build_kernel(64, 0.45, 10.0))),
        ResampleQuality::Sinc256 => (
            256,
            TABLE_256.get_or_init(|| build_kernel(256, 0.485, 10.5)),
        ),
        ResampleQuality::Sinc512 => (
            512,
            TABLE_512.get_or_init(|| build_kernel(512, 0.491, 11.0)),
        ),
    };
    KernelSpec {
        taps,
        table: &cached.table,
        phase_taps: &cached.phase_taps,
        phase_sums: &cached.phase_sums,
    }
}

/// Fused 4-way unrolled dual dot product of a contiguous sample window against
/// two adjacent polyphase tap rows. Auto-vectorizes cleanly to 4-wide NEON FMA.
#[inline(always)]
pub(crate) fn dot_dual_f32(window: &[f32], taps_a: &[f32], taps_b: &[f32]) -> (f64, f64) {
    debug_assert_eq!(window.len(), taps_a.len());
    debug_assert_eq!(window.len(), taps_b.len());
    let (mut a0, mut a1, mut a2, mut a3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let (mut b0, mut b1, mut b2, mut b3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let chunks = window.len() / 4;
    for i in 0..chunks {
        let base = i * 4;
        let x0 = window[base];
        let x1 = window[base + 1];
        let x2 = window[base + 2];
        let x3 = window[base + 3];
        a0 += x0 * taps_a[base];
        a1 += x1 * taps_a[base + 1];
        a2 += x2 * taps_a[base + 2];
        a3 += x3 * taps_a[base + 3];
        b0 += x0 * taps_b[base];
        b1 += x1 * taps_b[base + 1];
        b2 += x2 * taps_b[base + 2];
        b3 += x3 * taps_b[base + 3];
    }
    let mut sum_a = f64::from((a0 + a1) + (a2 + a3));
    let mut sum_b = f64::from((b0 + b1) + (b2 + b3));
    for i in (chunks * 4)..window.len() {
        let x = f64::from(window[i]);
        sum_a += x * f64::from(taps_a[i]);
        sum_b += x * f64::from(taps_b[i]);
    }
    (sum_a, sum_b)
}
