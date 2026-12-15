//! 4-band dynamic shelving and parametric EQ with optional external sidechain detector.
use crate::effects::controls::{Control as C, Controls};
use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

const TABLE: [C; 23] = [
    C::hz("band1.freqHz", "Band 1 Frequency", 20., 600., 90.),
    C::log("band1.q", "Band 1 Q", 0.3, 8., 0.707),
    C::db("band1.gainDb", "Band 1 Gain", -18., 18., 0.),
    C::db("band1.dynDb", "Band 1 Dynamic", -18., 18., 0.),
    C::db("band1.thresholdDb", "Band 1 Threshold", -48., 0., -18.),
    C::hz("band2.freqHz", "Band 2 Frequency", 80., 4000., 350.),
    C::log("band2.q", "Band 2 Q", 0.2, 16., 1.2),
    C::db("band2.gainDb", "Band 2 Gain", -18., 18., 0.),
    C::db("band2.dynDb", "Band 2 Dynamic", -18., 18., 0.),
    C::db("band2.thresholdDb", "Band 2 Threshold", -48., 0., -18.),
    C::hz("band3.freqHz", "Band 3 Frequency", 400., 12000., 2800.),
    C::log("band3.q", "Band 3 Q", 0.2, 16., 1.5),
    C::db("band3.gainDb", "Band 3 Gain", -18., 18., 0.),
    C::db("band3.dynDb", "Band 3 Dynamic", -18., 18., 0.),
    C::db("band3.thresholdDb", "Band 3 Threshold", -48., 0., -18.),
    C::hz("band4.freqHz", "Band 4 Frequency", 1500., 20000., 8500.),
    C::log("band4.q", "Band 4 Q", 0.3, 8., 0.707),
    C::db("band4.gainDb", "Band 4 Gain", -18., 18., 0.),
    C::db("band4.dynDb", "Band 4 Dynamic", -18., 18., 0.),
    C::db("band4.thresholdDb", "Band 4 Threshold", -48., 0., -18.),
    C::log("attackMs", "Attack", 0.5, 100., 8.),
    C::log("releaseMs", "Release", 10., 1000., 120.),
    C::db("outputDb", "Output", -24., 12., 0.),
];

const AUDIO_KINDS: [BiquadKind; 4] = [
    BiquadKind::LowShelf,
    BiquadKind::Peak,
    BiquadKind::Peak,
    BiquadKind::HighShelf,
];
const DET_KINDS: [BiquadKind; 4] = [
    BiquadKind::Lowpass,
    BiquadKind::Bandpass,
    BiquadKind::Bandpass,
    BiquadKind::Highpass,
];

pub struct DynamicEqPlugin;
impl Plugin for DynamicEqPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.dynamic-eq",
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
    controls: Controls<23>,
    audio: [[BiquadF64; 2]; 4],
    det: [[BiquadF64; 2]; 4],
    env: [f64; 4],
    tick: u8,
}

impl Instance {
    fn new(rate: f64) -> Self {
        let unity = design(BiquadKind::Peak, rate, 1000., 1., 0.);
        let det = std::array::from_fn(|b| {
            let c = design(
                DET_KINDS[b],
                rate,
                TABLE[b * 5].default,
                TABLE[b * 5 + 1].default,
                0.,
            );
            [BiquadF64::new(c), BiquadF64::new(c)]
        });
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            audio: std::array::from_fn(|_| [BiquadF64::new(unity), BiquadF64::new(unity)]),
            det,
            env: [0.; 4],
            tick: 0,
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
        let frames = ctx.frames;
        let (det_l, det_r): (&[f32], &[f32]) = match ctx.sidechain {
            Some(sc) if sc.len() >= 2 => (&sc[0][..frames], &sc[1][..frames]),
            _ => (&ctx.inputs[0][..frames], &ctx.inputs[1][..frames]),
        };
        for n in 0..frames {
            let v = self.controls.next();
            let atk_c = (-1. / (v[20] * 0.001 * self.rate)).exp();
            let rel_c = (-1. / (v[21] * 0.001 * self.rate)).exp();
            let update_coeffs = self.tick == 0;
            self.tick = (self.tick + 1) & 15;
            let dl = if det_l[n].is_finite() { det_l[n] } else { 0. };
            let dr = if det_r[n].is_finite() { det_r[n] } else { 0. };
            let mut l = if ctx.inputs[0][n].is_finite() {
                ctx.inputs[0][n]
            } else {
                0.
            };
            let mut r = if ctx.inputs[1][n].is_finite() {
                ctx.inputs[1][n]
            } else {
                0.
            };
            for b in 0..4 {
                let base = b * 5;
                let freq = v[base];
                let q = v[base + 1];
                if update_coeffs {
                    let det_q = if b == 0 || b == 3 { q.max(0.5) } else { q };
                    let dc = design(DET_KINDS[b], self.rate, freq, det_q, 0.);
                    self.det[b][0].set_coeffs(dc);
                    self.det[b][1].set_coeffs(dc);
                }
                let fl = self.det[b][0].next(dl).abs() as f64;
                let fr = self.det[b][1].next(dr).abs() as f64;
                let peak = fl.max(fr);
                self.env[b] =
                    peak + (self.env[b] - peak) * if peak > self.env[b] { atk_c } else { rel_c };
                if self.env[b] < 1e-20 {
                    self.env[b] = 0.;
                }
                if update_coeffs {
                    let lvl_db = 20. * self.env[b].max(1e-12).log10();
                    let over = (lvl_db - v[base + 4]).max(0.);
                    let ratio = (over / 12.).clamp(0., 1.);
                    let total_gain = (v[base + 2] + v[base + 3] * ratio).clamp(-24., 24.);
                    let ac = design(AUDIO_KINDS[b], self.rate, freq, q, total_gain);
                    self.audio[b][0].set_coeffs(ac);
                    self.audio[b][1].set_coeffs(ac);
                }
                l = self.audio[b][0].next(l);
                r = self.audio[b][1].next(r);
            }
            let out_gain = crate::effects::db_to_linear(v[22]);
            ctx.outputs[0][n] = l * out_gain;
            ctx.outputs[1][n] = r * out_gain;
        }
    }

    fn reset(&mut self) {
        self.controls.reset();
        for pair in self.audio.iter_mut().chain(&mut self.det) {
            pair[0].reset();
            pair[1].reset();
        }
        self.env = [0.; 4];
        self.tick = 0;
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
