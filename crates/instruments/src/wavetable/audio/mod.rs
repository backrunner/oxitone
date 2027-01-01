//! One shared, immutable PCM analysis per oscillator. Playback cursors belong to each unison voice.
mod analysis;
mod granular;
mod spectrum;

use self::{
    analysis::{extract, SpectrumWarp},
    granular::{Granular, Heads},
    spectrum::{Spectrum, PARTIALS},
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(
    tag = "mode",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Source {
    Extract {
        pcm: Vec<f64>,
        sample_rate: u32,
        root_hz: Option<f64>,
        count: Option<usize>,
    },
    Granular {
        pcm: Vec<f64>,
        sample_rate: u32,
        root_hz: f64,
        speed: Option<f64>,
        grain_ms: Option<f64>,
    },
    Spectral {
        pcm: Vec<f64>,
        sample_rate: u32,
        root_hz: f64,
        speed: Option<f64>,
    },
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Mode {
    Bend = 1,
    Asymmetric,
    Sync,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Warp {
    mode: Mode,
    amount: f32,
}
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Settings {
    source: Option<Source>,
    warp2: Option<Warp>,
    spectral_warp: Option<SpectrumWarp>,
}

#[derive(Default)]
pub struct Layer {
    pub warp: (usize, f32),
    pub spectral_warp: Option<SpectrumWarp>,
    pub audio: Option<Audio>,
}
pub struct Audio {
    method: Method,
    speed: f64,
}
enum Method {
    Granular(Granular),
    Spectral(Spectrum),
}

impl Layer {
    pub fn parse(input: &serde_json::Value, cycles: &mut Vec<Vec<f64>>) -> Option<Self> {
        let settings: Settings = serde_json::from_value(input.clone()).ok()?;
        let mut layer = Layer::default();
        if let Some(w) = settings.warp2 {
            if !(0.0..=1.).contains(&w.amount) {
                return None;
            }
            layer.warp = (w.mode as usize, w.amount);
        }
        if let Some(w) = settings.spectral_warp {
            if !w.valid() {
                return None;
            }
            layer.spectral_warp = Some(w);
        }
        let Some(source) = settings.source else {
            return Some(layer);
        };
        if !cycles.is_empty() {
            return None;
        }
        let (mut pcm, rate, root, speed, grain) = match source {
            Source::Extract {
                pcm,
                sample_rate,
                root_hz,
                count,
            } => {
                let count = count.unwrap_or(8);
                if !(1..=16).contains(&count) || !valid(&pcm, sample_rate, root_hz) {
                    return None;
                }
                *cycles = extract(&center(pcm), sample_rate as f64, root_hz, count)?;
                return Some(layer);
            }
            Source::Granular {
                pcm,
                sample_rate,
                root_hz,
                speed,
                grain_ms,
            } => (
                pcm,
                sample_rate,
                root_hz,
                speed,
                Some(grain_ms.unwrap_or(65.)),
            ),
            Source::Spectral {
                pcm,
                sample_rate,
                root_hz,
                speed,
            } => (pcm, sample_rate, root_hz, speed, None),
        };
        let speed = speed.unwrap_or(1.);
        if layer.warp.0 != 0
            || layer.spectral_warp.is_some()
            || !valid(&pcm, rate, Some(root))
            || !(-4.0..=4.).contains(&speed)
        {
            return None;
        }
        let rate = rate as f64;
        pcm = center(pcm);
        let speed = speed * rate / pcm.len() as f64;
        let method = if let Some(ms) = grain {
            if !(5.0..=250.).contains(&ms) {
                return None;
            }
            Method::Granular(Granular::new(&pcm, rate / root, ms * 0.001, speed))
        } else {
            Method::Spectral(Spectrum::new(&pcm, rate, root))
        };
        layer.audio = Some(Audio { method, speed });
        Some(layer)
    }
}

fn valid(pcm: &[f64], rate: u32, root: Option<f64>) -> bool {
    (256..=65536).contains(&pcm.len())
        && pcm.iter().all(|x| x.abs() <= 1.)
        && (8000..=192000).contains(&rate)
        && root.is_none_or(|r| (20.0..=4000.).contains(&r) && r < rate as f64 * 0.5)
}

fn center(mut samples: Vec<f64>) -> Vec<f64> {
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    for x in &mut samples {
        *x -= mean;
    }
    samples
}

#[inline(always)]
pub(super) fn wrap_unit_f64(x: f64) -> f64 {
    let w = x.rem_euclid(1.);
    if w >= 1. {
        0.
    } else {
        w
    }
}

#[derive(Default, Clone)]
pub struct Cursor {
    phases: [f64; PARTIALS],
    heads: Heads,
    time: f64,
}
impl Cursor {
    pub fn reset(&mut self, phase: f64) {
        *self = Self::default();
        self.phases.fill(wrap_unit_f64(phase));
    }

    #[inline]
    pub fn sample(&mut self, source: &Audio, position: f32, inc: f64, rate: f64, pm: f64) -> f32 {
        let pos = wrap_unit_f64(self.time + position as f64);
        self.time = wrap_unit_f64(self.time + source.speed / rate);
        match &source.method {
            Method::Spectral(s) => s.sample(&mut self.phases, pos, inc, pm),
            Method::Granular(g) => {
                let phase = self.phases[0];
                g.sample(&mut self.heads, phase, pos, inc, rate, pm)
            }
        }
    }
}
