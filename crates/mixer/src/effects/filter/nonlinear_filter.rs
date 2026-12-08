//! Driven TPT state-variable filter with bounded nonlinear integrator memory, at 2x.
use crate::effects::{
    controls::{Control as C, Controls},
    oversample::Oversampler2x,
};
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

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
}
struct Instance {
    rate: f64,
    controls: [Controls<5>; 2],
    os: [Oversampler2x; 2],
    max_block: usize,
    state: [[f64; 2]; 2],
}
impl Instance {
    fn new(rate: f64, block: u32) -> Self {
        let max_block = (block as usize).max(1);
        Self {
            rate,
            controls: std::array::from_fn(|_| Controls::new(&TABLE, rate * 2.)),
            os: std::array::from_fn(|_| Oversampler2x::new(max_block)),
            max_block,
            state: [[0.; 2]; 2],
        }
    }
}
impl PluginInstance for Instance {
    fn prepare(&mut self, rate: f64, block: u32) {
        let max_block = (block as usize).max(1);
        self.rate = rate;
        for c in &mut self.controls {
            c.set_rate(rate * 2.);
        }
        self.os = std::array::from_fn(|_| Oversampler2x::new(max_block));
        self.max_block = max_block;
        self.reset();
    }
    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        let rate = self.rate * 2.;
        for ch in 0..2 {
            let controls = &mut self.controls[ch];
            controls.events(ctx.parameter_events);
            let state = &mut self.state[ch];
            let mut offset = 0;
            while offset < ctx.frames {
                let chunk = (ctx.frames - offset).min(self.max_block);
                let output = self.os[ch].process_roundtrip(
                    &ctx.inputs[ch][offset..offset + chunk],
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
                            let input = (*x as f64 * drive).tanh();
                            let b = (state[0] + g * (input - state[1])) * inv_denom;
                            let l = state[1] + g * b;
                            let s0 = (2. * b - state[0]).tanh();
                            let s1 = (2. * l - state[1]).tanh();
                            state[0] = if s0.abs() < 1e-20 { 0. } else { s0 };
                            state[1] = if s1.abs() < 1e-20 { 0. } else { s1 };
                            let h = input - k * b - l;
                            let y = match mode {
                                1 => h,
                                2 => b,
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
        crate::effects::oversample::LATENCY_2X as u64
    }
}
