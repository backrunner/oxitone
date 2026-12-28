//! Zero-latency low-end focus & push-pull contour: punch/smooth contrast, boost+cut, sub mono.
use crate::effects::{
    controls::{Control as C, Controls},
    crossover::Split,
};
use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_dsp::gain_pan::stereo_width;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

const TABLE: [C; 8] = [
    C::hz("crossoverHz", "Focus Split", 60., 350., 160.),
    C::bipolar("punch", "Smooth / Punch", -1., 1., 0.25),
    C::hz("contourHz", "Contour Freq", 30., 120., 55.),
    C::db("boostDb", "Low Boost", 0., 12., 2.),
    C::db("cutDb", "Mud Cut", 0., 12., 1.5),
    C::linear("monoStrength", "Sub Mono", 0., 1., 0.85),
    C::choice("listenLow", "Solo Low", 1., 0.),
    C::db("outputDb", "Output", -24., 12., 0.),
];

pub struct BassContourPlugin;
impl Plugin for BassContourPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.bass-contour",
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
        instance.split = [
            Split::new(h.sample_rate, instance.controls.target[0]),
            Split::new(h.sample_rate, instance.controls.target[0]),
        ];
        Ok(Box::new(instance))
    }
}

struct Instance {
    rate: f64,
    controls: Controls<8>,
    split: [Split; 2],
    boost_shelf: [BiquadF64; 2],
    cut_peak: [BiquadF64; 2],
    fast: f64,
    slow: f64,
    gain_db: f64,
    tick: u8,
}

impl Instance {
    fn new(rate: f64) -> Self {
        let bc = design(BiquadKind::LowShelf, rate, 55., 0.75, 2.);
        let cc = design(BiquadKind::Peak, rate, 115.5, 1.1, -1.5);
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            split: [Split::new(rate, 160.), Split::new(rate, 160.)],
            boost_shelf: [BiquadF64::new(bc), BiquadF64::new(bc)],
            cut_peak: [BiquadF64::new(cc), BiquadF64::new(cc)],
            fast: -120.,
            slow: -120.,
            gain_db: 0.,
            tick: 0,
        }
    }
}

#[inline]
fn step_env(env: f64, target: f64, attack_ms: f64, release_ms: f64, rate: f64) -> f64 {
    let ms = if target > env { attack_ms } else { release_ms };
    let coeff = (-1. / (ms * 0.001 * rate)).exp();
    target + (env - target) * coeff
}

impl PluginInstance for Instance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }
    fn prepare(&mut self, rate: f64, _: u32) {
        self.rate = rate;
        self.controls.set_rate(rate);
        self.split = [
            Split::new(rate, self.controls.target[0]),
            Split::new(rate, self.controls.target[0]),
        ];
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        let gain_c = (-1. / (0.0015 * self.rate)).exp();
        for n in 0..ctx.frames {
            let v = self.controls.next();
            if self.tick == 0 {
                let bc = design(BiquadKind::LowShelf, self.rate, v[2], 0.75, v[3]);
                let cc = design(
                    BiquadKind::Peak,
                    self.rate,
                    (v[2] * 2.1).min(450.),
                    1.1,
                    -v[4],
                );
                for ch in 0..2 {
                    self.split[ch].update(self.rate, v[0]);
                    self.boost_shelf[ch].set_coeffs(bc);
                    self.cut_peak[ch].set_coeffs(cc);
                }
            }
            self.tick = (self.tick + 1) & 15;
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
            let [low_l, high_l] = self.split[0].next(in_l);
            let [low_r, high_r] = self.split[1].next(in_r);
            let peak = (low_l.abs().max(low_r.abs()) as f64).max(1e-12);
            let lvl_db = 20. * peak.log10();
            let gate = ((lvl_db + 90.) / 24.).clamp(0., 1.);
            self.fast = step_env(self.fast, lvl_db, 2., 80., self.rate);
            self.slow = step_env(self.slow, lvl_db, 25., 160., self.rate);
            let onset = ((self.fast - self.slow) / 10.).clamp(0., 1.);
            let body = ((self.slow - self.fast) / 14.).clamp(0., 1.);
            let punch = v[1];
            let target_db = if punch >= 0. {
                onset * punch * 9.
            } else {
                onset * punch * 9. + body * (-punch) * 4.5
            } * gate;
            self.gain_db = target_db + (self.gain_db - target_db) * gain_c;
            if self.gain_db.abs() < 1e-12 && target_db == 0. {
                self.gain_db = 0.;
            }
            let p_gain = crate::effects::db_to_linear(self.gain_db);
            let pl = self.cut_peak[0].next(self.boost_shelf[0].next(low_l * p_gain));
            let pr = self.cut_peak[1].next(self.boost_shelf[1].next(low_r * p_gain));
            let [out_l, out_r] = stereo_width(f64::from(pl), f64::from(pr), 1. - v[5]);
            let solo = v[6] >= 0.5;
            let out_gain = crate::effects::db_to_linear_f64(v[7]);
            let output = |low: f64, high: f32| {
                let value = if solo { low } else { low + f64::from(high) };
                (value * out_gain) as f32
            };
            ctx.outputs[0][n] = output(out_l, high_l);
            ctx.outputs[1][n] = output(out_r, high_r);
        }
    }

    fn reset(&mut self) {
        self.controls.reset();
        for ch in 0..2 {
            self.split[ch].reset();
            self.boost_shelf[ch].reset();
            self.cut_peak[ch].reset();
        }
        self.fast = -120.;
        self.slow = -120.;
        self.gain_db = 0.;
        self.tick = 0;
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
