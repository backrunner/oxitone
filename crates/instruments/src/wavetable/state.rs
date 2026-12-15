//! Strict structural settings. All Fourier analysis happens on the control thread.
use super::{audio::Layer, performance::Performance};
use oxitone_core::{codes, OxitoneError};
use oxitone_dsp::oscillator::Wavetable;
use serde_json::Value;

fn has_null(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Object(o) => o.values().any(has_null),
        Value::Array(a) => a.iter().any(has_null),
        _ => false,
    }
}

pub struct Config {
    pub factor: usize,
    pub extended: bool,
    pub performance: Performance,
    pub layers: [Layer; 3],
    frames: [Vec<Vec<f64>>; 3],
}

impl Default for Config {
    fn default() -> Self {
        Self {
            factor: 1,
            extended: false,
            performance: Default::default(),
            layers: Default::default(),
            frames: Default::default(),
        }
    }
}

impl Config {
    pub fn parse(
        state: Option<&Value>,
        path: &str,
        params: &std::collections::BTreeMap<String, f64>,
    ) -> Result<Self, OxitoneError> {
        let Some(state) = state else {
            return Ok(Self::default());
        };
        let invalid = |detail: &str| OxitoneError::with_path(codes::INVALID_PROJECT, detail, path);
        let state = state
            .as_object()
            .ok_or_else(|| invalid("Expected wavetable state object"))?;
        if state.get("version").and_then(Value::as_u64) != Some(1)
            || state.values().any(has_null)
            || state.keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "version"
                        | "oversampling"
                        | "oscA"
                        | "oscB"
                        | "oscC"
                        | "performance"
                        | "layers"
                )
            })
        {
            return Err(invalid("Unknown wavetable state field or version"));
        }
        let factor = match state.get("oversampling").and_then(Value::as_u64) {
            Some(f @ (1 | 2 | 4)) => f as usize,
            _ => return Err(invalid("Expected oversampling 1, 2 or 4")),
        };
        let mut config = Self {
            factor,
            ..Self::default()
        };
        for (i, key) in ["oscA", "oscB", "oscC"].iter().enumerate() {
            let Some(data) = state.get(*key) else {
                continue;
            };
            let frames = data
                .as_array()
                .filter(|a| (1..=16).contains(&a.len()))
                .ok_or_else(|| invalid("Expected 1 to 16 single-cycle frames"))?;
            for frame in frames {
                let values = frame
                    .as_array()
                    .filter(|a| (32..=2048).contains(&a.len()))
                    .ok_or_else(|| invalid("Expected 32 to 2048 samples in each cycle"))?;
                let cycle = values
                    .iter()
                    .map(|x| {
                        x.as_f64()
                            .filter(|x| x.abs() <= 1.)
                            .ok_or_else(|| invalid("Expected finite PCM in [-1, 1]"))
                    })
                    .collect::<Result<_, _>>()?;
                config.frames[i].push(cycle);
            }
        }
        if let Some(data) = state.get("performance") {
            config.performance = serde_json::from_value(data.clone())
                .map_err(|_| invalid("Invalid performance settings"))?;
            if !config.performance.valid() {
                return Err(invalid("Invalid performance range"));
            }
            config.extended = config.performance.buses.is_some()
                || config.performance.stereo.is_some()
                || config.performance.key_ratio.is_some();
        }
        if let Some(data) = state.get("layers") {
            for (key, val) in data
                .as_object()
                .ok_or_else(|| invalid("Invalid oscillator layers"))?
            {
                let i = ["oscA", "oscB", "oscC"]
                    .iter()
                    .position(|&name| name == key)
                    .ok_or_else(|| invalid("Unknown oscillator layer"))?;
                let layer = Layer::parse(val, &mut config.frames[i]).ok_or_else(|| {
                    invalid("Invalid layer or undetectable cycle. Supply rootHz for pitched PCM")
                })?;
                let param = |name: &str, default: f64| {
                    params
                        .get(&format!("{key}.{name}"))
                        .copied()
                        .unwrap_or(default)
                };
                if (val.get("source").is_some() || layer.spectral_warp.is_some())
                    && param("bank", 0.) != 0.
                    || (layer.audio.is_some()
                        && (param("warpMode", 0.) != 0. || param("warp", 0.) != 0.))
                {
                    return Err(invalid("Incompatible audio source, bank or warp"));
                }
                if layer.spectral_warp.is_some() && config.frames[i].is_empty() {
                    for kind in [
                        param("wavetable", if i == 1 { 2. } else { 1. }),
                        param("morphTo", 3.),
                    ] {
                        let partials = super::banks::cycle_partials(kind as usize, 255);
                        config.frames[i].push(
                            (0..512)
                                .map(|x| {
                                    let theta = std::f64::consts::TAU * x as f64 / 512.;
                                    partials
                                        .iter()
                                        .enumerate()
                                        .map(|(idx, &(s, c))| {
                                            let (sin, cos) = (theta * (idx + 1) as f64).sin_cos();
                                            s * sin + c * cos
                                        })
                                        .sum()
                                })
                                .collect(),
                        );
                    }
                }
                config.layers[i] = layer;
                config.extended = true;
            }
        }
        Ok(config)
    }

    pub fn build(&self, sample_rate: f64) -> [Vec<Wavetable>; 3] {
        std::array::from_fn(|index| {
            self.frames[index]
                .iter()
                .map(|cycle| {
                    let n = cycle.len();
                    let twiddles: Vec<_> = (0..n)
                        .map(|i| (std::f64::consts::TAU * i as f64 / n as f64).sin_cos())
                        .collect();
                    // Omit DC. Reconstruct on the shared 2048-sample grid so a mip index
                    // and phase offset always apply to both sides of a frame crossfade.
                    let partials: Vec<_> = (1..=n / 2)
                        .map(|h| {
                            let (mut s, mut c) = (0., 0.);
                            for (i, x) in cycle.iter().enumerate() {
                                let (sin, cos) = twiddles[i * h % n];
                                s += sin * x;
                                c += cos * x;
                            }
                            let scale = if 2 * h == n { 1. } else { 2. } / n as f64;
                            (s * scale, c * scale)
                        })
                        .collect();
                    let partials = if let Some(w) = self.layers[index].spectral_warp {
                        w.transform(&partials)
                    } else {
                        partials
                    };
                    Wavetable::from_partials(
                        &partials,
                        super::instance::TABLE_LEN,
                        super::instance::TABLE_LEVELS,
                        sample_rate,
                    )
                })
                .collect()
        })
    }
}
