//! Stereo-linked differential multi-envelope transient and sustain shaper.
use crate::effects::controls::{Control as C, Controls};
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

const TABLE: [C; 7] = [
    C::db("attackDb", "Attack", -24., 24., 0.),
    C::db("sustainDb", "Sustain", -24., 24., 0.),
    C::log("attackMs", "Attack Speed", 0.2, 50., 5.),
    C::log("releaseMs", "Release", 10., 1000., 150.),
    C::hz("detectorHz", "Detector Focus", 20., 12000., 20.),
    C::choice("clip", "Soft Clip", 1., 0.),
    C::db("outputDb", "Output", -24., 12., 0.),
];

pub struct TransientShaperPlugin;
impl Plugin for TransientShaperPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.transient-shaper",
            &TABLE,
            PluginCapabilities {
                sidechain_input: true,
                reports_tail: false,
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

#[inline]
fn knee_soft_clip(x: f64, k: f64) -> f64 {
    let ax = x.abs();
    if ax <= k {
        x
    } else {
        let w = 1.0 - k;
        x.signum() * (k + w * ((ax - k) / w).tanh())
    }
}

#[inline]
pub(crate) fn knee_soft_clip_antideriv(x: f64, k: f64) -> f64 {
    let ax = x.abs();
    if ax <= k {
        0.5 * x * x
    } else {
        let w = 1.0 - k;
        let u = (ax - k) / w;
        let ln_cosh = u + (-2.0 * u).exp().ln_1p() - std::f64::consts::LN_2;
        k * ax - 0.5 * k * k + w * w * ln_cosh
    }
}

#[inline]
pub(crate) fn adaa1_soft_clip(x: f32, k: f64, prev: &mut (f64, f64)) -> f32 {
    let xf = f64::from(x);
    let f1 = knee_soft_clip_antideriv(xf, k);
    let dx = xf - prev.0;
    let y = if dx.abs() > 1e-5 {
        (f1 - prev.1) / dx
    } else {
        knee_soft_clip(0.5 * (xf + prev.0), k)
    };
    *prev = (xf, f1);
    y as f32
}

struct Instance {
    rate: f64,
    controls: Controls<7>,
    det_low: [f64; 2],
    fast: f64,
    slow_atk: f64,
    long_rel: f64,
    gain_db: f64,
    adaa: [(f64, f64); 2],
    clip_active: bool,
}

impl Instance {
    fn new(rate: f64) -> Self {
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            det_low: [0.; 2],
            fast: -120.,
            slow_atk: -120.,
            long_rel: -120.,
            gain_db: 0.,
            adaa: [(0., 0.); 2],
            clip_active: false,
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
        let frames = ctx.frames;
        let (det_l, det_r): (&[f32], &[f32]) = match ctx.sidechain {
            Some(sc) if sc.len() >= 2 => (&sc[0][..frames], &sc[1][..frames]),
            _ => (&ctx.inputs[0][..frames], &ctx.inputs[1][..frames]),
        };
        let gain_c = (-1. / (0.0015 * self.rate)).exp();
        for n in 0..frames {
            let v = self.controls.next();
            let hp_c = 1. - (-std::f64::consts::TAU * v[4] / self.rate).exp();
            let mut peak = 0.0f64;
            for (ch, &inp) in [det_l[n], det_r[n]].iter().enumerate() {
                let x = if inp.is_finite() { inp as f64 } else { 0. };
                self.det_low[ch] += hp_c * (x - self.det_low[ch]);
                if self.det_low[ch].abs() < 1e-20 {
                    self.det_low[ch] = 0.;
                }
                let hp = if v[4] <= 20.0001 {
                    x
                } else {
                    x - self.det_low[ch]
                };
                peak = peak.max(hp.abs());
            }
            let lvl_db = 20. * peak.max(1e-12).log10();
            let gate = ((lvl_db + 96.) / 24.).clamp(0., 1.);
            self.fast = step_env(self.fast, lvl_db, v[2] * 0.2, v[3], self.rate);
            self.slow_atk = step_env(self.slow_atk, lvl_db, v[2] * 4.0, v[3], self.rate);
            self.long_rel = step_env(self.long_rel, lvl_db, v[2] * 0.2, v[3] * 3.5, self.rate);
            let onset = ((self.fast - self.slow_atk) / 12.).clamp(0., 1.);
            let sustain = ((self.long_rel - self.fast) / 12.).clamp(0., 1.);
            let target_db = (onset * v[0] + sustain * v[1]) * gate;
            self.gain_db = target_db + (self.gain_db - target_db) * gain_c;
            if self.gain_db.abs() < 1e-12 && target_db == 0. {
                self.gain_db = 0.;
            }
            let gain = crate::effects::db_to_linear(self.gain_db + v[6]);
            let clip = v[5] >= 0.5;
            for ch in 0..2 {
                let inp = if ctx.inputs[ch][n].is_finite() {
                    ctx.inputs[ch][n]
                } else {
                    0.
                };
                let y = inp * gain;
                ctx.outputs[ch][n] = if clip {
                    if !self.clip_active {
                        let xf = f64::from(y);
                        self.adaa[ch] = (xf, knee_soft_clip_antideriv(xf, 0.75));
                    }
                    adaa1_soft_clip(y, 0.75, &mut self.adaa[ch])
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
        self.det_low = [0.; 2];
        self.fast = -120.;
        self.slow_atk = -120.;
        self.long_rel = -120.;
        self.gain_db = 0.;
        self.adaa = [(0., 0.); 2];
        self.clip_active = false;
    }
    fn tail_frames(&self) -> u64 {
        0
    }
    fn latency_frames(&self) -> u64 {
        0
    }
}
