//! Upward density compression and stereo-linked transient shaping.
use crate::effects::controls::{Control as C, Controls};
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;
const TABLE: [C; 6] = [
    C::db("thresholdDb", "Threshold", -60., 0., -24.),
    C::db("upwardDb", "Upward Range", 0., 24., 8.),
    C::log("attackMs", "Attack", 0.1, 100., 5.),
    C::log("releaseMs", "Release", 10., 1000., 120.),
    C::linear("transient", "Transient", -1., 1., 0.),
    C::db("outputDb", "Output", -24., 12., 0.),
];
pub struct CompactorPlugin;
impl Plugin for CompactorPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.compactor",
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
    controls: Controls<6>,
    envelope: f64,
    slow: f64,
    upward_db: f64,
    trans_db: f64,
}
impl Instance {
    fn new(rate: f64) -> Self {
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            envelope: 0.,
            slow: 0.,
            upward_db: 0.,
            trans_db: 0.,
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
        let slow_c = (-1. / (0.04 * self.rate)).exp();
        let trans_atk = (-1. / (0.001 * self.rate)).exp();
        for n in 0..ctx.frames {
            let v = self.controls.next();
            let in0 = if ctx.inputs[0][n].is_finite() {
                ctx.inputs[0][n]
            } else {
                0.0
            };
            let in1 = if ctx.inputs[1][n].is_finite() {
                ctx.inputs[1][n]
            } else {
                0.0
            };
            let peak = in0.abs().max(in1.abs()) as f64;
            let attack = (-1. / (v[2] * 0.001 * self.rate)).exp();
            let release = (-1. / (v[3] * 0.001 * self.rate)).exp();
            self.envelope = peak
                + (self.envelope - peak)
                    * if peak > self.envelope {
                        attack
                    } else {
                        release
                    };
            self.slow = peak + (self.slow - peak) * slow_c;
            let level = 20. * self.envelope.max(1e-12).log10();
            let upward = (v[0] - level).max(0.).min(v[1]) * ((level + 84.) / 18.).clamp(0., 1.);
            let transient =
                (20. * ((peak + 1e-6) / (self.slow + 1e-6)).log10()).clamp(0., 12.) * v[4];
            self.upward_db = upward
                + (self.upward_db - upward)
                    * if upward < self.upward_db {
                        attack
                    } else {
                        release
                    };
            self.trans_db = transient
                + (self.trans_db - transient)
                    * if transient.abs() > self.trans_db.abs() {
                        trans_atk
                    } else {
                        release
                    };
            if self.upward_db.abs() < 1e-12 {
                self.upward_db = 0.;
            }
            if self.trans_db.abs() < 1e-12 {
                self.trans_db = 0.;
            }
            let gain = crate::effects::db_to_linear(self.upward_db + self.trans_db + v[5]);
            ctx.outputs[0][n] = in0 * gain;
            ctx.outputs[1][n] = in1 * gain;
            if self.envelope < 1e-20 {
                self.envelope = 0.;
            }
            if self.slow < 1e-20 {
                self.slow = 0.;
            }
        }
    }
    fn reset(&mut self) {
        self.controls.reset();
        self.envelope = 0.;
        self.slow = 0.;
        self.upward_db = 0.;
        self.trans_db = 0.;
    }
    fn tail_frames(&self) -> u64 {
        0
    }
    fn latency_frames(&self) -> u64 {
        0
    }
}
