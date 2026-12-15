//! `oxitone.bitcrush` — sample-rate reducer and bit-depth quantizer with
//! pre-crush drive, optional wavefold quantization mode, clock jitter, and
//! post-crush lowpass reconstruction filter. Zero latency.

use std::sync::OnceLock;

use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};

use crate::effects::controls::{Control as C, Controls};

const TABLE: [C; 7] = [
    C::linear("bits", "Bits", 2., 24., 10.),
    C::hz("rateHz", "Sample Rate", 200., 48000., 12000.),
    C::linear("jitter", "Clock Jitter", 0., 1., 0.),
    C::db("outputDb", "Output", -24., 12., 0.),
    C::db("driveDb", "Drive", 0., 24., 0.),
    C::choice("mode", "Mode", 1., 0.),
    C::hz("lowpassHz", "Post Filter", 500., 20000., 20000.),
];

pub struct BitcrushPlugin;

impl Plugin for BitcrushPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.bitcrush",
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
        instance.last_lp = -1.;
        instance.update_lp(instance.controls.target[6]);
        Ok(Box::new(instance))
    }
}

#[inline]
fn wavefold(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let p = (x + 1.0).rem_euclid(4.0);
    if p <= 2.0 {
        p - 1.0
    } else {
        3.0 - p
    }
}

struct Instance {
    rate: f64,
    controls: Controls<7>,
    hold: [f32; 2],
    remaining: f64,
    random: u32,
    lp: [BiquadF64; 2],
    last_lp: f64,
    tick: u8,
}

impl Instance {
    fn new(rate: f64) -> Self {
        let lp_c = design(
            BiquadKind::Lowpass,
            rate,
            20000.0f64.min(rate * 0.45),
            std::f64::consts::FRAC_1_SQRT_2,
            0.,
        );
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            hold: [0.; 2],
            remaining: 0.,
            random: 0x192867ab,
            lp: [BiquadF64::new(lp_c), BiquadF64::new(lp_c)],
            last_lp: 20000.,
            tick: 0,
        }
    }

    fn update_lp(&mut self, hz: f64) {
        if (hz - self.last_lp).abs() > 1e-3 {
            let c = design(
                BiquadKind::Lowpass,
                self.rate,
                hz.min(self.rate * 0.45),
                std::f64::consts::FRAC_1_SQRT_2,
                0.,
            );
            for f in &mut self.lp {
                f.set_coeffs(c);
            }
            self.last_lp = hz;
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
        self.last_lp = -1.;
        self.update_lp(self.controls.target[6]);
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        for n in 0..ctx.frames {
            let v = self.controls.next();
            if (self.tick & 15) == 0 {
                self.update_lp(v[6]);
            }
            self.tick = self.tick.wrapping_add(1);

            if self.remaining <= 0. {
                self.random ^= self.random << 13;
                self.random ^= self.random >> 17;
                self.random ^= self.random << 5;
                let jitter = self.random as f64 / u32::MAX as f64 - 0.5;
                self.remaining += (self.rate / v[1].min(self.rate) * (1. + jitter * v[2])).max(1.);
                let steps = 2f64.powf(v[0] - 1.);
                let drive_db = v[4];
                let fold = v[5] >= 0.5;
                for ch in 0..2 {
                    let raw = ctx.inputs[ch][n];
                    let mut x = if raw.is_finite() { raw as f64 } else { 0.0 };
                    if drive_db > 0. {
                        let g = 10f64.powf(drive_db / 20.);
                        let driven = x * g;
                        if fold {
                            x = driven;
                        } else {
                            let blend = (drive_db / 3.).min(1.);
                            x = driven * (1. - blend) + driven.tanh() * blend;
                        }
                    }
                    if fold {
                        x = wavefold(x);
                    }
                    self.hold[ch] = ((x * steps).round() / steps) as f32;
                }
            }
            self.remaining -= 1.;
            let lp_mix = ((20_000.0 - v[6]) / 500.0).clamp(0.0, 1.0) as f32;
            let gain = crate::effects::db_to_linear(v[3]);
            for ch in 0..2 {
                let lp_y = self.lp[ch].next(self.hold[ch]);
                let s = if lp_mix <= 0.0 {
                    self.hold[ch]
                } else if lp_mix >= 1.0 {
                    lp_y
                } else {
                    self.hold[ch] + (lp_y - self.hold[ch]) * lp_mix
                };
                ctx.outputs[ch][n] = s * gain;
            }
        }
    }

    fn reset(&mut self) {
        self.controls.reset();
        self.hold = [0.; 2];
        self.remaining = 0.;
        self.random = 0x192867ab;
        for f in &mut self.lp {
            f.reset();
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
