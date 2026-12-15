//! Four stable damped modes. Excitation normalization bounds energy as decay grows.
use crate::effects::controls::{Control as C, Controls};
use oxitone_dsp::ftz::flush_denormal_f64;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::{collections::BTreeMap, sync::OnceLock};
const TABLE: [C; 6] = [
    C::hz("frequencyHz", "Fundamental", 20., 4000., 220.),
    C::seconds("decaySeconds", "Decay", 0.02, 8., 0.8),
    C::linear("spread", "Stereo", 0., 1., 0.3),
    C::linear("brightness", "Brightness", 0., 1., 0.5),
    C::linear("inharmonicity", "Inharmonicity", 0., 1., 0.),
    C::db("outputDb", "Output", -36., 12., 0.),
];
pub struct ResonatorPlugin;
impl Plugin for ResonatorPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.resonator",
            &TABLE,
            PluginCapabilities {
                reports_tail: true,
                sidechain_input: false,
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
        parameters: &BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
    ) -> Result<Box<dyn PluginInstance>, oxitone_core::OxitoneError> {
        crate::effects::reject_state(state)?;
        let mut instance = Instance::new(h.sample_rate);
        instance.controls.snap_map(parameters);
        Ok(Box::new(instance))
    }
}
#[derive(Clone, Copy, Default)]
struct ModeCoeffs {
    r: f64,
    sin: f64,
    cos: f64,
    excite: f64,
    audible: bool,
}
struct Instance {
    rate: f64,
    controls: Controls<6>,
    modes: [[[f64; 2]; 4]; 2],
    tail: u64,
}
impl Instance {
    fn new(rate: f64) -> Self {
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            modes: [[[0.; 2]; 4]; 2],
            tail: 0,
        }
    }
    fn compute_coeffs(rate: f64, v: &[f64; 6]) -> ([[ModeCoeffs; 4]; 2], f64) {
        let rate_norm = (48_000.0 / rate).sqrt();
        let nyq = rate * 0.48;
        let coeffs = std::array::from_fn(|ch| {
            std::array::from_fn(|m| {
                let harmonic = (m + 1) as f64;
                let frequency = v[0]
                    * harmonic
                    * (1. + v[4] * m as f64 * 0.173)
                    * 2f64.powf((ch as f64 * 2. - 1.) * v[2] * m as f64 / 1200.);
                let r = 10f64.powf(-3. * (1. + m as f64 * (1. - v[3])) / (v[1] * rate));
                let phase = std::f64::consts::TAU * frequency.min(nyq) / rate;
                let (sin, cos) = phase.sin_cos();
                ModeCoeffs {
                    r,
                    sin,
                    cos,
                    excite: (1. - r).sqrt() * rate_norm,
                    audible: frequency < nyq,
                }
            })
        });
        (coeffs, 0.25 * 10f64.powf(v[5] / 20.))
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
        let settled = self.controls.is_settled();
        let mut v = *self.controls.current();
        let (mut coeffs, mut out_gain) = Self::compute_coeffs(self.rate, &v);
        for n in 0..ctx.frames {
            if !settled {
                v = self.controls.next();
                (coeffs, out_gain) = Self::compute_coeffs(self.rate, &v);
            }
            let mut active = false;
            for ch in 0..2 {
                let raw = ctx.inputs[ch][n];
                let x = if raw.is_finite() { raw as f64 } else { 0.0 };
                active |= x.abs() > 1e-9;
                let mut wet = 0.;
                for m in 0..4 {
                    let c = coeffs[ch][m];
                    let state = &mut self.modes[ch][m];
                    let real = flush_denormal_f64(
                        c.r * (c.cos * state[0] - c.sin * state[1]) + x * c.excite,
                    );
                    let imag = flush_denormal_f64(c.r * (c.sin * state[0] + c.cos * state[1]));
                    *state = [real, imag];
                    if c.audible {
                        wet += real / (m + 1) as f64;
                    }
                }
                ctx.outputs[ch][n] = (wet * out_gain) as f32;
            }
            self.tail = if active {
                (v[1] * self.rate * 2.) as u64
            } else {
                self.tail.saturating_sub(1)
            };
        }
    }
    fn reset(&mut self) {
        self.controls.reset();
        self.modes = [[[0.; 2]; 4]; 2];
        self.tail = 0;
    }
    fn tail_frames(&self) -> u64 {
        self.tail
    }
    fn latency_frames(&self) -> u64 {
        0
    }
}
