//! Mastering & stereo-bus compressor with auto-release, detector HPF, stereo link & parallel glue.
use crate::effects::controls::{Control as C, Controls};
use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

const TABLE: [C; 10] = [
    C::db("thresholdDb", "Threshold", -48., 0., -16.),
    C::log("ratio", "Ratio", 1.2, 20., 2.5),
    C::log("attackMs", "Attack", 0.1, 100., 15.),
    C::log("releaseMs", "Release", 20., 2000., 200.),
    C::choice("autoRelease", "Auto Release", 1., 1.),
    C::db("kneeDb", "Knee", 0., 18., 6.),
    C::hz("sidechainHpHz", "SC Highpass", 20., 500., 90.),
    C::linear("stereoLink", "Stereo Link", 0., 1., 1.),
    C::linear("parallelMix", "Parallel Glue", 0., 1., 1.),
    C::db("makeupDb", "Makeup", -12., 24., 0.),
];

pub struct BusCompressorPlugin;
impl Plugin for BusCompressorPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.bus-compressor",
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

struct Instance {
    rate: f64,
    controls: Controls<10>,
    hp: [BiquadF64; 2],
    rms_sq: [f64; 2],
    peak_env: [f64; 2],
    fast_gr: [f64; 2],
    slow_gr: [f64; 2],
    tick: u8,
}

impl Instance {
    fn new(rate: f64) -> Self {
        let c = design(
            BiquadKind::Highpass,
            rate,
            90.,
            std::f64::consts::FRAC_1_SQRT_2,
            0.,
        );
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            hp: [BiquadF64::new(c), BiquadF64::new(c)],
            rms_sq: [0.; 2],
            peak_env: [0.; 2],
            fast_gr: [0.; 2],
            slow_gr: [0.; 2],
            tick: 0,
        }
    }
}

#[inline]
fn gain_computer(level_db: f64, threshold_db: f64, ratio: f64, knee_db: f64) -> f64 {
    let over = level_db - threshold_db;
    if knee_db > 0. && over.abs() <= knee_db * 0.5 {
        (1. / ratio - 1.) * (over + knee_db * 0.5).powi(2) / (2. * knee_db)
    } else if over > 0. {
        over * (1. / ratio - 1.)
    } else {
        0.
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
        let frames = ctx.frames;
        let (det_l, det_r): (&[f32], &[f32]) = match ctx.sidechain {
            Some(sc) if sc.len() >= 2 => (&sc[0][..frames], &sc[1][..frames]),
            _ => (&ctx.inputs[0][..frames], &ctx.inputs[1][..frames]),
        };
        let rms_c = 1. - (-1. / (0.015 * self.rate)).exp();
        for n in 0..frames {
            let v = self.controls.next();
            if self.tick == 0 {
                let c = design(
                    BiquadKind::Highpass,
                    self.rate,
                    v[6],
                    std::f64::consts::FRAC_1_SQRT_2,
                    0.,
                );
                self.hp[0].set_coeffs(c);
                self.hp[1].set_coeffs(c);
            }
            self.tick = (self.tick + 1) & 31;
            let atk_c = (-1. / (v[2] * 0.001 * self.rate)).exp();
            let slow_atk_c = (-1. / (v[2] * 0.003 * self.rate)).exp();
            let rel_ms = v[3];
            let auto_rel = v[4] >= 0.5;
            let fast_rel_c =
                (-1. / (rel_ms * if auto_rel { 0.35 } else { 1. } * 0.001 * self.rate)).exp();
            let slow_rel_c = (-1. / (rel_ms * 2.5 * 0.001 * self.rate)).exp();
            let mut ch_lvl = [0.0f64; 2];
            for (ch, raw) in [det_l[n], det_r[n]].into_iter().enumerate() {
                let raw = if raw.is_finite() { raw } else { 0. };
                let hp = self.hp[ch].next(raw);
                let x = if v[6] <= 20.0001 {
                    raw as f64
                } else {
                    hp as f64
                };
                self.rms_sq[ch] += (x * x - self.rms_sq[ch]) * rms_c;
                if self.rms_sq[ch] < 1e-24 {
                    self.rms_sq[ch] = 0.;
                }
                self.peak_env[ch] = x.abs().max(self.peak_env[ch] * fast_rel_c);
                if self.peak_env[ch] < 1e-20 {
                    self.peak_env[ch] = 0.;
                }
                ch_lvl[ch] = 0.65 * self.rms_sq[ch].sqrt() + 0.35 * self.peak_env[ch];
            }
            let linked = ch_lvl[0].max(ch_lvl[1]);
            let link = v[7];
            let mix = v[8];
            let makeup = crate::effects::db_to_linear_f64(v[9]);
            for ch in 0..2 {
                let det = linked * link + ch_lvl[ch] * (1. - link);
                let lvl_db = 20. * det.max(1e-12).log10();
                let target = gain_computer(lvl_db, v[0], v[1], v[5]);
                let c_fast = if target < self.fast_gr[ch] {
                    atk_c
                } else {
                    fast_rel_c
                };
                self.fast_gr[ch] = target + (self.fast_gr[ch] - target) * c_fast;
                let c_slow = if target < self.slow_gr[ch] {
                    slow_atk_c
                } else {
                    slow_rel_c
                };
                self.slow_gr[ch] = target + (self.slow_gr[ch] - target) * c_slow;
                if self.fast_gr[ch].abs() < 1e-12 && target == 0. {
                    self.fast_gr[ch] = 0.;
                }
                if self.slow_gr[ch].abs() < 1e-12 && target == 0. {
                    self.slow_gr[ch] = 0.;
                }
                let gr_db = if auto_rel {
                    0.6 * self.fast_gr[ch] + 0.4 * self.slow_gr[ch]
                } else {
                    self.fast_gr[ch]
                };
                let dry = if ctx.inputs[ch][n].is_finite() {
                    ctx.inputs[ch][n]
                } else {
                    0.
                };
                let wet_gain = crate::effects::db_to_linear_f64(gr_db);
                let gain = (1. - mix) + wet_gain * mix;
                ctx.outputs[ch][n] = (f64::from(dry) * gain * makeup) as f32;
            }
        }
    }

    fn reset(&mut self) {
        self.controls.reset();
        self.hp[0].reset();
        self.hp[1].reset();
        self.rms_sq = [0.; 2];
        self.peak_env = [0.; 2];
        self.fast_gr = [0.; 2];
        self.slow_gr = [0.; 2];
        self.tick = 0;
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
