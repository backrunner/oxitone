//! 3-band LR4 phase-compensated M/S stereo imager with mono-compatible high/mid stereoize.
use crate::effects::{
    controls::{Control as C, Controls},
    crossover::Crossover,
    fractional::FractionalDelay,
};
use oxitone_dsp::gain_pan::stereo_width;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

const TABLE: [C; 8] = [
    C::hz("lowHz", "Low Split", 40., 500., 140.),
    C::hz("highHz", "High Split", 1000., 10000., 3200.),
    C::linear("lowWidth", "Low Width", 0., 2., 0.8),
    C::linear("midWidth", "Mid Width", 0., 2., 1.),
    C::linear("highWidth", "High Width", 0., 2., 1.15),
    C::linear("stereoize", "Stereoize", 0., 1., 0.),
    C::log("stereoizeMs", "Stereoize Depth", 1., 15., 6.),
    C::db("outputDb", "Output", -24., 12., 0.),
];

const POLES_48K: [f64; 4] = [0.43, -0.61, 0.79, -0.35];

fn rate_adapted_poles(rate: f64, base: [f64; 4]) -> [f64; 4] {
    if (rate - 48_000.0).abs() < 1e-6 {
        return base;
    }
    base.map(|a48| {
        let t48 = (1.0 - a48) / (1.0 + a48);
        let f0 = (48_000.0 / std::f64::consts::PI) * t48.atan();
        let t = (std::f64::consts::PI * f0.min(rate * 0.48) / rate).tan();
        (1.0 - t) / (1.0 + t)
    })
}

pub struct StereoImagerPlugin;
impl Plugin for StereoImagerPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.stereo-imager",
            &TABLE,
            PluginCapabilities {
                reports_tail: true,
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
        let v = *instance.controls.current();
        let low_hz = v[0].min(v[1] * 0.8);
        instance.split = std::array::from_fn(|_| Crossover::new(h.sample_rate, low_hz, v[1]));
        Ok(Box::new(instance))
    }
}

struct Instance {
    rate: f64,
    controls: Controls<8>,
    poles: [f64; 4],
    split: [Crossover; 2],
    stereo_delay: FractionalDelay,
    allpass: [f64; 4],
    tail: u64,
    tick: u8,
}

impl Instance {
    fn new(rate: f64) -> Self {
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            poles: rate_adapted_poles(rate, POLES_48K),
            split: std::array::from_fn(|_| Crossover::new(rate, 140., 3200.)),
            stereo_delay: FractionalDelay::new((rate * 0.025) as usize + 8),
            allpass: [0.; 4],
            tail: 0,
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
        self.poles = rate_adapted_poles(rate, POLES_48K);
        self.controls.set_rate(rate);
        self.split = std::array::from_fn(|_| {
            Crossover::new(rate, self.controls.target[0], self.controls.target[1])
        });
        self.stereo_delay = FractionalDelay::new((rate * 0.025) as usize + 8);
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        let poles = self.poles;
        for n in 0..ctx.frames {
            let v = self.controls.next();
            if self.tick == 0 {
                let low_hz = v[0].min(v[1] * 0.8);
                for split in &mut self.split {
                    split.update(self.rate, low_hz, v[1]);
                }
            }
            self.tick = (self.tick + 1) & 31;
            let in0 = if ctx.inputs[0][n].is_finite() {
                ctx.inputs[0][n]
            } else {
                0.0
            };
            let in1 = if ctx.inputs[1][n].is_finite() {
                ctx.inputs[1][n]
            } else {
                0.0
            };
            let active = in0.abs() > 1e-9 || in1.abs() > 1e-9;
            let bands_l = self.split[0].next(in0);
            let bands_r = self.split[1].next(in1);
            let mut left = 0.0;
            let mut right = 0.0;
            let mut mid_hi = 0.0f64;
            for b in 0..3 {
                let l = bands_l[b] as f64;
                let r = bands_r[b] as f64;
                let mid = 0.5 * (l + r);
                let [wide_l, wide_r] = stereo_width(l, r, v[2 + b]);
                left += wide_l;
                right += wide_r;
                if b == 1 {
                    mid_hi += mid * 0.5;
                } else if b == 2 {
                    mid_hi += mid;
                }
            }
            let delay_frames = (v[6] * 0.001 * self.rate).max(1.);
            let mut decor = self.stereo_delay.read(delay_frames) as f64;
            self.stereo_delay.push(mid_hi as f32);
            for (state, a) in self.allpass.iter_mut().zip(poles) {
                let y = *state - a * decor;
                *state = decor + a * y;
                if state.abs() < 1e-20 {
                    *state = 0.;
                }
                decor = y;
            }
            let spread = decor * v[5] * 0.45;
            let gain = crate::effects::db_to_linear_f64(v[7]);
            ctx.outputs[0][n] = ((left + spread) * gain) as f32;
            ctx.outputs[1][n] = ((right - spread) * gain) as f32;
            self.tail = if active && v[5] > 1e-4 {
                delay_frames.ceil() as u64 + ((self.rate * 0.015).ceil() as u64).max(64)
            } else {
                self.tail.saturating_sub(1)
            };
        }
    }

    fn reset(&mut self) {
        self.controls.reset();
        for split in &mut self.split {
            split.reset();
        }
        self.stereo_delay.reset();
        self.allpass = [0.; 4];
        self.tail = 0;
        self.tick = 0;
    }

    fn tail_frames(&self) -> u64 {
        self.tail
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
