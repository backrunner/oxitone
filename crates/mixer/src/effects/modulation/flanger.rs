use crate::effects::{
    controls::{Control as C, Controls},
    fractional::FractionalDelay,
};
use oxitone_dsp::gain_pan::stereo_to_mono;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;
const TABLE: [C; 5] = [
    C::hz("rateHz", "Rate", 0.01, 10., 0.25),
    C::log("delayMs", "Delay", 0.2, 10., 2.),
    C::linear("depthMs", "Depth", 0., 10., 2.),
    C::linear("feedback", "Feedback", -0.95, 0.95, 0.35),
    C::linear("stereo", "Stereo Phase", 0., 1., 0.5),
];
pub struct FlangerPlugin;
impl Plugin for FlangerPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.flanger",
            &TABLE,
            PluginCapabilities {
                reports_tail: true,
                sidechain_input: false,
                ..Default::default()
            },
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
    controls: Controls<5>,
    lines: [FractionalDelay; 2],
    phase: f64,
    tail: u64,
}
impl Instance {
    fn new(rate: f64) -> Self {
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            lines: std::array::from_fn(|_| FractionalDelay::new((rate * 0.022) as usize + 4)),
            phase: 0.,
            tail: 0,
        }
    }
}
impl PluginInstance for Instance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }
    fn prepare(&mut self, rate: f64, _: u32) {
        self.rate = rate;
        self.controls.set_rate(rate);
        self.lines = std::array::from_fn(|_| FractionalDelay::new((rate * 0.022) as usize + 4));
        self.reset();
    }
    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        for n in 0..ctx.frames {
            let v = self.controls.next();
            self.phase = (self.phase + v[0] / self.rate).fract();
            let mut active = false;
            for ch in 0..2 {
                let lfo = (std::f64::consts::TAU * (self.phase + ch as f64 * v[4] * 0.5)).sin();
                let delay = (v[1] + v[2] * (lfo + 1.) * 0.5) * 0.001 * self.rate;
                let y = self.lines[ch].read(delay);
                let raw = ctx.inputs[ch][n];
                let x = if raw.is_finite() { raw } else { 0.0 };
                self.lines[ch].push((f64::from(x) + f64::from(y) * v[3]) as f32);
                // Standard feed-forward comb at full insert mix, host can blend further.
                ctx.outputs[ch][n] = stereo_to_mono(x, y);
                active |= x.abs() > 1e-9;
            }
            self.tail = if active {
                (self.rate * 5.) as u64
            } else {
                self.tail.saturating_sub(1)
            };
        }
    }
    fn reset(&mut self) {
        for l in &mut self.lines {
            l.reset();
        }
        self.controls.reset();
        self.phase = 0.;
        self.tail = 0;
    }
    fn tail_frames(&self) -> u64 {
        self.tail
    }
    fn latency_frames(&self) -> u64 {
        0
    }
}
