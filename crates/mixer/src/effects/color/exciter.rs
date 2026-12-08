//! 3-band LR4 phase-compensated 4x-oversampled even/odd harmonic exciter.
use crate::effects::{
    controls::{Control as C, Controls},
    crossover::Crossover,
    oversample::Oversampler4x,
};
use oxitone_dsp::ftz::flush_denormal;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

const LATENCY: usize = crate::effects::oversample::LATENCY_4X;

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
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.exciter",
            &TABLE,
            PluginCapabilities::default(),
        )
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
    band_active: [bool; 3],
    split_hz: [f64; 2],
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
            band_active: [false, true, true],
            split_hz: [180., 3200.],
            tick: 0,
        }
    }
}

/// Fast C²-smooth rational Padé approximation of `tanh(x)` clamped to `[-1, 1]`
/// at `|x| = 3` (where `f(3) = 1`, `f'(3) = 0`, `f''(3) = 0`). Auto-vectorizes
/// to 4-wide NEON/SSE without scalar libm calls.
#[inline(always)]
fn fast_tanh(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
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
        let bias_offset = fast_tanh(0.5);
        let mut offset = 0usize;
        while offset < ctx.frames {
            let frames = max_chunk.min(ctx.frames - offset);
            let settled = self.controls.is_settled();
            let (mut const_drive, mut const_amount) = ([1.0f32; 3], [0.0f32; 3]);
            let (mut const_color, mut const_lp_coeff, mut const_out) = (0.0f32, 0.0f32, 1.0f32);
            if settled {
                let v = *self.controls.current();
                let low_hz = v[0].min(v[1] * 0.8);
                if self.split_hz != [low_hz, v[1]] {
                    self.split_hz = [low_hz, v[1]];
                    for s in &mut self.split {
                        s.update(self.rate, low_hz, v[1]);
                    }
                }
                self.tick = (self.tick.wrapping_add(frames as u8)) & 31;
                for b in 0..3 {
                    const_drive[b] = crate::effects::db_to_linear(v[2 + b * 2]);
                    const_amount[b] = v[3 + b * 2] as f32;
                }
                const_color = v[8] as f32;
                const_lp_coeff = (1. - (-std::f64::consts::TAU * v[9] / self.rate).exp()) as f32;
                const_out = crate::effects::db_to_linear(v[10]);
            }
            for n in 0..frames {
                if !settled {
                    let v = self.controls.next();
                    if self.tick == 0 {
                        let low_hz = v[0].min(v[1] * 0.8);
                        self.split_hz = [low_hz, v[1]];
                        for s in &mut self.split {
                            s.update(self.rate, low_hz, v[1]);
                        }
                    }
                    self.tick = (self.tick + 1) & 31;
                    for b in 0..3 {
                        self.drive_buf[b][n] = crate::effects::db_to_linear(v[2 + b * 2]);
                        self.amount_buf[b][n] = v[3 + b * 2] as f32;
                    }
                    self.color_buf[n] = v[8] as f32;
                    self.lp_coeff_buf[n] =
                        (1. - (-std::f64::consts::TAU * v[9] / self.rate).exp()) as f32;
                    self.out_buf[n] = crate::effects::db_to_linear(v[10]);
                }
                for ch in 0..2 {
                    let bands = self.split[ch].next(ctx.inputs[ch][offset + n]);
                    for b in 0..3 {
                        self.band_buf[ch][b][n] = bands[b];
                    }
                    self.delayed_dry[ch][n] = self.dry_delay[ch][self.delay_pos];
                    self.dry_delay[ch][self.delay_pos] = bands[0] + bands[1] + bands[2];
                    self.wet_acc[ch][n] = 0.;
                }
                self.delay_pos += 1;
                if self.delay_pos == LATENCY {
                    self.delay_pos = 0;
                }
            }
            for b in 0..3 {
                if settled && const_amount[b] == 0.0 {
                    if self.band_active[b] {
                        for ch in 0..2 {
                            self.os[ch][b].reset();
                            self.dc_state[ch][b] = 0.0;
                            if b == 2 {
                                self.lp_state[ch] = 0.0;
                            }
                        }
                        self.band_active[b] = false;
                    }
                    continue;
                }
                self.band_active[b] = true;
                let (drive_c, amt_c, t_c) =
                    (const_drive[b], const_amount[b], 0.5 * (const_color + 1.));
                let color_buf = &self.color_buf[..frames];
                let drive_buf = &self.drive_buf[b][..frames];
                for ch in 0..2 {
                    let wet = self.os[ch][b].process(
                        &self.band_buf[ch][b][..frames],
                        true,
                        &mut |band| {
                            if settled {
                                let inv_t = 1. - t_c;
                                for sample in band.iter_mut() {
                                    let xd = *sample * drive_c;
                                    *sample = (fast_tanh(xd + 0.5) - bias_offset) * inv_t
                                        + fast_tanh(xd) * t_c;
                                }
                            } else {
                                for (i, sample) in band.iter_mut().enumerate() {
                                    let idx = i / 4;
                                    let xd = *sample * drive_buf[idx];
                                    let t = 0.5 * (color_buf[idx] + 1.);
                                    *sample = (fast_tanh(xd + 0.5) - bias_offset) * (1. - t)
                                        + fast_tanh(xd) * t;
                                }
                            }
                        },
                    );
                    for (n, &value) in wet.iter().enumerate() {
                        self.dc_state[ch][b] = flush_denormal(
                            self.dc_state[ch][b] + (value - self.dc_state[ch][b]) * dc_c,
                        );
                        let clean = value - self.dc_state[ch][b];
                        let shaped = if b == 2 {
                            let lp_c = if settled {
                                const_lp_coeff
                            } else {
                                self.lp_coeff_buf[n]
                            };
                            self.lp_state[ch] = flush_denormal(
                                self.lp_state[ch] + (clean - self.lp_state[ch]) * lp_c,
                            );
                            self.lp_state[ch]
                        } else {
                            clean
                        };
                        let amt = if settled {
                            amt_c
                        } else {
                            self.amount_buf[b][n]
                        };
                        self.wet_acc[ch][n] += shaped * amt;
                    }
                }
            }
            for ch in 0..2 {
                for n in 0..frames {
                    let out_g = if settled { const_out } else { self.out_buf[n] };
                    ctx.outputs[ch][offset + n] =
                        (self.delayed_dry[ch][n] + self.wet_acc[ch][n]) * out_g;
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
        let v = *self.controls.current();
        self.band_active = [v[3] != 0.0, v[5] != 0.0, v[7] != 0.0];
        self.split_hz = [f64::NAN, f64::NAN];
        self.tick = 0;
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        LATENCY as u64
    }
}
