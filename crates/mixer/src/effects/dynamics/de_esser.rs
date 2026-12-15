//! Zero-latency split-band / wideband sibilance suppressor with detector listen.
use crate::effects::controls::{Control as C, Controls};
use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

const TABLE: [C; 7] = [
    C::hz("frequencyHz", "Frequency", 1000., 16000., 6500.),
    C::log("q", "Bandwidth (Q)", 0.5, 8., 2.0),
    C::db("thresholdDb", "Threshold", -48., 0., -18.),
    C::db("maxReductionDb", "Max Reduction", 0., 24., 12.),
    C::log("releaseMs", "Release", 5., 300., 40.),
    C::choice("mode", "Mode", 1., 0.),
    C::choice("listen", "Detector Listen", 1., 0.),
];

pub struct DeEsserPlugin;
impl Plugin for DeEsserPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.de-esser",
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
    controls: Controls<7>,
    band: [BiquadF64; 2],
    tick: u8,
    envelope: f64,
    cut_db: f64,
}

impl Instance {
    fn new(rate: f64) -> Self {
        let coeffs = design(BiquadKind::Bandpass, rate, 6500., 2.0, 0.);
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            band: [BiquadF64::new(coeffs), BiquadF64::new(coeffs)],
            tick: 0,
            envelope: 0.,
            cut_db: 0.,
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
        let env_atk = (-1. / (0.0004 * self.rate)).exp();
        let gain_atk = (-1. / (0.0008 * self.rate)).exp();
        for n in 0..ctx.frames {
            let v = self.controls.next();
            if self.tick == 0 {
                let coeffs = design(BiquadKind::Bandpass, self.rate, v[0], v[1], 0.);
                for b in &mut self.band {
                    b.set_coeffs(coeffs);
                }
            }
            self.tick = (self.tick + 1) & 31;
            let in_l = if ctx.inputs[0][n].is_finite() {
                ctx.inputs[0][n]
            } else {
                0.
            };
            let in_r = if ctx.inputs[1][n].is_finite() {
                ctx.inputs[1][n]
            } else {
                0.
            };
            let bp = [self.band[0].next(in_l), self.band[1].next(in_r)];
            let det = bp[0].abs().max(bp[1].abs()) as f64;
            let rel_c = (-1. / (v[4] * 0.001 * self.rate)).exp();
            self.envelope =
                det + (self.envelope - det) * if det > self.envelope { env_atk } else { rel_c };
            if self.envelope < 1e-20 {
                self.envelope = 0.;
            }
            let lvl_db = 20. * self.envelope.max(1e-12).log10();
            let over = (lvl_db - v[2]).max(0.);
            let target_cut = (over * 0.8).min(v[3]);
            self.cut_db = target_cut
                + (self.cut_db - target_cut)
                    * if target_cut > self.cut_db {
                        gain_atk
                    } else {
                        rel_c
                    };
            if self.cut_db < 1e-12 && target_cut == 0. {
                self.cut_db = 0.;
            }
            let g = crate::effects::db_to_linear(-self.cut_db);
            let listen = v[6] >= 0.5;
            let wideband = v[5] >= 0.5;
            for (ch, inp) in [in_l, in_r].into_iter().enumerate() {
                ctx.outputs[ch][n] = if listen {
                    bp[ch]
                } else if wideband {
                    inp * g
                } else {
                    inp - bp[ch] * (1. - g)
                };
            }
        }
    }
    fn reset(&mut self) {
        self.controls.reset();
        for b in &mut self.band {
            b.reset();
        }
        self.tick = 0;
        self.envelope = 0.;
        self.cut_db = 0.;
    }
    fn tail_frames(&self) -> u64 {
        0
    }
    fn latency_frames(&self) -> u64 {
        0
    }
}
