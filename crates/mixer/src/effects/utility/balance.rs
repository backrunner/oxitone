//! Insert-stage stereo balance, true stereo pan, M/S width, L/R routing,
//! independent L/R polarity, and cascaded allpass phase alignment.
use crate::effects::controls::{Control as C, Controls};
use oxitone_dsp::ftz::flush_denormal_f64;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

const TABLE: [C; 9] = [
    C::bipolar("balance", "Balance", -1., 1., 0.),
    C::bipolar("pan", "Stereo Pan", -1., 1., 0.),
    C::linear("width", "Width", 0., 2., 1.),
    C::db("gainDb", "Gain", -24., 24., 0.),
    C::choice("channelMode", "Routing", 4., 0.),
    C::choice("invertLeft", "Invert Left", 1., 0.),
    C::choice("invertRight", "Invert Right", 1., 0.),
    C::bipolar("phaseAmount", "Phase Shift", -1., 1., 0.),
    C::hz("phaseHz", "Allpass Freq", 20., 10000., 200.),
];

pub struct BalancePlugin;
impl Plugin for BalancePlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.balance",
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
    controls: Controls<9>,
    ap_l: [f64; 2],
    ap_r: [f64; 2],
    ap_g: f64,
    last_amt: f64,
    last_hz: f64,
    tick: u8,
}

impl Instance {
    fn new(rate: f64) -> Self {
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            ap_l: [0.; 2],
            ap_r: [0.; 2],
            ap_g: 0.,
            last_amt: 0.,
            last_hz: 200.,
            tick: 0,
        }
    }

    fn compute_allpass_coeff(rate: f64, abs_amt: f64, phase_hz: f64) -> f64 {
        let nyq_guard = (rate * 0.49).max(20.);
        let w0_half =
            (std::f64::consts::PI * phase_hz.clamp(20., nyq_guard) / rate).clamp(1e-6, 1.56);
        let alpha = (std::f64::consts::FRAC_PI_4 * abs_amt).tan() / w0_half.tan();
        (1. - alpha) / (1. + alpha)
    }

    #[inline]
    fn step_allpass(stages: &mut [f64; 2], g: f64, input: f32) -> f32 {
        let mut x = f64::from(input);
        for s in stages.iter_mut() {
            let y = g * x + *s;
            let next_s = x - g * y;
            *s = flush_denormal_f64(if next_s.abs() < 1e-20 { 0. } else { next_s });
            x = y;
        }
        x as f32
    }
}

impl PluginInstance for Instance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }
    fn prepare(&mut self, rate: f64, _: u32) {
        self.rate = rate;
        self.controls.set_rate(rate);
        self.ap_l = [0.; 2];
        self.ap_r = [0.; 2];
        self.ap_g = 0.;
        self.last_amt = 0.;
        self.last_hz = 200.;
        self.tick = 0;
    }
    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        for n in 0..ctx.frames {
            let v = self.controls.next();
            let amt = v[7].clamp(-1., 1.);
            let abs_amt = amt.abs();
            if self.tick == 0
                || (amt - self.last_amt).abs() > 1e-6
                || (v[8] - self.last_hz).abs() > 1e-4
            {
                if abs_amt >= 1e-6 {
                    self.ap_g = Self::compute_allpass_coeff(self.rate, abs_amt, v[8]);
                }
                self.last_amt = amt;
                self.last_hz = v[8];
            }
            self.tick = (self.tick + 1) & 31;
            let in_l = if ctx.inputs[0][n].is_finite() {
                ctx.inputs[0][n]
            } else {
                0.0
            };
            let in_r = if ctx.inputs[1][n].is_finite() {
                ctx.inputs[1][n]
            } else {
                0.0
            };
            let (mut l, mut r) = match v[4].round() as u8 {
                1 => (in_r, in_l),
                2 => (in_l, in_l),
                3 => (in_r, in_r),
                4 => {
                    let s = 0.5 * (in_l - in_r);
                    (s, -s)
                }
                _ => (in_l, in_r),
            };
            if v[5] >= 0.5 {
                l = -l;
            }
            if v[6] >= 0.5 {
                r = -r;
            }
            if abs_amt < 1e-6 {
                self.ap_l = [0.; 2];
                self.ap_r = [0.; 2];
            } else if amt > 0. {
                l = Self::step_allpass(&mut self.ap_l, self.ap_g, l);
                self.ap_r = [0.; 2];
            } else {
                r = Self::step_allpass(&mut self.ap_r, self.ap_g, r);
                self.ap_l = [0.; 2];
            }
            let w = v[2] as f32;
            if (w - 1.).abs() > 1e-7 {
                let m = 0.5 * (l + r);
                let s = 0.5 * (l - r) * w;
                l = m + s;
                r = m - s;
            }
            let p = v[1] as f32;
            if p < 0. {
                let r_keep = (1. + p).sqrt();
                let r_cross = (-p).sqrt() * std::f32::consts::FRAC_1_SQRT_2;
                l += r * r_cross;
                r *= r_keep;
            } else if p > 0. {
                let l_keep = (1. - p).sqrt();
                let l_cross = p.sqrt() * std::f32::consts::FRAC_1_SQRT_2;
                r += l * l_cross;
                l *= l_keep;
            }
            let b = v[0] as f32;
            let bal_l = (1. - b.max(0.)).sqrt();
            let bal_r = (1. + b.min(0.)).sqrt();
            let g = crate::effects::db_to_linear(v[3]);
            ctx.outputs[0][n] = l * bal_l * g;
            ctx.outputs[1][n] = r * bal_r * g;
        }
    }
    fn reset(&mut self) {
        self.controls.reset();
        self.ap_l = [0.; 2];
        self.ap_r = [0.; 2];
        self.last_amt = 0.;
        self.tick = 0;
    }
    fn tail_frames(&self) -> u64 {
        0
    }
    fn latency_frames(&self) -> u64 {
        0
    }
}
