//! `oxitone.eq` — 4-band EQ: lowshelf / peak / peak / highshelf on
//! `f64`-state biquads (03-audio-runtime-spec.md §数值精度). Band gains are
//! one-pole smoothed; coefficients are redesigned at block rate.

use std::sync::OnceLock;

use oxitone_core::wire::{ParameterMapping, ParameterSmoothing, ParameterUnit};
use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_dsp::gain_pan::OnePoleSmoother;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};

use crate::effects::{descriptor, param};

const KINDS: [BiquadKind; 4] = [
    BiquadKind::LowShelf,
    BiquadKind::Peak,
    BiquadKind::Peak,
    BiquadKind::HighShelf,
];
const DEFAULT_FREQS: [f64; 4] = [120.0, 500.0, 2500.0, 8000.0];

pub struct EqPlugin;

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

impl Plugin for EqPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        oxitone_graph::cached_descriptor(&DESCRIPTOR, || {
            let mut parameters = Vec::new();
            for band in 1..=4 {
                let prefix = format!("band{band}");
                parameters.push(param(
                    &format!("{prefix}.freqHz"),
                    &format!("Band {band} Frequency"),
                    ParameterUnit::Hz,
                    20.0,
                    20_000.0,
                    DEFAULT_FREQS[band - 1],
                    ParameterSmoothing::Linear,
                    ParameterMapping::Log,
                ));
                if band == 2 || band == 3 {
                    parameters.push(param(
                        &format!("{prefix}.q"),
                        &format!("Band {band} Q"),
                        ParameterUnit::Normalized,
                        0.1,
                        18.0,
                        1.0,
                        ParameterSmoothing::Linear,
                        ParameterMapping::Log,
                    ));
                }
                parameters.push(param(
                    &format!("{prefix}.gainDb"),
                    &format!("Band {band} Gain"),
                    ParameterUnit::Db,
                    -24.0,
                    24.0,
                    0.0,
                    ParameterSmoothing::OnePole,
                    ParameterMapping::Linear,
                ));
            }
            descriptor("oxitone.eq", parameters, PluginCapabilities::default())
        })
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(EqInstance::new(host.sample_rate, host.max_block_size))
    }
}

struct Band {
    freq_hz: f64,
    q: f64,
    gain_db: f64,
    freq_smooth: OnePoleSmoother,
    q_smooth: OnePoleSmoother,
    gain_smooth: OnePoleSmoother,
    left: BiquadF64,
    right: BiquadF64,
    dirty: bool,
}

impl Band {
    fn redesign(&mut self, kind: BiquadKind, sample_rate: f64) {
        let freq_hz = (self.freq_smooth.value() as f64).clamp(20.0, 20_000.0);
        let q = (self.q_smooth.value() as f64).clamp(0.1, 18.0);
        let gain_db = self.gain_smooth.value() as f64;
        let coeffs = design(kind, sample_rate, freq_hz, q, gain_db);
        self.left.set_coeffs(coeffs);
        self.right.set_coeffs(coeffs);
        self.dirty = false;
    }

    fn is_settled(&self) -> bool {
        self.freq_smooth.is_settled() && self.q_smooth.is_settled() && self.gain_smooth.is_settled()
    }
}

struct EqInstance {
    sample_rate: f64,
    bands: Vec<Band>,
}

impl EqInstance {
    fn new(sample_rate: f64, _max_block_size: u32) -> Self {
        let unity = design(BiquadKind::Peak, sample_rate, 1000.0, 1.0, 0.0);
        let bands = DEFAULT_FREQS
            .iter()
            .map(|&freq| {
                let mut freq_smooth = OnePoleSmoother::new(sample_rate, 10.0);
                freq_smooth.snap(freq as f32);
                let mut q_smooth = OnePoleSmoother::new(sample_rate, 10.0);
                q_smooth.snap(1.0);
                let mut gain_smooth = OnePoleSmoother::new(sample_rate, 20.0);
                gain_smooth.snap(0.0);
                Band {
                    freq_hz: freq,
                    q: 1.0,
                    gain_db: 0.0,
                    freq_smooth,
                    q_smooth,
                    gain_smooth,
                    left: BiquadF64::new(unity),
                    right: BiquadF64::new(unity),
                    dirty: false,
                }
            })
            .collect();
        Self { sample_rate, bands }
    }

    /// Allocation-free `bandN.field` parsing (audio-thread safe).
    fn set_parameter(&mut self, id: &str, value: f64) {
        if !value.is_finite() {
            return;
        }
        let Some(rest) = id.strip_prefix("band") else {
            return;
        };
        let Some((index, field)) = rest.split_once('.') else {
            return;
        };
        let Ok(index) = index.parse::<usize>() else {
            return;
        };
        if !(1..=4).contains(&index) {
            return;
        }
        let band = &mut self.bands[index - 1];
        match field {
            "freqHz" => {
                let clamped = value.clamp(20.0, 20_000.0);
                if clamped != band.freq_hz {
                    band.freq_hz = clamped;
                    if band.gain_smooth.value().abs() < 1e-4 {
                        band.freq_smooth.snap(clamped as f32);
                    } else {
                        band.freq_smooth.set_target(clamped as f32);
                    }
                    band.dirty = true;
                }
            }
            "q" => {
                let clamped = value.clamp(0.1, 18.0);
                if clamped != band.q {
                    band.q = clamped;
                    if band.gain_smooth.value().abs() < 1e-4 {
                        band.q_smooth.snap(clamped as f32);
                    } else {
                        band.q_smooth.set_target(clamped as f32);
                    }
                    band.dirty = true;
                }
            }
            "gainDb" => {
                let clamped = value.clamp(-24.0, 24.0);
                if clamped != band.gain_db {
                    band.gain_db = clamped;
                    band.gain_smooth.set_target(band.gain_db as f32);
                    band.dirty = true;
                }
            }
            _ => {}
        }
    }
}

impl PluginInstance for EqInstance {
    fn prepare(&mut self, sample_rate: f64, _max_block_size: u32) {
        self.sample_rate = sample_rate;
        for (band, kind) in self.bands.iter_mut().zip(KINDS) {
            band.freq_smooth = OnePoleSmoother::new(sample_rate, 10.0);
            band.freq_smooth.snap(band.freq_hz as f32);
            band.q_smooth = OnePoleSmoother::new(sample_rate, 10.0);
            band.q_smooth.snap(band.q as f32);
            band.gain_smooth = OnePoleSmoother::new(sample_rate, 20.0);
            band.gain_smooth.snap(band.gain_db as f32);
            band.redesign(kind, sample_rate);
        }
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        for event in ctx.parameter_events {
            self.set_parameter(event.parameter_id, event.value);
        }
        crate::effects::pass_inputs(ctx);
        let frames = ctx.frames;
        let (left, right) = ctx.outputs.split_at_mut(1);
        let left = &mut left[0][..frames];
        let right = &mut right[0][..frames];
        for (band, kind) in self.bands.iter_mut().zip(KINDS) {
            let was_settled = band.is_settled();
            if !was_settled {
                for _ in 0..frames {
                    band.freq_smooth.next_sample();
                    band.q_smooth.next_sample();
                    band.gain_smooth.next_sample();
                }
            }
            if band.dirty || !was_settled {
                band.redesign(kind, self.sample_rate);
            }
            if band.gain_smooth.is_settled()
                && band.gain_smooth.value() == 0.0
                && band.left.is_silent()
                && band.right.is_silent()
            {
                continue;
            }
            oxitone_dsp::biquad::process_stereo_f64(&mut band.left, &mut band.right, left, right);
        }
    }

    fn reset(&mut self) {
        for (band, kind) in self.bands.iter_mut().zip(KINDS) {
            band.left.reset();
            band.right.reset();
            band.freq_smooth.snap(band.freq_hz as f32);
            band.q_smooth.snap(band.q as f32);
            band.gain_smooth.snap(band.gain_db as f32);
            band.redesign(kind, self.sample_rate);
        }
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
