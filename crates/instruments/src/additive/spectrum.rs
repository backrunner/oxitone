//! Pure, allocation-free spectral synthesis math shared by realtime DSP and UI preview.

use std::f64::consts::PI;

pub const MAX_PARTIALS: usize = 64;

/// Inputs evaluated at control rate to shape the harmonic bank.
#[derive(Clone, Copy)]
pub struct SpectrumConfig {
    pub partials: usize,
    pub rolloff: f64,
    pub even_odd: f64,
    pub fundamental: f64,
    pub stretch: f64,
    pub formant_hz: f64,
    pub formant_width: f64,
    pub formant_depth: f64,
    pub comb: f64,
    pub shimmer: f64,
}

/// Evaluated partial bin returned into preallocated caller buffers.
#[derive(Clone, Copy, Default)]
pub struct PartialBin {
    pub freq_hz: f64,
    pub amp: f32,
}

/// Fast deterministic `sin(2π * phase)` for normalized `phase` in `[0, 1)`.
/// Uses quarter-wave folding and a 9th-order minimax odd polynomial (max error < 2e-7).
#[inline(always)]
pub fn fast_sin_unit(phase: f64) -> f32 {
    let q = phase * 4.0;
    let u = if q < 1.0 {
        q
    } else if q < 3.0 {
        2.0 - q
    } else {
        q - 4.0
    };
    let u2 = u * u;
    let poly = 1.570_796_32
        + u2 * (-0.645_963_61 + u2 * (0.079_689_68 + u2 * (-0.004_673_76 + u2 * 0.000_151_48)));
    (u * poly) as f32
}

#[inline]
fn shimmer_detune(h: usize, shimmer: f64) -> f64 {
    if h <= 1 || shimmer <= 0.0 {
        0.0
    } else {
        shimmer * 0.0104 * (h as f64 * 2.399_963).sin()
    }
}

/// Compute normalized frequencies and amplitudes for `1..=count` partials into `out`,
/// returning the number of highest active partials below Nyquist (`< 0.49 * sample_rate`).
pub fn compute_spectrum(
    base_freq: f64,
    sample_rate: f64,
    cfg: &SpectrumConfig,
    out: &mut [PartialBin; MAX_PARTIALS],
) -> usize {
    let count = cfg.partials.clamp(1, MAX_PARTIALS);
    let nyquist = sample_rate * 0.49;
    let fade_start = sample_rate * 0.45;
    let fade_span = (nyquist - fade_start).max(1.0);
    let eff_rolloff = cfg.rolloff.clamp(0.0, 2.5);
    let eo = cfg.even_odd.clamp(-1.0, 1.0);
    let formant_hz = cfg.formant_hz.clamp(40.0, 18_000.0);
    let bw = 0.25 + cfg.formant_width.clamp(0.1, 1.0) * 2.25;
    let f_depth = cfg.formant_depth.clamp(-1.0, 1.0);
    let exp_stretch = 1.0 + cfg.stretch.clamp(-0.5, 1.0) * 0.35;

    let mut raw = [0.0f64; MAX_PARTIALS];
    let mut sum_sq = 0.0f64;
    let mut active = 0usize;

    for idx in 0..count {
        let h = idx + 1;
        let ratio = if h == 1 {
            1.0
        } else {
            (h as f64).powf(exp_stretch) * (1.0 + shimmer_detune(h, cfg.shimmer))
        };
        let freq_hz = base_freq * ratio;
        out[idx].freq_hz = freq_hz;
        if freq_hz <= 0.0 || freq_hz >= nyquist {
            out[idx].amp = 0.0;
            continue;
        }
        let nyq_weight = if freq_hz > fade_start {
            0.5 * (1.0 + (PI * (freq_hz - fade_start) / fade_span).cos())
        } else {
            1.0
        };
        let mut w = if h == 1 {
            cfg.fundamental.clamp(0.0, 2.0)
        } else {
            let slope = 1.0 / (h as f64).powf(eff_rolloff * 1.5);
            let balance = if h % 2 == 1 {
                1.0 - eo.max(0.0)
            } else {
                1.0 + eo.min(0.0)
            };
            let comb_w = if cfg.comb > 0.0 {
                1.0 - cfg.comb.clamp(0.0, 1.0) * (((h - 1) as f64 * 0.37 * PI).sin().powi(2))
            } else {
                1.0
            };
            slope * balance * comb_w
        };
        if f_depth != 0.0 {
            let oct = (freq_hz.max(20.0) / formant_hz).log2();
            let g = (-(oct / bw).powi(2)).exp();
            let env = if f_depth > 0.0 {
                (1.0 - f_depth) + f_depth * (0.15 + 1.85 * g)
            } else {
                (1.0 + f_depth * 0.92 * g).max(0.0)
            };
            w *= env;
        }
        w *= nyq_weight;
        raw[idx] = w;
        sum_sq += w * w;
        if w > 1e-6 {
            active = idx + 1;
        }
    }
    let norm = if sum_sq > 0.0 {
        0.55 / sum_sq.sqrt().max(0.85)
    } else {
        0.0
    };
    for idx in 0..MAX_PARTIALS {
        out[idx].amp = if idx < active {
            (raw[idx] * norm) as f32
        } else {
            0.0
        };
    }
    active
}
