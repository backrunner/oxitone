//! 3-band LR4 phase-compensated M/S stereo imager with mono-compatible high/mid stereoize.
use super::{
    controls::{Control as C, Controls},
    crossover::Crossover,
    fractional::FractionalDelay,
};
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

pub struct StereoImagerPlugin;
impl Plugin for StereoImagerPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        D.get_or_init(|| {
            super::descriptor(
                "oxitone.stereo-imager",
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
    controls: Controls<8>,
    split: [Crossover; 2],
    stereo_delay: FractionalDelay,
    allpass: [f64; 4],
    tick: u8,
}

impl Instance {
    fn new(rate: f64) -> Self {
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            split: std::array::from_fn(|_| Crossover::new(rate, 140., 3200.)),
            stereo_delay: FractionalDelay::new((rate * 0.025) as usize + 8),
            allpass: [0.; 4],
            tick: 0,
        }
    }
}

impl PluginInstance for Instance {
    fn prepare(&mut self, rate: f64, _: u32) {
        self.rate = rate;
        self.controls.set_rate(rate);
        self.split = std::array::from_fn(|_| {
            Crossover::new(rate, self.controls.target[0], self.controls.target[1])
        });
        self.stereo_delay = FractionalDelay::new((rate * 0.025) as usize + 8);
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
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
            let mut mid_sum = 0.0f64;
            let mut side_sum = 0.0f64;
            let mut mid_hi = 0.0f64;
            for b in 0..3 {
                let l = bands_l[b] as f64;
                let r = bands_r[b] as f64;
                let mid = 0.5 * (l + r);
                let side = 0.5 * (l - r) * v[2 + b];
                mid_sum += mid;
                side_sum += side;
                if b == 1 {
                    mid_hi += mid * 0.5;
                } else if b == 2 {
                    mid_hi += mid;
                }
            }
            let delay_frames = (v[6] * 0.001 * self.rate).max(1.);
            let mut decor = self.stereo_delay.read(delay_frames) as f64;
            self.stereo_delay.push(mid_hi as f32);
            for (state, a) in self.allpass.iter_mut().zip([0.43, -0.61, 0.79, -0.35]) {
                let y = *state - a * decor;
                *state = decor + a * y;
                if state.abs() < 1e-20 {
                    *state = 0.;
                }
                decor = y;
            }
            side_sum += decor * v[5] * 0.45;
            let gain = super::db_to_linear(v[7]) as f64;
            ctx.outputs[0][n] = ((mid_sum + side_sum) * gain) as f32;
            ctx.outputs[1][n] = ((mid_sum - side_sum) * gain) as f32;
        }
    }

    fn reset(&mut self) {
        self.controls.reset();
        for split in &mut self.split {
            split.reset();
        }
        self.stereo_delay.reset();
        self.allpass = [0.; 4];
        self.tick = 0;
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
