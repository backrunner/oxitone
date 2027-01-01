//! Phase maps applied before a cycle read: bend, asymmetric and harmonic sync. RT-safe.
use core::f64::consts::TAU;

const BEND: usize = 1;
const ASYMMETRIC: usize = 2;
const SYNC: usize = 3;

/// A corner is rounded over two samples on each side. Past a quarter cycle per sample the
/// rounded spans would wrap onto themselves.
const MAX_CORNER_RATE: f64 = 0.25;

#[inline(always)]
pub(super) fn advance_phase(phase: f64, inc: f64) -> f64 {
    let next = phase + inc;
    if next >= 0.0 && next < 1.0 {
        next
    } else if next >= 1.0 && next < 2.0 {
        next - 1.0
    } else {
        let wrapped = next.rem_euclid(1.0);
        if wrapped == 1. {
            0.
        } else {
            wrapped
        }
    }
}

/// Whether a stage needs the half-cycle skew of the function it reads.
pub(super) fn uses_skew((mode, amount): (usize, f32)) -> bool {
    mode == ASYMMETRIC && amount != 0.
}

/// Skew of a stage's output, given the skew of what it reads. Exact for an inactive stage and
/// for sync, where only odd ratios leave half a cycle unpaired. Bend and asymmetric keep the
/// input skew, which is close at moderate depths.
pub(super) fn output_skew((mode, amount): (usize, f32), skew: f32) -> f32 {
    if mode != SYNC || amount == 0. {
        return skew;
    }
    let (ratio, blend) = sync_ratio(amount.clamp(0., 1.) as f64);
    let unpaired = |ratio: f64| {
        if ratio % 2. == 1. {
            skew / ratio as f32
        } else {
            0.
        }
    };
    unpaired(ratio) + (unpaired(ratio + 1.) - unpaired(ratio)) * blend
}

/// Lower of the two integer ratios and the crossfade towards the next one.
#[inline(always)]
fn sync_ratio(a: f64) -> (f64, f32) {
    (1. + (a * 7.).floor(), (a * 7.).fract() as f32)
}

/// Read through one warp stage. `rate` is the phase advance per sample; `read` receives the
/// mapped phase with its own rate, and `skew` describes the cycle it returns.
#[inline(always)]
pub(super) fn warp(
    u: f64,
    rate: f64,
    (mode, amount): (usize, f32),
    skew: f32,
    read: impl Fn(f64, f64) -> f32,
) -> f32 {
    if mode == 0 || amount == 0. {
        return read(u, rate);
    }
    let a = amount.clamp(0., 1.) as f64;
    match mode {
        BEND => read(advance_phase(u, a * (TAU * u).sin() * 0.15), rate),
        ASYMMETRIC => {
            let pivot = 0.5 - 0.45 * a;
            let (phase, slope) = asymmetric(u, rate, pivot);
            // The first half cycle now lasts `pivot` of the period. Take out the offset that adds.
            read(phase, rate * slope) + (1. - 2. * pivot) as f32 * skew
        }
        // Integer harmonic sync with continuous crossfade: no moving wrap discontinuity.
        SYNC => {
            let (ratio, blend) = sync_ratio(a);
            let first = read((u * ratio).rem_euclid(1.), rate * ratio);
            let next = read((u * (ratio + 1.)).rem_euclid(1.), rate * (ratio + 1.));
            first + (next - first) * blend
        }
        _ => read(u, rate),
    }
}

/// Two straight segments meeting at `pivot` and at the wrap. Both corners are rounded with a
/// four-point BLAMP: a sharp corner in the phase aliases no matter how few harmonics the cycle
/// keeps. Returns the mapped phase and its local slope.
#[inline(always)]
fn asymmetric(u: f64, rate: f64, pivot: f64) -> (f64, f64) {
    let (rise, fall) = (0.5 / pivot, 0.5 / (1. - pivot));
    let (mapped, slope) = if u < pivot {
        (u * rise, rise)
    } else {
        (0.5 + (u - pivot) * fall, fall)
    };
    let rate = rate.abs().min(MAX_CORNER_RATE);
    if rate == 0. {
        return (advance_phase(mapped, 0.), slope);
    }
    let nearest = |distance: f64| distance - distance.round();
    let rounding = corner(nearest(u) / rate) - corner(nearest(u - pivot) / rate);
    (
        advance_phase(mapped, (rise - fall) * rate * rounding),
        slope,
    )
}

/// Integral of a cubic B-spline step minus the sharp ramp, at `samples` from a unit corner.
#[inline(always)]
fn corner(samples: f64) -> f64 {
    let outer = 2. - samples.abs();
    if outer <= 0. {
        return 0.;
    }
    let inner = (1. - samples.abs()).max(0.);
    (outer.powi(5) - 4. * inner.powi(5)) / 120.
}
