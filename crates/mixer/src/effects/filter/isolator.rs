//! `oxitone.isolator` — three-band Linkwitz-Riley (24 dB/oct) frequency
//! isolator with per-band gain, click-free band kills, and simultaneous
//! 24 dB/oct low-cut / high-cut filters. Zero latency.

use std::sync::OnceLock;

use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};

use crate::effects::controls::{Control as C, Controls};
use crate::effects::crossover::Crossover;
use crate::effects::db_to_linear;

const TABLE: [C; 11] = [
    C::hz("lowHz", "Low Crossover", 60., 600., 220.),
    C::hz("highHz", "High Crossover", 1000., 10000., 2800.),
    C::db("lowGainDb", "Low Gain", -48., 12., 0.),
    C::db("midGainDb", "Mid Gain", -48., 12., 0.),
    C::db("highGainDb", "High Gain", -48., 12., 0.),
    C::choice("lowKill", "Low Kill", 1., 0.),
    C::choice("midKill", "Mid Kill", 1., 0.),
    C::choice("highKill", "High Kill", 1., 0.),
    C::hz("highpassHz", "Low Cut", 20., 2000., 20.),
    C::hz("lowpassHz", "High Cut", 1000., 20000., 20000.),
    C::db("outputDb", "Output", -24., 12., 0.),
];

pub struct IsolatorPlugin;

impl Plugin for IsolatorPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.isolator",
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
        instance.last_hz = [-1.; 4];
        let t = instance.controls.target;
        instance.update_filters(t[0], t[1], t[8], t[9]);
        instance.reset();
        Ok(Box::new(instance))
    }
}

struct Instance {
    rate: f64,
    controls: Controls<11>,
    split: [Crossover; 2],
    hp: [[BiquadF64; 2]; 2],
    lp: [[BiquadF64; 2]; 2],
    kill_mul: [f32; 3],
    kill_coeff: f32,
    last_hz: [f64; 4],
    tick: u8,
}

impl Instance {
    fn new(rate: f64) -> Self {
        let low = TABLE[0].default;
        let high = TABLE[1].default;
        let hp_hz = TABLE[8].default;
        let lp_hz = TABLE[9].default;
        let hp_c = design(
            BiquadKind::Highpass,
            rate,
            hp_hz.min(rate * 0.45),
            std::f64::consts::FRAC_1_SQRT_2,
            0.,
        );
        let lp_c = design(
            BiquadKind::Lowpass,
            rate,
            lp_hz.min(rate * 0.45),
            std::f64::consts::FRAC_1_SQRT_2,
            0.,
        );
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            split: [
                Crossover::new(rate, low, high),
                Crossover::new(rate, low, high),
            ],
            hp: std::array::from_fn(|_| std::array::from_fn(|_| BiquadF64::new(hp_c))),
            lp: std::array::from_fn(|_| std::array::from_fn(|_| BiquadF64::new(lp_c))),
            kill_mul: [1.; 3],
            kill_coeff: (1. - (-1. / (0.005 * rate)).exp()) as f32,
            last_hz: [low, high, hp_hz, lp_hz],
            tick: 0,
        }
    }

    fn update_filters(&mut self, low: f64, high: f64, hp_hz: f64, lp_hz: f64) {
        let lo = low.min(high * 0.8);
        let hi = high.max(lo * 1.25);
        if (lo - self.last_hz[0]).abs() > 1e-3 || (hi - self.last_hz[1]).abs() > 1e-3 {
            for s in &mut self.split {
                s.update(self.rate, lo, hi);
            }
            self.last_hz[0] = lo;
            self.last_hz[1] = hi;
        }
        if (hp_hz - self.last_hz[2]).abs() > 1e-3 {
            let c = design(
                BiquadKind::Highpass,
                self.rate,
                hp_hz.min(self.rate * 0.45),
                std::f64::consts::FRAC_1_SQRT_2,
                0.,
            );
            for ch in &mut self.hp {
                for b in ch {
                    b.set_coeffs(c);
                }
            }
            self.last_hz[2] = hp_hz;
        }
        if (lp_hz - self.last_hz[3]).abs() > 1e-3 {
            let c = design(
                BiquadKind::Lowpass,
                self.rate,
                lp_hz.min(self.rate * 0.45),
                std::f64::consts::FRAC_1_SQRT_2,
                0.,
            );
            for ch in &mut self.lp {
                for b in ch {
                    b.set_coeffs(c);
                }
            }
            self.last_hz[3] = lp_hz;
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
        self.kill_coeff = (1. - (-1. / (0.005 * rate)).exp()) as f32;
        self.last_hz = [-1.; 4];
        let t = self.controls.target;
        self.update_filters(t[0], t[1], t[8], t[9]);
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        for n in 0..ctx.frames {
            let v = self.controls.next();
            if (self.tick & 15) == 0 {
                self.update_filters(v[0], v[1], v[8], v[9]);
            }
            self.tick = self.tick.wrapping_add(1);

            for b in 0..3 {
                let target = if v[5 + b] >= 0.5 { 0.0f32 } else { 1.0f32 };
                let d = target - self.kill_mul[b];
                self.kill_mul[b] = if d.abs() < 1e-6 {
                    target
                } else {
                    self.kill_mul[b] + d * self.kill_coeff
                };
            }

            let gains = [
                db_to_linear(v[2]) * self.kill_mul[0],
                db_to_linear(v[3]) * self.kill_mul[1],
                db_to_linear(v[4]) * self.kill_mul[2],
            ];
            let hp_mix = ((v[8] - 20.0) / 2.0).clamp(0.0, 1.0) as f32;
            let lp_mix = ((20_000.0 - v[9]) / 500.0).clamp(0.0, 1.0) as f32;
            let out_gain = db_to_linear(v[10]);

            for ch in 0..2 {
                let raw = ctx.inputs[ch][n];
                let mut x = if raw.is_finite() { raw } else { 0.0 };
                let hp0 = self.hp[ch][0].next(x);
                let hp_y = self.hp[ch][1].next(hp0);
                if hp_mix > 0.0 {
                    x = if hp_mix >= 1.0 {
                        hp_y
                    } else {
                        x + (hp_y - x) * hp_mix
                    };
                }
                let lp0 = self.lp[ch][0].next(x);
                let lp_y = self.lp[ch][1].next(lp0);
                if lp_mix > 0.0 {
                    x = if lp_mix >= 1.0 {
                        lp_y
                    } else {
                        x + (lp_y - x) * lp_mix
                    };
                }
                let [lo, mid, hi] = self.split[ch].next(x);
                ctx.outputs[ch][n] = (lo * gains[0] + mid * gains[1] + hi * gains[2]) * out_gain;
            }
        }
    }

    fn reset(&mut self) {
        self.controls.reset();
        for s in &mut self.split {
            s.reset();
        }
        for ch in 0..2 {
            for b in 0..2 {
                self.hp[ch][b].reset();
                self.lp[ch][b].reset();
            }
        }
        for b in 0..3 {
            self.kill_mul[b] = if self.controls.target[5 + b] >= 0.5 {
                0.0
            } else {
                1.0
            };
        }
        self.tick = 0;
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
