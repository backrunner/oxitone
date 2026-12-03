//! 3-band LR4 phase-compensated 4x-oversampled even/odd harmonic exciter.
use super::{
    controls::{Control as C, Controls},
    crossover::Crossover,
    oversample::Oversampler4x,
};
use oxitone_dsp::ftz::flush_denormal;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

const LATENCY: usize = 36;

const TABLE: [C; 11] = [
    C::hz("lowHz", "Low Split", 60., 500., 180.),
    C::hz("highHz", "High Split", 1000., 10000., 3200.),
    C::db("lowDriveDb", "Low Drive", 0., 30., 6.),
    C::linear("lowAmount", "Low Amount", 0., 1., 0.),
    C::db("midDriveDb", "Mid Drive", 0., 30., 9.),
    C::linear("midAmount", "Mid Amount", 0., 1., 0.15),
    C::db("highDriveDb", "High Drive", 0., 30., 12.),
    C::linear("highAmount", "High Amount", 0., 1., 0.35),
    C::bipolar("color", "Harmonic Color", -1., 1., 0.),
    C::hz("lowpassHz", "Air Ceiling", 4000., 20000., 18000.),
    C::db("outputDb", "Output", -24., 12., 0.),
];

pub struct ExciterPlugin;
impl Plugin for ExciterPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        D.get_or_init(|| {
            super::descriptor(
                "oxitone.exciter",
                TABLE.map(C::spec).to_vec(),
                PluginCapabilities::default(),
            )
        })
    }
    fn create(&self, h: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(Instance::new(h.sample_rate, h.max_block_size))
    }
}

struct Instance {
    rate: f64,
    controls: Controls<11>,
    split: [Crossover; 2],
    os: [[Oversampler4x; 3]; 2],
    dry_delay: [[f32; LATENCY]; 2],
    delay_pos: usize,
    band_buf: [[Vec<f32>; 3]; 2],
    delayed_dry: [Vec<f32>; 2],
    wet_acc: [Vec<f32>; 2],
    drive_buf: [Vec<f32>; 3],
    amount_buf: [Vec<f32>; 3],
    color_buf: Vec<f32>,
    lp_coeff_buf: Vec<f32>,
    out_buf: Vec<f32>,
    dc_state: [[f32; 3]; 2],
    lp_state: [f32; 2],
    tick: u8,
}

impl Instance {
    fn new(rate: f64, block: u32) -> Self {
        let len = (block as usize).max(1);
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            split: std::array::from_fn(|_| Crossover::new(rate, 180., 3200.)),
            os: std::array::from_fn(|_| std::array::from_fn(|_| Oversampler4x::new(len))),
            dry_delay: [[0.; LATENCY]; 2],
            delay_pos: 0,
            band_buf: std::array::from_fn(|_| std::array::from_fn(|_| vec![0.; len])),
            delayed_dry: [vec![0.; len], vec![0.; len]],
            wet_acc: [vec![0.; len], vec![0.; len]],
            drive_buf: std::array::from_fn(|_| vec![0.; len]),
            amount_buf: std::array::from_fn(|_| vec![0.; len]),
            color_buf: vec![0.; len],
            lp_coeff_buf: vec![0.; len],
            out_buf: vec![0.; len],
            dc_state: [[0.; 3]; 2],
            lp_state: [0.; 2],
            tick: 0,
        }
    }
}

impl PluginInstance for Instance {
    fn prepare(&mut self, rate: f64, block: u32) {
        let len = (block as usize).max(1);
        self.rate = rate;
        self.controls.set_rate(rate);
        self.split = std::array::from_fn(|_| {
            Crossover::new(rate, self.controls.target[0], self.controls.target[1])
        });
        self.os = std::array::from_fn(|_| std::array::from_fn(|_| Oversampler4x::new(len)));
        self.band_buf = std::array::from_fn(|_| std::array::from_fn(|_| vec![0.; len]));
        self.delayed_dry = [vec![0.; len], vec![0.; len]];
        self.wet_acc = [vec![0.; len], vec![0.; len]];
        self.drive_buf = std::array::from_fn(|_| vec![0.; len]);
        self.amount_buf = std::array::from_fn(|_| vec![0.; len]);
        self.color_buf = vec![0.; len];
        self.lp_coeff_buf = vec![0.; len];
        self.out_buf = vec![0.; len];
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        if ctx.frames == 0 {
            return;
        }
        let max_chunk = self.color_buf.len().max(1);
        let dc_c = (1. - (-std::f64::consts::TAU * 20. / self.rate).exp()) as f32;
        let bias_offset = 0.5_f32.tanh();
        let mut offset = 0usize;
        while offset < ctx.frames {
            let frames = max_chunk.min(ctx.frames - offset);
            for n in 0..frames {
                let v = self.controls.next();
                if self.tick == 0 {
                    let low_hz = v[0].min(v[1] * 0.8);
                    for s in &mut self.split {
                        s.update(self.rate, low_hz, v[1]);
                    }
                }
                self.tick = (self.tick + 1) & 31;
                for b in 0..3 {
                    self.drive_buf[b][n] = super::db_to_linear(v[2 + b * 2]);
                    self.amount_buf[b][n] = v[3 + b * 2] as f32;
                }
                self.color_buf[n] = v[8] as f32;
                self.lp_coeff_buf[n] =
                    (1. - (-std::f64::consts::TAU * v[9] / self.rate).exp()) as f32;
                self.out_buf[n] = super::db_to_linear(v[10]);
                for ch in 0..2 {
                    let bands = self.split[ch].next(ctx.inputs[ch][offset + n]);
                    for b in 0..3 {
                        self.band_buf[ch][b][n] = bands[b];
                    }
                    self.delayed_dry[ch][n] = self.dry_delay[ch][self.delay_pos];
                    self.dry_delay[ch][self.delay_pos] = bands[0] + bands[1] + bands[2];
                    self.wet_acc[ch][n] = 0.;
                }
                self.delay_pos = (self.delay_pos + 1) % LATENCY;
            }
            let color_buf = &self.color_buf[..frames];
            for b in 0..3 {
                let drive_buf = &self.drive_buf[b][..frames];
                for ch in 0..2 {
                    let wet = self.os[ch][b].process(
                        &self.band_buf[ch][b][..frames],
                        true,
                        &mut |band| {
                            for (i, sample) in band.iter_mut().enumerate() {
                                let idx = i / 4;
                                let xd = *sample * drive_buf[idx];
                                let t = 0.5 * (color_buf[idx] + 1.);
                                let even = (xd + 0.5).tanh() - bias_offset;
                                let odd = xd.tanh();
                                *sample = even * (1. - t) + odd * t;
                            }
                        },
                    );
                    for (n, &value) in wet.iter().enumerate() {
                        self.dc_state[ch][b] = flush_denormal(
                            self.dc_state[ch][b] + (value - self.dc_state[ch][b]) * dc_c,
                        );
                        let clean = value - self.dc_state[ch][b];
                        let shaped = if b == 2 {
                            self.lp_state[ch] = flush_denormal(
                                self.lp_state[ch]
                                    + (clean - self.lp_state[ch]) * self.lp_coeff_buf[n],
                            );
                            self.lp_state[ch]
                        } else {
                            clean
                        };
                        self.wet_acc[ch][n] += shaped * self.amount_buf[b][n];
                    }
                }
            }
            for ch in 0..2 {
                for n in 0..frames {
                    ctx.outputs[ch][offset + n] =
                        (self.delayed_dry[ch][n] + self.wet_acc[ch][n]) * self.out_buf[n];
                }
            }
            offset += frames;
        }
    }

    fn reset(&mut self) {
        self.controls.reset();
        for s in &mut self.split {
            s.reset();
        }
        for ch in &mut self.os {
            for os in ch {
                os.reset();
            }
        }
        self.dry_delay = [[0.; LATENCY]; 2];
        self.delay_pos = 0;
        self.dc_state = [[0.; 3]; 2];
        self.lp_state = [0.; 2];
        self.tick = 0;
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        LATENCY as u64
    }
}
