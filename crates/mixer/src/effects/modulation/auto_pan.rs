//! Tempo-synced / free stereo auto-pan and tremolo with bass bypass protection.
use crate::effects::controls::{Control as C, Controls};
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

const TABLE: [C; 7] = [
    C::beats("rateBeats", "Rate (beats)", 0.0625, 16., 1.),
    C::seconds("rateSeconds", "Rate (seconds)", 0.02, 10., 0.5),
    C::linear("depth", "Depth", 0., 1., 0.65),
    C::linear("stereoPhase", "Stereo Phase", 0., 1., 0.5),
    C::choice("shape", "Wave Shape", 3., 0.),
    C::hz("bassBypassHz", "Bass Bypass", 20., 500., 120.),
    C::db("outputDb", "Output", -24., 12., 0.),
];

pub struct AutoPanPlugin;
impl Plugin for AutoPanPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.auto-pan",
            &TABLE,
            PluginCapabilities {
                transport_aware: true,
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
    controls: Controls<7>,
    phase: f64,
    mod_gain: [f64; 2],
    low: [f64; 2],
}

impl Instance {
    fn new(rate: f64) -> Self {
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            phase: 0.,
            mod_gain: [1.; 2],
            low: [0.; 2],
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
        self.reset();
    }
    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        let smooth_c = 1. - (-1. / (0.0015 * self.rate)).exp();
        let beat_step = ctx
            .transport
            .and_then(|t| t.beat_lock_window())
            .filter(|&(_, _, rb)| rb > 0.0 && ctx.frames > 0)
            .map(|(s, e, rb)| (s, (e - s) / ctx.frames as f64, rb));
        for n in 0..ctx.frames {
            if let Some((beat_start, per_frame, rate_beats)) = beat_step {
                self.phase = ((beat_start + n as f64 * per_frame) / rate_beats).rem_euclid(1.0);
            }
            let v = self.controls.next();
            let lp_c = 1. - (-std::f64::consts::TAU * v[5] / self.rate).exp();
            let out_g = crate::effects::db_to_linear(v[6]);
            let shape = v[4].round() as u8;
            for ch in 0..2 {
                let p = (self.phase + ch as f64 * v[3]).fract();
                let wave = match shape {
                    1 => 1. - (2. * p - 1.).abs(),
                    2 => 1. - p,
                    3 => {
                        if p < 0.5 {
                            1.
                        } else {
                            0.
                        }
                    }
                    _ => 0.5 + 0.5 * (std::f64::consts::TAU * p).sin(),
                };
                let target_mod = 1. - v[2] * (1. - wave);
                self.mod_gain[ch] += (target_mod - self.mod_gain[ch]) * smooth_c;
                if (target_mod - self.mod_gain[ch]).abs() < 1e-12 {
                    self.mod_gain[ch] = target_mod;
                }
                let raw = ctx.inputs[ch][n];
                let x = if raw.is_finite() { raw as f64 } else { 0.0 };
                self.low[ch] += lp_c * (x - self.low[ch]);
                if self.low[ch].abs() < 1e-20 {
                    self.low[ch] = 0.;
                }
                let bp_mix = (v[5] - 20.0).clamp(0.0, 1.0);
                let y_full = x * self.mod_gain[ch];
                let y = if bp_mix <= 0.0 {
                    y_full
                } else {
                    let y_bp = self.low[ch] + (x - self.low[ch]) * self.mod_gain[ch];
                    y_full + (y_bp - y_full) * bp_mix
                };
                ctx.outputs[ch][n] = y as f32 * out_g;
            }
            if beat_step.is_none() {
                self.phase = (self.phase + 1. / (v[1].max(0.02) * self.rate)) % 1.0;
            }
        }
    }
    fn reset(&mut self) {
        self.controls.reset();
        self.phase = 0.;
        self.mod_gain = [1.; 2];
        self.low = [0.; 2];
    }
    fn tail_frames(&self) -> u64 {
        0
    }
    fn latency_frames(&self) -> u64 {
        0
    }
}
