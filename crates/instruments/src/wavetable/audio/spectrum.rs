//! Short-time Fourier peak tracking and continuous-phase additive resynthesis.
use oxitone_dsp::fft::Fft;
use std::f64::consts::{PI, TAU};
const SIZE: usize = 2048;
pub const PARTIALS: usize = 20;
#[derive(Default, Copy, Clone)]
struct Peak {
    ratio: f64,
    amplitude: f32,
}
type Frame = [Peak; PARTIALS];
pub struct Spectrum {
    frames: Vec<Frame>,
}

/// Response of the Hann window `x` cycles per window away from a partial, one at the partial.
fn hann_lobe(x: f64) -> f64 {
    if x.abs() < 1e-9 {
        1.
    } else if (x.abs() - 1.).abs() < 1e-9 {
        0.5
    } else {
        (PI * x).sin() / (PI * x * (1. - x * x))
    }
}

/// Distance in bins from the strongest bin to the partial that caused it, given the ratio of
/// the stronger neighbour to that bin. A bin spans `width` cycles per window.
fn peak_offset(ratio: f64, width: f64) -> f64 {
    // The ratio grows steadily from the bin itself to the midpoint between both bins.
    let (mut low, mut high) = (0., 0.5);
    for _ in 0..32 {
        let middle = 0.5 * (low + high);
        if hann_lobe((1. - middle) * width) < ratio * hann_lobe(middle * width) {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}

/// The strongest sinusoids in one Hann-windowed frame.
fn peaks(fft: &Fft, pcm: &[f64], rate: f64, root: f64) -> Vec<Peak> {
    let mut z = vec![(0., 0.); SIZE];
    for (i, (bin, &x)) in z.iter_mut().zip(pcm).enumerate() {
        let window = 0.5 - 0.5 * (TAU * i as f64 / pcm.len() as f64).cos();
        bin.0 = x * window;
    }
    fft.forward(&mut z);
    let bins: Vec<_> = z[..=SIZE / 2].iter().map(|(s, c)| s.hypot(*c)).collect();
    let mut strongest: Vec<usize> = (1..SIZE / 2)
        .filter(|&i| bins[i] > bins[i - 1] && bins[i] >= bins[i + 1] && bins[i] >= 1e-6)
        .collect();
    strongest.sort_by(|&a, &b| bins[b].total_cmp(&bins[a]));
    let width = pcm.len() as f64 / SIZE as f64;
    // (bin, level) of each partial. A bin reads up to 1.4 dB low, so collect spare partials
    // until their exact levels are known.
    let mut partials: Vec<(f64, f64)> = Vec::new();
    for i in strongest {
        // The window gives every partial a row of side lobes, which are peaks but not partials.
        let lobes: f64 = partials
            .iter()
            .map(|(bin, level)| level * hann_lobe((i as f64 - bin) * width).abs())
            .sum();
        if bins[i] < 2. * lobes {
            continue;
        }
        let (below, above) = (bins[i - 1], bins[i + 1]);
        let offset = peak_offset(below.max(above) / bins[i], width);
        let bin = i as f64 + if above > below { offset } else { -offset };
        partials.push((bin, bins[i] / hann_lobe(offset * width)));
        if partials.len() == 2 * PARTIALS {
            break;
        }
    }
    let mut out: Vec<_> = partials
        .into_iter()
        .map(|(bin, level)| Peak {
            ratio: bin * rate / (SIZE as f64 * root),
            amplitude: (level * 4. / pcm.len() as f64) as f32,
        })
        .collect();
    out.sort_by(|a, b| b.amplitude.total_cmp(&a.amplitude));
    out.truncate(PARTIALS);
    out
}

impl Spectrum {
    pub fn new(pcm: &[f64], rate: f64, root: f64) -> Self {
        let size = SIZE.min(pcm.len());
        let span = pcm.len() - size;
        let count = span.div_ceil(512).min(63) + 1;
        let fft = Fft::new(SIZE);
        let mut previous = [Peak::default(); PARTIALS];
        let mut frames = Vec::with_capacity(count);
        for i in 0..count {
            let start = span * i / (count - 1).max(1);
            let mut frame = [Peak::default(); PARTIALS];
            let mut free = Vec::new();
            for peak in peaks(&fft, &pcm[start..start + size], rate, root) {
                let nearest = (0..PARTIALS)
                    .filter(|&j| frame[j].amplitude == 0. && previous[j].amplitude > 0.)
                    .min_by(|&a, &b| {
                        (peak.ratio - previous[a].ratio)
                            .abs()
                            .total_cmp(&(peak.ratio - previous[b].ratio).abs())
                    });
                if let Some(j) =
                    nearest.filter(|&j| (peak.ratio - previous[j].ratio).abs() < 0.15 * peak.ratio)
                {
                    frame[j] = peak;
                } else {
                    free.push(peak);
                }
            }
            for peak in free {
                let j = (0..PARTIALS)
                    .filter(|&j| frame[j].amplitude == 0.)
                    .min_by(|&a, &b| previous[a].amplitude.total_cmp(&previous[b].amplitude))
                    .unwrap();
                frame[j] = peak;
            }
            previous = frame;
            frames.push(frame);
        }
        Self { frames }
    }

    pub fn sample(
        &self,
        phases: &mut [f64; PARTIALS],
        position: f64,
        increment: f64,
        pm: f64,
    ) -> f32 {
        let pos = position * self.frames.len() as f64;
        let i = (pos as usize).min(self.frames.len() - 1);
        let next = (i + 1) % self.frames.len();
        let t = pos.fract();
        let mut sum = 0.;
        for (j, phase) in phases.iter_mut().enumerate() {
            let a = self.frames[i][j];
            let b = self.frames[next][j];
            if a.amplitude == 0. && b.amplitude == 0. {
                continue;
            }
            let ratio = if a.amplitude == 0. {
                b.ratio
            } else if b.amplitude == 0. {
                a.ratio
            } else {
                a.ratio + (b.ratio - a.ratio) * t
            };
            let inc = ratio * increment;
            if inc < 0.49 {
                let gain = a.amplitude + (b.amplitude - a.amplitude) * t as f32;
                let p = if pm == 0. {
                    *phase
                } else {
                    super::wrap_unit_f64(*phase + pm * ratio)
                };
                sum += gain * crate::fast_sin_unit(p) * ((0.49 - inc) * 25.).min(1.) as f32;
            }
            *phase = super::wrap_unit_f64(*phase + inc);
        }
        sum
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/wavetable/spectrum.rs"]
mod tests;
