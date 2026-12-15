//! Monophonic pitch detection and phase-aligned cycle extraction, control thread only.
use serde::Deserialize;
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct SpectrumWarp {
    pub stretch: f64,
    pub tilt: Option<f64>,
}

impl SpectrumWarp {
    pub fn valid(self) -> bool {
        (0.25..=4.).contains(&self.stretch) && (-1.0..=1.).contains(&self.tilt.unwrap_or(0.))
    }

    /// Hold the fundamental and redistribute each complex harmonic into
    /// adjacent integer bins. Omit everything beyond the synthesis Nyquist.
    pub fn transform(self, partials: &[(f64, f64)]) -> Vec<(f64, f64)> {
        let count = ((partials.len() as f64 * self.stretch).ceil() as usize + 1).min(1024);
        let mut out = vec![(0., 0.); count];
        for (i, &(s, c)) in partials.iter().enumerate() {
            let bin = i as f64 * self.stretch;
            let gain = ((i + 1) as f64).powf(self.tilt.unwrap_or(0.));
            for (k, w) in [
                (bin as usize, 1. - bin.fract()),
                (bin as usize + 1, bin.fract()),
            ] {
                if let Some(p) = out.get_mut(k) {
                    p.0 += gain * w * s;
                    p.1 += gain * w * c;
                }
            }
        }
        out
    }
}

fn period(pcm: &[f64], rate: f64) -> Option<f64> {
    // Bound the correlation search independently of the clip duration.
    let stride = (rate / 12000.).floor().max(1.) as usize;
    let rate = rate / stride as f64;
    let peak = pcm
        .chunks(512)
        .enumerate()
        .max_by(|(_, a), (_, b)| {
            let power = |x: &[f64]| x.iter().map(|s| s * s).sum::<f64>();
            power(a).total_cmp(&power(b))
        })?
        .0
        * 512;
    let size = (pcm.len() / stride).min(1536);
    let start = peak
        .saturating_sub(size * stride / 2)
        .min(pcm.len() - size * stride);
    let x: Vec<_> = pcm[start..]
        .chunks_exact(stride)
        .take(size)
        .map(|s| s.iter().sum::<f64>() / stride as f64)
        .collect();
    let min = (rate / 4100.).floor().max(2.) as usize;
    let max = (size / 2).min((rate / 30.) as usize);
    if min >= max {
        return None;
    }
    let span = size - max;
    let scores: Vec<_> = (0..=max)
        .map(|lag| {
            let mut dot = 0.;
            let mut energy = 0.;
            for j in 0..span {
                dot += x[j] * x[j + lag];
                energy += x[j] * x[j] + x[j + lag] * x[j + lag];
            }
            2. * dot / (energy + 1e-14)
        })
        .collect();
    let best = scores[min..max].iter().copied().fold(0., f64::max);
    let k = (min..max).find(|&k| {
        scores[k] > 0.68
            && scores[k] >= best * 0.93
            && scores[k] > scores[k - 1]
            && scores[k] >= scores[k + 1]
    })?;
    let d = (scores[k - 1] - 2. * scores[k] + scores[k + 1]).min(-1e-12);
    let fraction = 0.5 * (scores[k - 1] - scores[k + 1]) / d;
    Some((k as f64 + fraction) * stride as f64)
}

pub fn extract(pcm: &[f64], rate: f64, root: Option<f64>, count: usize) -> Option<Vec<Vec<f64>>> {
    let period = match root {
        Some(hz) => rate / hz,
        None => period(pcm, rate)?,
    };
    let available = pcm.len() as f64 - 1. - period;
    if period < 4. || available < 0. {
        return None;
    }
    let n = (period.ceil() as usize).clamp(64, 2048);
    // Same fractional cycle origin in each frame keeps a sustained pitch in phase.
    let cycles = (available / period).floor();
    Some(
        (0..count)
            .map(|i| {
                let start = (cycles * i as f64 / (count - 1).max(1) as f64).round() * period;
                (0..n)
                    .map(|j| {
                        let x = start + j as f64 * period / n as f64;
                        let k = x as usize;
                        pcm[k] + (pcm[k + 1] - pcm[k]) * x.fract()
                    })
                    .collect()
            })
            .collect(),
    )
}
