//! M/S width plus high-band decorrelation. The mid signal is preserved exactly.
use crate::effects::controls::{Control as C, Controls};
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;
const TABLE: [C; 3] = [
    C::linear("width", "Width", 0., 2., 1.),
    C::linear("amount", "Decorrelation", 0., 1., 0.4),
    C::hz("bassMonoHz", "Bass Mono", 20., 1000., 180.),
];
const POLES_48K: [f64; 4] = [0.47, -0.63, 0.81, -0.31];

fn rate_adapted_poles(rate: f64, base: [f64; 4]) -> [f64; 4] {
    if (rate - 48_000.0).abs() < 1e-6 {
        return base;
    }
    base.map(|a48| {
        let t48 = (1.0 - a48) / (1.0 + a48);
        let f0 = (48_000.0 / std::f64::consts::PI) * t48.atan();
        let t = (std::f64::consts::PI * f0.min(rate * 0.48) / rate).tan();
        (1.0 - t) / (1.0 + t)
    })
}

pub struct SpreaderPlugin;
impl Plugin for SpreaderPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.spreader",
            &TABLE,
            PluginCapabilities::default(),
        )
    }
    fn create(&self, h: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(Instance::new(h.sample_rate))
    }
    fn try_create_configured(
        &self,
        h: &HostContext,
        parameters: &std::collections::BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
    ) -> Result<Box<dyn PluginInstance>, oxitone_core::OxitoneError> {
        crate::effects::reject_state(state)?;
        let mut instance = Instance::new(h.sample_rate);
        instance.controls.snap_map(parameters);
        Ok(Box::new(instance))
    }
}
struct Instance {
    rate: f64,
    controls: Controls<3>,
    poles: [f64; 4],
    low: [[f64; 2]; 2],
    allpass: [f64; 4],
}
impl Instance {
    fn new(rate: f64) -> Self {
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            poles: rate_adapted_poles(rate, POLES_48K),
            low: [[0.; 2]; 2],
            allpass: [0.; 4],
        }
    }
}
impl PluginInstance for Instance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }
    fn prepare(&mut self, rate: f64, _: u32) {
        self.rate = rate;
        self.poles = rate_adapted_poles(rate, POLES_48K);
        self.controls.set_rate(rate);
        self.reset();
    }
    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        let poles = self.poles;
        for n in 0..ctx.frames {
            let v = self.controls.next();
            let in0 = if ctx.inputs[0][n].is_finite() {
                ctx.inputs[0][n] as f64
            } else {
                0.0
            };
            let in1 = if ctx.inputs[1][n].is_finite() {
                ctx.inputs[1][n] as f64
            } else {
                0.0
            };
            let mid = (in0 + in1) * 0.5;
            let side = (in0 - in1) * 0.5;
            let coefficient = 1. - (-std::f64::consts::TAU * v[2] / self.rate).exp();
            let mut high = [mid, side];
            for (channel, value) in high.iter_mut().enumerate() {
                for state in &mut self.low[channel] {
                    *state += coefficient * (*value - *state);
                    *value -= *state;
                    if state.abs() < 1e-20 {
                        *state = 0.;
                    }
                }
            }
            let mut decor = high[0];
            for (state, a) in self.allpass.iter_mut().zip(poles) {
                let y = *state - a * decor;
                *state = decor + a * y;
                if state.abs() < 1e-20 {
                    *state = 0.;
                }
                decor = y;
            }
            let side = (high[1] + (decor - high[0]) * v[1] * 0.5) * v[0];
            ctx.outputs[0][n] = (mid + side) as f32;
            ctx.outputs[1][n] = (mid - side) as f32;
        }
    }
    fn reset(&mut self) {
        self.controls.reset();
        self.low = [[0.; 2]; 2];
        self.allpass = [0.; 4];
    }
    fn tail_frames(&self) -> u64 {
        0
    }
    fn latency_frames(&self) -> u64 {
        0
    }
}
