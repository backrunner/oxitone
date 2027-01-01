//! Driven ZDF-OTA state-variable filter with charge-conserving integrators, at 4x.
use crate::effects::{
    controls::{Control as C, Controls},
    oversample::{Oversampler4x, LATENCY_4X},
};
use oxitone_dsp::ftz::flush_denormal_f64;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::{collections::BTreeMap, sync::OnceLock};

/// The drive stage and the resonance loop both create harmonics, so they share one 4x band.
const OVERSAMPLE: f64 = 4.;

const TABLE: [C; 5] = [
    C::choice("mode", "Mode (LP/HP/BP/Notch)", 3., 0.),
    C::hz("cutoffHz", "Cutoff", 20., 20000., 1800.),
    C::linear("resonance", "Resonance", 0., 1., 0.25),
    C::db("driveDb", "Drive", 0., 30., 6.),
    C::db("outputDb", "Output", -30., 12., 0.),
];
pub struct NonlinearFilterPlugin;
impl Plugin for NonlinearFilterPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.nonlinear-filter",
            &TABLE,
            PluginCapabilities::default(),
        )
    }
    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(Instance::new(host.sample_rate, host.max_block_size))
    }
    fn try_create_configured(
        &self,
        host: &HostContext,
        parameters: &BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
    ) -> Result<Box<dyn PluginInstance>, oxitone_core::OxitoneError> {
        crate::effects::reject_state(state)?;
        let mut instance = Instance::new(host.sample_rate, host.max_block_size);
        for c in &mut instance.controls {
            c.snap_map(parameters);
        }
        Ok(Box::new(instance))
    }
}
struct Instance {
    rate: f64,
    controls: [Controls<5>; 2],
    os: [Oversampler4x; 2],
    max_block: usize,
    state: [[f64; 2]; 2],
}
impl Instance {
    fn new(rate: f64, block: u32) -> Self {
        let max_block = (block as usize).max(1);
        Self {
            rate,
            controls: std::array::from_fn(|_| Controls::new(&TABLE, rate * OVERSAMPLE)),
            os: std::array::from_fn(|_| Oversampler4x::new(max_block)),
            max_block,
            state: [[0.; 2]; 2],
        }
    }
}
impl PluginInstance for Instance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }
    fn prepare(&mut self, rate: f64, block: u32) {
        let max_block = (block as usize).max(1);
        self.rate = rate;
        for c in &mut self.controls {
            c.set_rate(rate * OVERSAMPLE);
        }
        self.os = std::array::from_fn(|_| Oversampler4x::new(max_block));
        self.max_block = max_block;
        self.reset();
    }
    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        let rate = self.rate * OVERSAMPLE;
        for ch in 0..2 {
            let controls = &mut self.controls[ch];
            controls.events(ctx.parameter_events);
            let state = &mut self.state[ch];
            let mut offset = 0;
            while offset < ctx.frames {
                let chunk = (ctx.frames - offset).min(self.max_block);
                let output = self.os[ch].process(
                    &ctx.inputs[ch][offset..offset + chunk],
                    true,
                    &mut |band| {
                        let settled = controls.is_settled();
                        let mut mode = 0u8;
                        let mut g = 0.0f64;
                        let mut k = 0.0f64;
                        let mut inv_denom = 1.0f64;
                        let mut drive = 1.0f64;
                        let mut out_gain = 1.0f64;
                        if settled {
                            let v = *controls.current();
                            mode = v[0] as u8;
                            g = (std::f64::consts::PI * v[1].min(rate * 0.225) / rate).tan();
                            k = 2. - 1.94 * v[2];
                            inv_denom = 1. / (1. + g * (g + k));
                            drive = 10f64.powf(v[3] / 20.);
                            out_gain = 10f64.powf(v[4] / 20.);
                        }
                        for x in band {
                            if !settled {
                                let v = controls.next();
                                mode = v[0] as u8;
                                g = (std::f64::consts::PI * v[1].min(rate * 0.225) / rate).tan();
                                k = 2. - 1.94 * v[2];
                                inv_denom = 1. / (1. + g * (g + k));
                                drive = 10f64.powf(v[3] / 20.);
                                out_gain = 10f64.powf(v[4] / 20.);
                            }
                            let raw = if x.is_finite() { *x as f64 } else { 0.0 };
                            let input = (raw * drive).tanh();
                            let rhs = state[0] + g * (input - state[1]);
                            let a_lin = 1.0 + g * g;
                            let gk = g * k;
                            let mut b = rhs * inv_denom;
                            for _ in 0..2 {
                                let tb = b.tanh();
                                let f = a_lin * b + gk * tb - rhs;
                                let df = a_lin + gk * (1.0 - tb * tb);
                                b -= f / df;
                            }
                            let tb = b.tanh();
                            let l = state[1] + g * b;
                            state[0] = flush_denormal_f64(2.0 * b - state[0]);
                            state[1] = flush_denormal_f64(2.0 * l - state[1]);
                            let h = input - k * tb - l;
                            let y = match mode {
                                1 => h,
                                2 => k.max(0.25) * tb,
                                3 => h + l,
                                _ => l,
                            };
                            *x = (y * out_gain) as f32;
                        }
                    },
                );
                ctx.outputs[ch][offset..offset + chunk].copy_from_slice(output);
                offset += chunk;
            }
        }
    }
    fn reset(&mut self) {
        self.state = [[0.; 2]; 2];
        for c in &mut self.controls {
            c.reset();
        }
        for o in &mut self.os {
            o.reset();
        }
    }
    fn tail_frames(&self) -> u64 {
        0
    }
    fn latency_frames(&self) -> u64 {
        LATENCY_4X as u64
    }
}
