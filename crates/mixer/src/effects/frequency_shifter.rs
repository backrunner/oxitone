//! Windowed FIR Hilbert quadrature with signed single-sideband modulation.
use super::controls::{Control as C, Controls};
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;
const TAPS: usize = 257;
const DELAY: usize = 128;
const TABLE: [C; 3] = [
    C::linear("shiftHz", "Shift (Hz)", -5000., 5000., 100.),
    C::linear("stereoHz", "Stereo Offset", -100., 100., 0.),
    C::db("outputDb", "Output", -24., 12., 0.),
];
pub struct FrequencyShifterPlugin;
impl Plugin for FrequencyShifterPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        D.get_or_init(|| {
            super::descriptor(
                "oxitone.frequency-shifter",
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
    controls: Controls<3>,
    half_taps: [f32; DELAY / 2],
    history: [[f32; TAPS * 2]; 2],
    position: usize,
    phase: [f64; 2],
}
impl Instance {
    fn new(rate: f64) -> Self {
        let half_taps = std::array::from_fn(|j| {
            let d = 2 * j + 1;
            let i = DELAY + d;
            let angle = std::f64::consts::TAU * i as f64 / (TAPS - 1) as f64;
            (2. / (std::f64::consts::PI * d as f64)
                * (0.42 - 0.5 * angle.cos() + 0.08 * (2. * angle).cos())) as f32
        });
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            half_taps,
            history: [[0.; TAPS * 2]; 2],
            position: 0,
            phase: [0.; 2],
        }
    }
}
impl PluginInstance for Instance {
    fn prepare(&mut self, rate: f64, _: u32) {
        self.rate = rate;
        self.controls.set_rate(rate);
        self.reset();
    }
    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        let settled = self.controls.is_settled();
        let inv_rate = 1.0 / self.rate;
        let mut out_gain = if settled {
            10f64.powf(self.controls.current()[2] / 20.)
        } else {
            1.0
        };
        let mut inc = if settled {
            let v = *self.controls.current();
            [
                (v[0] - v[1] * 0.5) * inv_rate,
                (v[0] + v[1] * 0.5) * inv_rate,
            ]
        } else {
            [0.0; 2]
        };
        for n in 0..ctx.frames {
            if !settled {
                let v = self.controls.next();
                out_gain = 10f64.powf(v[2] / 20.);
                inc[0] = (v[0] - v[1] * 0.5) * inv_rate;
                inc[1] = (v[0] + v[1] * 0.5) * inv_rate;
            }
            let pos = self.position;
            let center = pos + TAPS - DELAY;
            for ch in 0..2 {
                let hist = &mut self.history[ch];
                let x = ctx.inputs[ch][n];
                hist[pos] = x;
                hist[pos + TAPS] = x;
                let real = hist[center] as f64;
                let (mut s0, mut s1, mut s2, mut s3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                for g in 0..(DELAY / 8) {
                    let j = g * 4;
                    let d0 = 2 * j + 1;
                    s0 += self.half_taps[j] * (hist[center - d0] - hist[center + d0]);
                    s1 +=
                        self.half_taps[j + 1] * (hist[center - (d0 + 2)] - hist[center + (d0 + 2)]);
                    s2 +=
                        self.half_taps[j + 2] * (hist[center - (d0 + 4)] - hist[center + (d0 + 4)]);
                    s3 +=
                        self.half_taps[j + 3] * (hist[center - (d0 + 6)] - hist[center + (d0 + 6)]);
                }
                let imag = f64::from((s0 + s1) + (s2 + s3));
                let (sin, cos) = (self.phase[ch] * std::f64::consts::TAU).sin_cos();
                ctx.outputs[ch][n] = ((real * cos - imag * sin) * out_gain) as f32;
                let mut p = self.phase[ch] + inc[ch];
                if p >= 1.0 {
                    p -= 1.0;
                    if p >= 1.0 {
                        p = p.rem_euclid(1.0);
                    }
                } else if p < 0.0 {
                    p += 1.0;
                    if p < 0.0 {
                        p = p.rem_euclid(1.0);
                    }
                }
                self.phase[ch] = p;
            }
            self.position = if pos + 1 == TAPS { 0 } else { pos + 1 };
        }
    }
    fn reset(&mut self) {
        self.controls.reset();
        self.history = [[0.; TAPS * 2]; 2];
        self.phase = [0.; 2];
        self.position = 0;
    }
    fn tail_frames(&self) -> u64 {
        0
    }
    fn latency_frames(&self) -> u64 {
        DELAY as u64
    }
}
