//! 3-band LR4 phase-compensated transient and sustain shaper with optional soft clip.
use crate::effects::{
    controls::{Control as C, Controls},
    crossover::Crossover,
};
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

const TABLE: [C; 12] = [
    C::hz("lowHz", "Low Split", 50., 500., 150.),
    C::hz("highHz", "High Split", 1000., 10000., 3000.),
    C::db("lowAttackDb", "Low Attack", -18., 18., 0.),
    C::db("lowSustainDb", "Low Sustain", -18., 18., 0.),
    C::db("midAttackDb", "Mid Attack", -18., 18., 0.),
    C::db("midSustainDb", "Mid Sustain", -18., 18., 0.),
    C::db("highAttackDb", "High Attack", -18., 18., 0.),
    C::db("highSustainDb", "High Sustain", -18., 18., 0.),
    C::log("attackMs", "Attack Speed", 0.5, 50., 5.),
    C::log("releaseMs", "Release", 10., 1000., 140.),
    C::choice("clip", "Soft Clip", 1., 0.),
    C::db("outputDb", "Output", -24., 12., 0.),
];

pub struct MultibandTransientPlugin;
impl Plugin for MultibandTransientPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.multiband-transient",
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
        instance.split = std::array::from_fn(|_| {
            Crossover::new(
                h.sample_rate,
                instance.controls.target[0],
                instance.controls.target[1],
            )
        });
        instance.split_hz = [
            instance.controls.target[0].min(instance.controls.target[1] * 0.8),
            instance.controls.target[1],
        ];
        Ok(Box::new(instance))
    }
}

struct Instance {
    rate: f64,
    controls: Controls<12>,
    split: [Crossover; 2],
    fast: [f64; 3],
    slow_atk: [f64; 3],
    long_rel: [f64; 3],
    gain_db: [f64; 3],
    split_hz: [f64; 2],
    adaa: [(f64, f64); 2],
    clip_active: bool,
    tick: u8,
}

impl Instance {
    fn new(rate: f64) -> Self {
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            split: std::array::from_fn(|_| Crossover::new(rate, 150., 3000.)),
            fast: [-120.; 3],
            slow_atk: [-120.; 3],
            long_rel: [-120.; 3],
            gain_db: [0.; 3],
            split_hz: [150., 3000.],
            adaa: [(0., 0.); 2],
            clip_active: false,
            tick: 0,
        }
    }
}

#[inline(always)]
fn env_coeff(ms: f64, rate: f64) -> f64 {
    (-1. / (ms.max(0.05) * 0.001 * rate)).exp()
}

#[inline(always)]
fn step_env_coeff(env: f64, target: f64, atk_c: f64, rel_c: f64) -> f64 {
    let coeff = if target > env { atk_c } else { rel_c };
    target + (env - target) * coeff
}

impl PluginInstance for Instance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }

    fn prepare(&mut self, rate: f64, _: u32) {
        self.rate = rate;
        self.controls.set_rate(rate);
        self.split = std::array::from_fn(|_| {
            Crossover::new(rate, self.controls.target[0], self.controls.target[1])
        });
        self.split_hz = [
            self.controls.target[0].min(self.controls.target[1] * 0.8),
            self.controls.target[1],
        ];
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        let gain_c = (-1. / (0.0015 * self.rate)).exp();
        let settled = self.controls.is_settled();
        let mut v = *self.controls.current();
        let mut c_fast_atk = env_coeff(v[8] * 0.2, self.rate);
        let mut c_slow_atk = env_coeff(v[8] * 4.0, self.rate);
        let mut c_rel = env_coeff(v[9], self.rate);
        let mut c_long_rel = env_coeff(v[9] * 3.5, self.rate);
        let mut out_lin = crate::effects::db_to_linear(v[11]);
        if settled {
            let low_hz = v[0].min(v[1] * 0.8);
            if self.split_hz[0] != low_hz || self.split_hz[1] != v[1] {
                self.split_hz = [low_hz, v[1]];
                for split in &mut self.split {
                    split.update(self.rate, low_hz, v[1]);
                }
            }
            self.tick = (self.tick.wrapping_add(ctx.frames as u8)) & 31;
        }
        for n in 0..ctx.frames {
            if !settled {
                v = self.controls.next();
                if self.tick == 0 {
                    let low_hz = v[0].min(v[1] * 0.8);
                    self.split_hz = [low_hz, v[1]];
                    for split in &mut self.split {
                        split.update(self.rate, low_hz, v[1]);
                    }
                }
                self.tick = (self.tick + 1) & 31;
                c_fast_atk = env_coeff(v[8] * 0.2, self.rate);
                c_slow_atk = env_coeff(v[8] * 4.0, self.rate);
                c_rel = env_coeff(v[9], self.rate);
                c_long_rel = env_coeff(v[9] * 3.5, self.rate);
                out_lin = crate::effects::db_to_linear(v[11]);
            }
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
            let bands_l = self.split[0].next(in_l);
            let bands_r = self.split[1].next(in_r);
            let out_db = v[11];
            let mut sum_l = 0.0f32;
            let mut sum_r = 0.0f32;
            for b in 0..3 {
                let peak = (bands_l[b].abs().max(bands_r[b].abs()) as f64).max(1e-12);
                let lvl_db = 20. * peak.log10();
                let gate = ((lvl_db + 96.) / 24.).clamp(0., 1.);
                self.fast[b] = step_env_coeff(self.fast[b], lvl_db, c_fast_atk, c_rel);
                self.slow_atk[b] = step_env_coeff(self.slow_atk[b], lvl_db, c_slow_atk, c_rel);
                self.long_rel[b] = step_env_coeff(self.long_rel[b], lvl_db, c_fast_atk, c_long_rel);
                let onset = ((self.fast[b] - self.slow_atk[b]) / 12.).clamp(0., 1.);
                let sustain = ((self.long_rel[b] - self.fast[b]) / 12.).clamp(0., 1.);
                let target_db = (onset * v[2 + b * 2] + sustain * v[3 + b * 2]) * gate;
                self.gain_db[b] = target_db + (self.gain_db[b] - target_db) * gain_c;
                if self.gain_db[b].abs() < 1e-12 && target_db == 0. {
                    self.gain_db[b] = 0.;
                }
                let gain = if self.gain_db[b] == 0.0 {
                    out_lin
                } else {
                    crate::effects::db_to_linear(self.gain_db[b] + out_db)
                };
                sum_l += bands_l[b] * gain;
                sum_r += bands_r[b] * gain;
            }
            let clip = v[10] >= 0.5;
            for (ch, y) in [sum_l, sum_r].into_iter().enumerate() {
                ctx.outputs[ch][n] = if clip {
                    if !self.clip_active {
                        let xf = f64::from(y);
                        self.adaa[ch] = (
                            xf,
                            super::transient_shaper::knee_soft_clip_antideriv(xf, 0.80),
                        );
                    }
                    super::transient_shaper::adaa1_soft_clip(y, 0.80, &mut self.adaa[ch])
                } else {
                    self.adaa[ch] = (0., 0.);
                    y
                };
            }
            self.clip_active = clip;
        }
    }

    fn reset(&mut self) {
        self.controls.reset();
        for split in &mut self.split {
            split.reset();
        }
        self.fast = [-120.; 3];
        self.slow_atk = [-120.; 3];
        self.long_rel = [-120.; 3];
        self.gain_db = [0.; 3];
        self.split_hz = [f64::NAN, f64::NAN];
        self.adaa = [(0., 0.); 2];
        self.clip_active = false;
        self.tick = 0;
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
