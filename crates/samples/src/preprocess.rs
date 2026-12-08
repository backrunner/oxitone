//! Deterministic sample-preparation preprocessors: exact f64 DC removal and
//! cubic Hermite flat-top declipping. Control thread only (`oxitone-samples`).

/// Minimum consecutive clipped samples of the same polarity to trigger declipping.
const MIN_CLIP_RUN: usize = 3;
/// Absolute sample threshold treated as digital full-scale clipping.
const CLIP_THRESHOLD: f32 = 0.999;
/// Maximum reconstructed peak relative to full scale (guards against runaway
/// splines on extreme flat-tops).
const MAX_RESTORED_PEAK: f64 = 1.6;
/// Safety peak ceiling when `declip` restores peaks above 0 dBFS without an
/// explicit `normalize` step.
const DECLIP_AUTO_CEILING: f64 = 0.98;

/// Subtract the exact f64 per-channel mean so steady-state DC offset becomes 0.
pub(crate) fn apply_remove_dc(planes: &mut [Vec<f32>]) {
    for plane in planes.iter_mut() {
        if plane.is_empty() {
            continue;
        }
        let sum: f64 = plane.iter().map(|&s| f64::from(s)).sum();
        let mean = sum / plane.len() as f64;
        if mean.abs() < 1e-9 {
            continue;
        }
        for sample in plane.iter_mut() {
            *sample = (f64::from(*sample) - mean) as f32;
        }
    }
}

/// Reconstruct flat-top hard-clipped runs (`>= MIN_CLIP_RUN` consecutive
/// samples at `|x| >= CLIP_THRESHOLD` of identical polarity) using bounded
/// cubic Hermite interpolation across the clipped span. Returns `true` if any
/// run was modified.
pub(crate) fn apply_declip(planes: &mut [Vec<f32>], has_explicit_normalize: bool) -> bool {
    let mut modified = false;
    for plane in planes.iter_mut() {
        if declip_plane(plane) {
            modified = true;
        }
    }
    if modified && !has_explicit_normalize {
        let peak = planes
            .iter()
            .flat_map(|p| p.iter())
            .fold(0.0f32, |a, &b| a.max(b.abs()));
        if f64::from(peak) > 1.0 {
            let scale = (DECLIP_AUTO_CEILING / f64::from(peak)) as f32;
            for plane in planes.iter_mut() {
                for sample in plane.iter_mut() {
                    *sample *= scale;
                }
            }
        }
    }
    modified
}

fn declip_plane(plane: &mut [f32]) -> bool {
    let len = plane.len();
    if len < MIN_CLIP_RUN + 4 {
        return false;
    }
    let mut modified = false;
    let mut i = 0usize;
    while i < len {
        if plane[i].abs() < CLIP_THRESHOLD {
            i += 1;
            continue;
        }
        let sign = plane[i].signum();
        let lo = i;
        while i < len && plane[i].abs() >= CLIP_THRESHOLD && plane[i].signum() == sign {
            i += 1;
        }
        let hi = i - 1;
        let run_len = hi - lo + 1;
        if run_len < MIN_CLIP_RUN || lo < 2 || hi + 2 >= len {
            continue;
        }
        let s = f64::from(sign);
        let y0 = f64::from(plane[lo - 1]);
        let y1 = f64::from(plane[hi + 1]);
        // Local finite-difference slopes entering and exiting the clipped flat-top.
        let mut m0 = y0 - f64::from(plane[lo - 2]);
        let mut m1 = f64::from(plane[hi + 2]) - y1;
        // Enforce outward-arching slopes matching the clipped polarity.
        if s > 0.0 {
            m0 = m0.max(0.0);
            m1 = m1.min(0.0);
        } else {
            m0 = m0.min(0.0);
            m1 = m1.max(0.0);
        }
        let span = (hi - lo + 2) as f64;
        // Cap slopes so the Hermite arch cannot overshoot past MAX_RESTORED_PEAK.
        let headroom = (MAX_RESTORED_PEAK - y0.abs().max(y1.abs())).max(0.05);
        let max_slope = (4.0 * headroom) / span;
        m0 = m0.clamp(-max_slope, max_slope);
        m1 = m1.clamp(-max_slope, max_slope);

        for (offset, slot) in plane[lo..=hi].iter_mut().enumerate() {
            let t = (offset + 1) as f64 / span;
            let t2 = t * t;
            let t3 = t2 * t;
            let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
            let h10 = t3 - 2.0 * t2 + t;
            let h01 = -2.0 * t3 + 3.0 * t2;
            let h11 = t3 - t2;
            let v = h00 * y0 + h10 * (m0 * span) + h01 * y1 + h11 * (m1 * span);
            let clamped = if s > 0.0 {
                v.clamp(y0.min(y1), MAX_RESTORED_PEAK)
            } else {
                v.clamp(-MAX_RESTORED_PEAK, y0.max(y1))
            };
            *slot = clamped as f32;
        }
        modified = true;
    }
    modified
}
