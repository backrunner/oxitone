//! Phase-major weights for fixed-ratio processing on CPU and vector devices.
//! Reuse the streaming sinc prototype and normalization in the control thread.
use super::kernel::{kernel_spec, KernelSpec, SINC_PHASES};

pub struct RationalSincBank {
    pub phases: u32,
    pub taps: u32,
    /// Row `phases` supplies the upper interpolation endpoint.
    pub weights: Vec<f32>,
}

impl RationalSincBank {
    /// `up / down` is the exact ratio of output to input frames. Only
    /// coefficient table resolution is bounded. Timing uses the full ratio.
    pub fn new(up: u32, down: u32, max_weights: usize) -> Option<Self> {
        if up == 0 || down == 0 {
            return None;
        }
        let spec = kernel_spec(Default::default());
        let step = (f64::from(down) / f64::from(up)).max(1.);
        let phases = usize::min(up as usize, SINC_PHASES);
        let half = (spec.taps as f64 * 0.5 * step).ceil() as usize;
        let taps = half.checked_mul(2)?;
        let weights = build_rows(spec, step, taps, phases, true, max_weights, |w| w as f32)?;
        Some(Self {
            phases: phases as u32,
            taps: taps as u32,
            weights,
        })
    }
}

/// CPU fixed clocks visit only exact rows. The GPU can also interpolate
/// co-prime ratios and needs one extra row at phase 1. Normalize in f64.
pub(super) fn build_rows<T>(
    spec: KernelSpec,
    step: f64,
    taps: usize,
    phases: usize,
    endpoint: bool,
    max_weights: usize,
    store: impl Fn(f64) -> T,
) -> Option<Vec<T>> {
    let rows = phases + usize::from(endpoint);
    let len = rows.checked_mul(taps)?;
    if len > max_weights || taps > u32::MAX as usize {
        return None;
    }
    let mut weights = Vec::new();
    weights.try_reserve_exact(len).ok()?;
    let mut row = vec![0.; taps];
    for phase in 0..rows {
        let frac = phase as f64 / phases as f64;
        let mut sum = 0.;
        for (k, weight) in row.iter_mut().enumerate() {
            let x = (k as f64 + 1. - (taps / 2) as f64 - frac) / step.max(1.);
            let index = (x + spec.taps as f64 / 2.) * SINC_PHASES as f64;
            *weight = if (0.0..=(spec.table.len() - 2) as f64).contains(&index) {
                let i = index as usize;
                let a = f64::from(spec.table[i]);
                a + (f64::from(spec.table[i + 1]) - a) * (index - i as f64)
            } else {
                0.0
            };
            sum += *weight;
        }
        weights.extend(row.iter().map(|w| store(w / sum)));
    }
    Some(weights)
}
