use std::sync::{Arc, OnceLock};

use oxitone_core::{error::codes, OxitoneError};
use oxitone_dsp::convolution::PartitionedConvolver;
use oxitone_graph::{
    CreateContext, HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance,
    PreparedResource, ProcessContext, ResourceKind, ResourceSlotDescriptor,
};

use super::{max_impulse_frames_for_rate, synthetic_room, Impulse};
use crate::effects::{
    controls::{Control as C, Controls},
    fractional::FractionalDelay,
};

const TABLE: [C; 4] = [
    C::linear("predelayMs", "Predelay", 0., 200., 0.),
    C::hz("highpassHz", "Highpass", 20., 2000., 20.),
    C::hz("lowpassHz", "Lowpass", 1000., 20000., 20000.),
    C::db("outputDb", "Output", -36., 12., 0.),
];

pub struct ConvolverPlugin;

impl Plugin for ConvolverPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        oxitone_graph::cached_descriptor(&D, || {
            let mut desc = crate::effects::descriptor(
                "oxitone.convolver",
                TABLE.iter().copied().map(C::spec).collect(),
                PluginCapabilities {
                    reports_tail: true,
                    supports_resources: true,
                    ..Default::default()
                },
            );
            desc.resources.push(ResourceSlotDescriptor {
                id: "impulse".into(),
                kind: ResourceKind::SamplePcm,
                required: false,
            });
            desc
        })
    }

    fn create(&self, h: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(Instance::new(h.sample_rate, None))
    }

    fn try_create_v3(
        &self,
        ctx: &CreateContext<'_>,
    ) -> Result<Box<dyn PluginInstance>, OxitoneError> {
        if ctx.state.is_some() {
            return Err(OxitoneError::new(
                "PluginConfigInvalid",
                "plugin does not accept structured configuration",
            ));
        }
        if ctx.resources.is_empty() {
            let mut instance = Instance::new(ctx.host.sample_rate, None);
            instance.controls.snap_map(ctx.parameters);
            return Ok(Box::new(instance));
        }
        if ctx.resources.len() != 1 || !ctx.resources.contains_key("impulse") {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "convolver resources require exactly one impulse sample ID",
            ));
        }
        let sample = match ctx.resources.get("impulse") {
            Some(PreparedResource::SamplePcm(sample)) => sample,
            _ => {
                return Err(OxitoneError::with_path(
                    codes::INVALID_PROJECT,
                    "convolver impulse resource must be SamplePcm",
                    "effect.resources.impulse",
                ));
            }
        };
        let first = sample
            .channels
            .first()
            .ok_or_else(|| OxitoneError::new(codes::INVALID_PROJECT, "impulse has no channels"))?;
        let right = sample.channels.get(1).unwrap_or(first);
        let src_sr = sample.metadata.source_sample_rate;
        let dst_sr = sample.sample_rate;
        let channels = if src_sr > 0 && dst_sr > 0 && src_sr != dst_sr {
            let scale = (f64::from(src_sr) / f64::from(dst_sr)) as f32;
            [
                first.iter().map(|&v| v * scale).collect(),
                right.iter().map(|&v| v * scale).collect(),
            ]
        } else {
            [first.clone(), right.clone()]
        };
        let impulse = Impulse {
            channels,
            sample_rate: f64::from(sample.sample_rate),
        };
        let mut instance = validate_impulse(impulse, ctx.host.sample_rate)?;
        instance.controls.snap_map(ctx.parameters);
        Ok(Box::new(instance))
    }
}

pub fn from_impulse(impulse: Impulse, rate: f64) -> Result<Box<dyn PluginInstance>, OxitoneError> {
    Ok(Box::new(validate_impulse(impulse, rate)?))
}

fn validate_impulse(impulse: Impulse, rate: f64) -> Result<Instance, OxitoneError> {
    let count = impulse.channels[0].len();
    let max_frames = max_impulse_frames_for_rate(rate);
    if count == 0
        || count > max_frames
        || impulse.channels[1].len() != count
        || impulse.sample_rate != rate
        || impulse
            .channels
            .iter()
            .flatten()
            .any(|v| !v.is_finite() || v.abs() > 16.)
    {
        return Err(OxitoneError::with_path(
            codes::INVALID_PROJECT,
            format!(
                "impulse must be finite stereo PCM at engine rate, 1..{max_frames} frames, peak <=16"
            ),
            "effect.resources.impulse",
        ));
    }
    Ok(Instance::new(rate, Some(Arc::new(impulse))))
}

struct Instance {
    rate: f64,
    resource: Option<Arc<Impulse>>,
    controls: Controls<4>,
    engines: [PartitionedConvolver; 2],
    predelay: [FractionalDelay; 2],
    low: [[f64; 2]; 2],
    impulse_frames: usize,
    tail: u64,
}

impl Instance {
    fn new(rate: f64, resource: Option<Arc<Impulse>>) -> Self {
        let impulse = resource
            .clone()
            .unwrap_or_else(|| Arc::new(synthetic_room(rate)));
        Self {
            rate,
            resource,
            controls: Controls::new(&TABLE, rate),
            engines: std::array::from_fn(|ch| PartitionedConvolver::new(&impulse.channels[ch])),
            predelay: std::array::from_fn(|_| FractionalDelay::new((rate * 0.201) as usize + 4)),
            low: [[0.; 2]; 2],
            impulse_frames: impulse.channels[0].len(),
            tail: 0,
        }
    }
}

impl PluginInstance for Instance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }

    fn prepare(&mut self, rate: f64, _: u32) {
        let impulse = self
            .resource
            .clone()
            .unwrap_or_else(|| Arc::new(synthetic_room(rate)));
        self.rate = rate;
        self.controls.set_rate(rate);
        self.engines = std::array::from_fn(|ch| PartitionedConvolver::new(&impulse.channels[ch]));
        self.predelay = std::array::from_fn(|_| FractionalDelay::new((rate * 0.201) as usize + 4));
        self.impulse_frames = impulse.channels[0].len();
        self.reset();
    }

    fn try_prepare(&mut self, rate: f64, block: u32) -> Result<(), OxitoneError> {
        if self
            .resource
            .as_ref()
            .is_some_and(|r| r.sample_rate != rate)
        {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "impulse must be resampled before prepare",
            ));
        }
        self.prepare(rate, block);
        Ok(())
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        for n in 0..ctx.frames {
            let v = self.controls.next();
            let delay = v[0] * 0.001 * self.rate;
            let hp = 1. - (-std::f64::consts::TAU * v[1] / self.rate).exp();
            let lp = 1. - (-std::f64::consts::TAU * v[2].min(self.rate * 0.45) / self.rate).exp();
            let hp_mix = (v[1] - 20.0).clamp(0.0, 1.0);
            let lp_mix = ((20_000.0 - v[2]) / 200.0).clamp(0.0, 1.0);
            let out_gain = 10f64.powf(v[3] / 20.);
            let mut active = false;
            for ch in 0..2 {
                let raw = ctx.inputs[ch][n];
                let x = if raw.is_finite() { raw } else { 0.0 };
                active |= x.abs() > 1e-9;
                let wet = self.engines[ch].next(x);
                let delayed = if delay <= 0. {
                    wet
                } else if delay < 1. {
                    let frac = delay as f32;
                    wet * (1. - frac) + self.predelay[ch].read(1.) * frac
                } else {
                    self.predelay[ch].read(delay)
                };
                self.predelay[ch].push(wet);
                let d64 = delayed as f64;
                self.low[ch][0] += hp * (d64 - self.low[ch][0]);
                let high = if hp_mix <= 0.0 {
                    d64
                } else {
                    d64 - self.low[ch][0] * hp_mix
                };
                self.low[ch][1] += lp * (high - self.low[ch][1]);
                let y = if lp_mix <= 0.0 {
                    high
                } else if lp_mix >= 1.0 {
                    self.low[ch][1]
                } else {
                    high + (self.low[ch][1] - high) * lp_mix
                };
                ctx.outputs[ch][n] = (y * out_gain) as f32;
                for s in &mut self.low[ch] {
                    if s.abs() < 1e-20 {
                        *s = 0.;
                    }
                }
            }
            self.tail = if active {
                self.impulse_frames as u64 + 256 + (self.rate * 0.4) as u64
            } else {
                self.tail.saturating_sub(1)
            };
        }
    }

    fn reset(&mut self) {
        self.controls.reset();
        for e in &mut self.engines {
            e.reset();
        }
        for p in &mut self.predelay {
            p.reset();
        }
        self.low = [[0.; 2]; 2];
        self.tail = 0;
    }

    fn tail_frames(&self) -> u64 {
        self.tail
    }

    fn latency_frames(&self) -> u64 {
        256
    }
}
