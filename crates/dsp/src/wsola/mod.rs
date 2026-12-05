//! `wsola-v2`: stereo phase-locked, fixed-synthesis-hop WSOLA time-stretcher.
//!
//! Synthesis advances at a constant hop `Hs = W / 4` (`window_for_sample_rate`)
//! so steady-state overlap is always 75% (`3W/4`) across the full `0.25..=4.0`
//! ratio range, eliminating high-ratio zero-overlap holes. Analysis position
//! advances by `Hs / ratio` in `f64`, searching `±W/8` around nominal `next_in`
//! with normalized (and stereo-joint) cross-correlation. Grain 0 uses a flat
//! unity prefix on `[0, W/2)` to preserve frame-0 transients cleanly.

mod mono;
mod stereo;

use oxitone_core::{codes, OxitoneError};

pub use mono::Wsola;
pub use stereo::StereoWsola;

pub const MIN_RATIO: f64 = 0.25;
pub const MAX_RATIO: f64 = 4.0;
pub const DEFAULT_WINDOW: usize = 1024;

/// Scale the WSOLA analysis window linearly with sample rate (`~21.3 ms`),
/// rounded to a multiple of 4 frames so `W / 4` and `W / 8` are exact.
pub fn window_for_sample_rate(sample_rate: f64) -> usize {
    let clamped = if sample_rate.is_finite() {
        sample_rate.max(8_000.0)
    } else {
        48_000.0
    };
    let scaled = (clamped * DEFAULT_WINDOW as f64 / 48_000.0).round() as usize;
    ((scaled + 2) / 4 * 4).max(256)
}

pub(super) fn validate_ratio(ratio: f64) -> Result<(), OxitoneError> {
    if !ratio.is_finite() || !(MIN_RATIO..=MAX_RATIO).contains(&ratio) {
        return Err(OxitoneError::new(
            codes::SAMPLE_STRETCH_RANGE,
            format!("stretch ratio {ratio} outside {MIN_RATIO}..={MAX_RATIO}"),
        ));
    }
    Ok(())
}

pub(super) fn build_hann_window(window: usize) -> Vec<f32> {
    (0..window)
        .map(|i| {
            (0.5 - 0.5 * (2.0 * core::f64::consts::PI * i as f64 / window as f64).cos()) as f32
        })
        .collect()
}

pub(super) fn extract_overlap(ring: &[f32], norm: &[f32], mask: u64, start: u64, dst: &mut [f32]) {
    for (i, slot) in dst.iter_mut().enumerate() {
        let idx = ((start + i as u64) & mask) as usize;
        let n = norm[idx];
        *slot = if n > 1e-6 { ring[idx] / n } else { 0.0 };
    }
}

pub(super) fn accumulate_channel(
    ring: &mut [f32],
    mask: u64,
    win: &[f32],
    start: u64,
    grain0: bool,
    src: &[f32],
) {
    let half = win.len() / 2;
    for (i, (&wv, &sample)) in win.iter().zip(src).enumerate() {
        let w = if grain0 && i < half { 1.0 } else { wv };
        let idx = ((start + i as u64) & mask) as usize;
        ring[idx] += w * sample;
    }
}

pub(super) fn accumulate_norm(norm: &mut [f32], mask: u64, win: &[f32], start: u64, grain0: bool) {
    let half = win.len() / 2;
    for (i, &wv) in win.iter().enumerate() {
        let w = if grain0 && i < half { 1.0 } else { wv };
        let idx = ((start + i as u64) & mask) as usize;
        norm[idx] += w;
    }
}

fn strided_energy(slice: &[f32], stride: usize) -> f64 {
    if stride <= 1 {
        let mut acc = 0.0f32;
        for &v in slice {
            acc += v * v;
        }
        acc as f64
    } else {
        let mut acc = 0.0f64;
        for &v in slice.iter().step_by(stride) {
            let vf = v as f64;
            acc += vf * vf;
        }
        acc
    }
}

fn strided_dot_and_energy(a: &[f32], b: &[f32], stride: usize) -> (f64, f64) {
    if stride <= 1 {
        let mut dot = 0.0f32;
        let mut e = 0.0f32;
        for (&x, &y) in a.iter().zip(b) {
            dot += x * y;
            e += y * y;
        }
        (dot as f64, e as f64)
    } else {
        let mut dot = 0.0f64;
        let mut e = 0.0f64;
        for (&x, &y) in a.iter().step_by(stride).zip(b.iter().step_by(stride)) {
            let yf = y as f64;
            dot += x as f64 * yf;
            e += yf * yf;
        }
        (dot, e)
    }
}

#[allow(clippy::too_many_arguments)]
fn score_offset(
    out_l: &[f32],
    out_r: &[f32],
    in_l: &[f32],
    in_r: &[f32],
    overlap: usize,
    offset: usize,
    e_out: f64,
    stride: usize,
) -> Option<f64> {
    let (mut dot, mut e_cand) =
        strided_dot_and_energy(out_l, &in_l[offset..offset + overlap], stride);
    if !out_r.is_empty() {
        let (dr, er) = strided_dot_and_energy(out_r, &in_r[offset..offset + overlap], stride);
        dot += dr;
        e_cand += er;
    }
    if e_cand <= 1e-20 {
        return None;
    }
    Some(dot / (e_out * e_cand).sqrt())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn find_best_candidate(
    out_l: &[f32],
    out_r: &[f32],
    in_l: &[f32],
    in_r: &[f32],
    overlap: usize,
    nominal_rel: usize,
    max_rel: usize,
    coarse_step: usize,
) -> usize {
    if overlap < 16 || max_rel == 0 {
        return nominal_rel.min(max_rel);
    }
    let e_out_full = strided_energy(out_l, 1) + strided_energy(out_r, 1);
    if e_out_full <= 1e-20 {
        return nominal_rel;
    }

    let (fine_lo, fine_hi) = if coarse_step > 1 {
        let e_out_c = strided_energy(out_l, coarse_step) + strided_energy(out_r, coarse_step);
        if e_out_c <= 1e-20 {
            return nominal_rel;
        }
        let mut best_c = nominal_rel;
        let mut best_score = f64::NEG_INFINITY;
        let max_k = nominal_rel.max(max_rel - nominal_rel) / coarse_step;
        for k in 0..=max_k {
            let delta = k * coarse_step;
            for cand in [nominal_rel.checked_sub(delta), Some(nominal_rel + delta)] {
                let Some(off) = cand.filter(|&o| o <= max_rel) else {
                    continue;
                };
                if let Some(score) =
                    score_offset(out_l, out_r, in_l, in_r, overlap, off, e_out_c, coarse_step)
                {
                    if score > best_score {
                        best_score = score;
                        best_c = off;
                    }
                }
                if k == 0 {
                    break;
                }
            }
        }
        (
            best_c.saturating_sub(coarse_step),
            (best_c + coarse_step).min(max_rel),
        )
    } else {
        (0, max_rel)
    };

    let center = nominal_rel.clamp(fine_lo, fine_hi);
    let max_dist = (center - fine_lo).max(fine_hi - center);
    let mut best = center;
    let mut best_score = f64::NEG_INFINITY;
    for dist in 0..=max_dist {
        let candidates = if dist == 0 {
            [Some(center), None]
        } else {
            [
                center.checked_sub(dist).filter(|&o| o >= fine_lo),
                Some(center + dist).filter(|&o| o <= fine_hi),
            ]
        };
        for off in candidates.into_iter().flatten() {
            if let Some(score) = score_offset(out_l, out_r, in_l, in_r, overlap, off, e_out_full, 1)
            {
                if score > best_score {
                    best_score = score;
                    best = off;
                }
            }
        }
    }
    best
}
