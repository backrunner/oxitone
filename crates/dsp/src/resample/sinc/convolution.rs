//! Apply one kernel to aligned input windows. Each channel retains its own
//! double-precision reduction, including across host block boundaries.

use super::{KernelSpec, SincResampler, SINC_PHASES};

impl SincResampler {
    #[inline]
    pub(super) fn convolve<const N: usize>(
        channels: [&Self; N],
        step: f64,
        m: u64,
        frac: f64,
    ) -> [f32; N] {
        if step == 1.0 && frac == 0.0 {
            return channels.map(|c| c.ring[(m & c.mask) as usize]);
        }
        let spec = channels[0].spec;
        let taps = channels[0].taps_for(step);
        let half = (taps / 2) as u64;
        let missing = half.saturating_sub(m + 1) as usize;
        let start = (m + 1).saturating_sub(half);
        let windows = channels.map(|c| {
            let i = (start & c.mask) as usize;
            &c.ring[i..i + taps - missing]
        });
        if step > 1.0 {
            return decimate(spec, windows, missing, step, frac);
        }
        let pf = frac * SINC_PHASES as f64;
        let p = (pf as usize).min(SINC_PHASES - 1);
        let alpha = pf - p as f64;
        let row_a = &spec.phase_taps[p * taps + missing..(p + 1) * taps];
        let row_b = &spec.phase_taps[(p + 1) * taps + missing..(p + 2) * taps];
        let sum_a = spec.phase_sums[p];
        let sum = sum_a + (spec.phase_sums[p + 1] - sum_a) * alpha;
        dot_dual(windows, row_a, row_b).map(|(a, b)| ((a + (b - a) * alpha) / sum) as f32)
    }
}

/// Rates above unity stretch the kernel so the anti-alias cutoff follows
/// the playback rate. Interpolate each weight once for all channels.
#[inline]
fn decimate<const N: usize>(
    spec: KernelSpec,
    windows: [&[f32]; N],
    missing: usize,
    step: f64,
    frac: f64,
) -> [f32; N] {
    let taps = windows[0].len() + missing;
    let table = spec.table;
    let max_idx = (table.len() - 2) as f64;
    let inv_d = 1.0 / step;
    let step_idx = SINC_PHASES as f64 * inv_d;
    let mut idx =
        ((1.0 - taps as f64 * 0.5 - frac) * inv_d + spec.taps as f64 * 0.5) * SINC_PHASES as f64;
    let mut sum = 0.0;
    let mut weight = || {
        let p = idx;
        idx += step_idx;
        if !(0.0..=max_idx).contains(&p) {
            return 0.0;
        }
        let i = p as usize;
        let f = p - i as f64;
        let a = f64::from(table[i]);
        let w = a + (f64::from(table[i + 1]) - a) * f;
        sum += w;
        w
    };
    // Normalize against the entire kernel, including leading zero padding.
    for _ in 0..missing {
        weight();
    }
    let mut acc = [0.0; N];
    for k in 0..taps - missing {
        let w = weight();
        for (sum, window) in acc.iter_mut().zip(&windows) {
            *sum += w * f64::from(window[k]);
        }
    }
    if sum.abs() > 1e-18 {
        acc.map(|v| (v / sum) as f32)
    } else {
        [0.0; N]
    }
}

/// Accumulate both adjacent phase rows in double precision. Independent lanes
/// bound the dependency chain without changing the order across block sizes.
#[inline(always)]
fn dot_dual<const N: usize>(
    windows: [&[f32]; N],
    taps_a: &[f32],
    taps_b: &[f32],
) -> [(f64, f64); N] {
    debug_assert_eq!(taps_a.len(), taps_b.len());
    debug_assert!(windows.iter().all(|w| w.len() == taps_a.len()));
    let samples = windows.map(|w| w.as_chunks::<4>());
    let (left, left_tail) = taps_a.as_chunks::<4>();
    let (right, right_tail) = taps_b.as_chunks::<4>();
    let mut a = [[0.0_f64; 4]; N];
    let mut b = [[0.0_f64; 4]; N];
    for (i, (row_a, row_b)) in left.iter().zip(right).enumerate() {
        for ch in 0..N {
            let sample = &samples[ch].0[i];
            for lane in 0..4 {
                let x = f64::from(sample[lane]);
                a[ch][lane] += x * f64::from(row_a[lane]);
                b[ch][lane] += x * f64::from(row_b[lane]);
            }
        }
    }
    core::array::from_fn(|ch| {
        let a = a[ch];
        let b = b[ch];
        let mut sum_a = (a[0] + a[1]) + (a[2] + a[3]);
        let mut sum_b = (b[0] + b[1]) + (b[2] + b[3]);
        for ((&sample, &wa), &wb) in samples[ch].1.iter().zip(left_tail).zip(right_tail) {
            let x = f64::from(sample);
            sum_a += x * f64::from(wa);
            sum_b += x * f64::from(wb);
        }
        (sum_a, sum_b)
    })
}
