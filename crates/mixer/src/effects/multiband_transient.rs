//! 3-band LR4 phase-compensated transient and sustain shaper with optional soft clip.
use super::{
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
        D.get_or_init(|| {
            super::descriptor(
                "oxitone.multiband-transient",
                TABLE.map(C::spec).to_vec(),
                PluginCapabilities::default(),
            )
        })
    }
    fn create(&self, h: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(Instance::new(h.sample_rate))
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
            tick: 0,
        }
    }
}

#[inline]
fn step_env(env: f64, target: f64, attack_ms: f64, release_ms: f64, rate: f64) -> f64 {
    let ms = if target > env { attack_ms } else { release_ms };
    let coeff = (-1. / (ms.max(0.05) * 0.001 * rate)).exp();
    target + (env - target) * coeff
}

impl PluginInstance for Instance {
    fn prepare(&mut self, rate: f64, _: u32) {
        self.rate = rate;
        self.controls.set_rate(rate);
        self.split = std::array::from_fn(|_| {
            Crossover::new(rate, self.controls.target[0], self.controls.target[1])
        });
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        let gain_c = (-1. / (0.0015 * self.rate)).exp();
        for n in 0..ctx.frames {
            let v = self.controls.next();
            if self.tick == 0 {
                let low_hz = v[0].min(v[1] * 0.8);
                for split in &mut self.split {
                    split.update(self.rate, low_hz, v[1]);
                }
            }
            self.tick = (self.tick + 1) & 31;
            let bands_l = self.split[0].next(ctx.inputs[0][n]);
            let bands_r = self.split[1].next(ctx.inputs[1][n]);
            let out_db = v[11];
            let mut sum_l = 0.0f32;
            let mut sum_r = 0.0f32;
            for b in 0..3 {
                let peak = (bands_l[b].abs().max(bands_r[b].abs()) as f64).max(1e-12);
                let lvl_db = 20. * peak.log10();
                let gate = ((lvl_db + 96.) / 24.).clamp(0., 1.);
                self.fast[b] = step_env(self.fast[b], lvl_db, v[8] * 0.2, v[9], self.rate);
                self.slow_atk[b] = step_env(self.slow_atk[b], lvl_db, v[8] * 4.0, v[9], self.rate);
                self.long_rel[b] =
                    step_env(self.long_rel[b], lvl_db, v[8] * 0.2, v[9] * 3.5, self.rate);
                let onset = ((self.fast[b] - self.slow_atk[b]) / 12.).clamp(0., 1.);
                let sustain = ((self.long_rel[b] - self.fast[b]) / 12.).clamp(0., 1.);
                let target_db = (onset * v[2 + b * 2] + sustain * v[3 + b * 2]) * gate;
                self.gain_db[b] = target_db + (self.gain_db[b] - target_db) * gain_c;
                if self.gain_db[b].abs() < 1e-12 && target_db == 0. {
                    self.gain_db[b] = 0.;
                }
                let gain = super::db_to_linear(self.gain_db[b] + out_db);
                sum_l += bands_l[b] * gain;
                sum_r += bands_r[b] * gain;
            }
            let clip = v[10] >= 0.5;
            for (ch, mut y) in [sum_l, sum_r].into_iter().enumerate() {
                if clip && y.abs() > 0.8 {
                    y = y.signum() * (0.8 + 0.2 * ((y.abs() - 0.8) / 0.2).tanh());
                }
                ctx.outputs[ch][n] = y;
            }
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
        self.tick = 0;
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
