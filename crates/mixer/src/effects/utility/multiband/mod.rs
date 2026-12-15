//! Three complementary bands with bounded stereo-linked upward/downward dynamics.
//! Residual splits reconstruct the dry input at unity gain without crossover phase cancellation.

mod descriptor;

use oxitone_dsp::{ftz::flush_denormal_f64, gain_pan::OnePoleSmoother};
use oxitone_graph::{HostContext, Plugin, PluginDescriptor, PluginInstance, ProcessContext};

use crate::effects::db_to_linear;
use descriptor::{multiband_descriptor, IDS, LIMITS};

pub struct MultibandPlugin;

impl Plugin for MultibandPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        multiband_descriptor()
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(Instance::new(host.sample_rate))
    }

    fn try_create_configured(
        &self,
        host: &HostContext,
        parameters: &std::collections::BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
    ) -> Result<Box<dyn PluginInstance>, oxitone_core::OxitoneError> {
        crate::effects::reject_state(state)?;
        let mut instance = Instance::new(host.sample_rate);
        for (id, &val) in parameters {
            instance.set_parameter(id, val);
        }
        instance.reset();
        Ok(Box::new(instance))
    }
}

struct Instance {
    rate: f64,
    values: [f64; 13],
    split: [[f64; 2]; 2],
    envelope: [f64; 3],
    gain: [f64; 3],
    depth: OnePoleSmoother,
    output: OnePoleSmoother,
}

impl Instance {
    fn new(rate: f64) -> Self {
        let mut depth = OnePoleSmoother::new(rate, 5.);
        depth.snap(0.5);
        let mut output = OnePoleSmoother::new(rate, 5.);
        output.snap(1.);
        Self {
            rate,
            values: [
                0.5, 12., 4., -18., -36., 3., 90., 180., 2500., 0., 0., 0., 0.,
            ],
            split: [[0.; 2]; 2],
            envelope: [0.; 3],
            gain: [1.; 3],
            depth,
            output,
        }
    }

    fn set_parameter(&mut self, id: &str, value: f64) {
        if !value.is_finite() {
            return;
        }
        if let Some(i) = IDS.iter().position(|s| *s == id) {
            self.values[i] = value.clamp(LIMITS[i].0, LIMITS[i].1);
            if i == 0 {
                self.depth.set_target(self.values[0] as f32);
            }
            if i == 12 {
                self.output.set_target(db_to_linear(self.values[12]));
            }
        }
    }
}

impl PluginInstance for Instance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }

    fn prepare(&mut self, rate: f64, _: u32) {
        self.rate = rate;
        self.depth = OnePoleSmoother::new(rate, 5.);
        self.output = OnePoleSmoother::new(rate, 5.);
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        for event in ctx.parameter_events {
            self.set_parameter(event.parameter_id, event.value);
        }
        let v = self.values;
        let low = 1. - (-std::f64::consts::TAU * v[7] / self.rate).exp();
        let high = 1. - (-std::f64::consts::TAU * v[8] / self.rate).exp();
        let attack = (-1. / (v[5] * 0.001 * self.rate)).exp();
        let release = (-1. / (v[6] * 0.001 * self.rate)).exp();
        let trim = [
            f64::from(db_to_linear(v[9])),
            f64::from(db_to_linear(v[10])),
            f64::from(db_to_linear(v[11])),
        ];
        for n in 0..ctx.frames {
            let mut bands = [[0.0f64; 3]; 2];
            for (ch, b) in bands.iter_mut().enumerate() {
                let raw = ctx.inputs[ch][n];
                let x = if raw.is_finite() { f64::from(raw) } else { 0.0 };
                self.split[ch][0] =
                    flush_denormal_f64(self.split[ch][0] + low * (x - self.split[ch][0]));
                let upper = x - self.split[ch][0];
                self.split[ch][1] =
                    flush_denormal_f64(self.split[ch][1] + high * (upper - self.split[ch][1]));
                *b = [
                    self.split[ch][0],
                    self.split[ch][1],
                    upper - self.split[ch][1],
                ];
            }
            let depth = f64::from(self.depth.next_sample());
            let output = f64::from(self.output.next_sample());
            for b in 0..3 {
                let peak = bands[0][b].abs().max(bands[1][b].abs());
                let c = if peak > self.envelope[b] {
                    attack
                } else {
                    release
                };
                self.envelope[b] = flush_denormal_f64(peak + (self.envelope[b] - peak) * c);
                let level = 20. * self.envelope[b].max(1e-12).log10();
                let down = -(level - v[3]).max(0.) * (1. - 1. / v[2]);
                let up = (v[4] - level).max(0.).min(v[1]) * ((level + 72.) / 12.).clamp(0., 1.);
                let target = 10f64.powf((down + up) * depth / 20.0) * (1. + (trim[b] - 1.) * depth);
                let c = if target < self.gain[b] {
                    attack
                } else {
                    release
                };
                self.gain[b] = target + (self.gain[b] - target) * c;
            }
            for ch in 0..2 {
                let sum = bands[ch][0] * self.gain[0]
                    + bands[ch][1] * self.gain[1]
                    + bands[ch][2] * self.gain[2];
                ctx.outputs[ch][n] = (sum * output) as f32;
            }
        }
    }

    fn reset(&mut self) {
        self.split = [[0.; 2]; 2];
        self.envelope = [0.; 3];
        self.gain = [1.; 3];
        self.depth.snap(self.values[0] as f32);
        self.output.snap(db_to_linear(self.values[12]));
    }

    fn latency_frames(&self) -> u64 {
        0
    }

    fn tail_frames(&self) -> u64 {
        0
    }
}
