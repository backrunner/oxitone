//! Short-time Fourier peak tracking and continuous-phase additive resynthesis.
use std::f64::consts::TAU;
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

fn peaks(pcm: &[f64], rate: f64, root: f64) -> Vec<Peak> {
    let mut z = vec![(0., 0.); SIZE];
    let bits = SIZE.trailing_zeros();
    for (i, &x) in pcm.iter().enumerate() {
        let window = 0.5 - 0.5 * (TAU * i as f64 / pcm.len() as f64).cos();
        z[i.reverse_bits() >> (usize::BITS - bits)].0 = x * window;
    }
    for stage in 1..=bits {
        let width = 1 << stage;
        for k in 0..width / 2 {
            let (s, c) = (-TAU * k as f64 / width as f64).sin_cos();
            for t in z.chunks_exact_mut(width) {
                let (x, y) = t[k + width / 2];
                let (a, b) = t[k];
                let (u, v) = (x * c - y * s, y * c + x * s);
                t[k] = (a + u, b + v);
                t[k + width / 2] = (a - u, b - v);
            }
        }
    }
    let bins: Vec<_> = z[..=SIZE / 2].iter().map(|(s, c)| s.hypot(*c)).collect();
    let mut out = Vec::new();
    for i in 1..SIZE / 2 {
        let (a, b, c) = (bins[i - 1], bins[i], bins[i + 1]);
        if b <= a || b < c || b < 1e-6 {
            continue;
        }
        let delta = 0.5 * (a - c) / (a - 2. * b + c);
        out.push(Peak {
            ratio: (i as f64 + delta) * rate / (SIZE as f64 * root),
            amplitude: ((b - 0.25 * (a - c) * delta) * 4. / pcm.len() as f64) as f32,
        });
    }
    out.sort_by(|a, b| b.amplitude.total_cmp(&a.amplitude));
    out.truncate(PARTIALS);
    out
}

impl Spectrum {
    pub fn new(pcm: &[f64], rate: f64, root: f64) -> Self {
        let size = SIZE.min(pcm.len());
        let span = pcm.len() - size;
        let count = span.div_ceil(512).min(63) + 1;
        let mut previous = [Peak::default(); PARTIALS];
        let mut frames = Vec::with_capacity(count);
        for i in 0..count {
            let start = span * i / (count - 1).max(1);
            let mut frame = [Peak::default(); PARTIALS];
            let mut free = Vec::new();
            for peak in peaks(&pcm[start..start + size], rate, root) {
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
