//! High-band 4x-oversampled even/odd harmonic exciter with phase-aligned dry path.
use super::{
    controls::{Control as C, Controls},
    oversample::Oversampler4x,
};
use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_dsp::ftz::flush_denormal;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

const LATENCY: usize = 36;

const TABLE: [C; 6] = [
    C::hz("frequencyHz", "Frequency", 800., 12000., 3200.),
    C::db("driveDb", "Drive", 0., 30., 12.),
    C::bipolar("color", "Harmonic Color", -1., 1., 0.),
    C::linear("amount", "Amount", 0., 1., 0.35),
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
    controls: Controls<6>,
    hp: [BiquadF64; 2],
    os: [Oversampler4x; 2],
    dry_delay: [[f32; LATENCY]; 2],
    delay_pos: usize,
    hp_buf: [Vec<f32>; 2],
    delayed_dry: [Vec<f32>; 2],
    drive_buf: Vec<f32>,
    color_buf: Vec<f32>,
    amount_buf: Vec<f32>,
    lp_coeff_buf: Vec<f32>,
    out_buf: Vec<f32>,
    dc_state: [f32; 2],
    lp_state: [f32; 2],
    tick: u8,
}

impl Instance {
    fn new(rate: f64, block: u32) -> Self {
        let len = (block as usize).max(1);
        let coeffs = design(
            BiquadKind::Highpass,
            rate,
            3200.,
            std::f64::consts::FRAC_1_SQRT_2,
            0.,
        );
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            hp: [BiquadF64::new(coeffs), BiquadF64::new(coeffs)],
            os: std::array::from_fn(|_| Oversampler4x::new(len)),
            dry_delay: [[0.; LATENCY]; 2],
            delay_pos: 0,
            hp_buf: [vec![0.; len], vec![0.; len]],
            delayed_dry: [vec![0.; len], vec![0.; len]],
            drive_buf: vec![0.; len],
            color_buf: vec![0.; len],
            amount_buf: vec![0.; len],
            lp_coeff_buf: vec![0.; len],
            out_buf: vec![0.; len],
            dc_state: [0.; 2],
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
        self.os = std::array::from_fn(|_| Oversampler4x::new(len));
        self.hp_buf = [vec![0.; len], vec![0.; len]];
        self.delayed_dry = [vec![0.; len], vec![0.; len]];
        self.drive_buf = vec![0.; len];
        self.color_buf = vec![0.; len];
        self.amount_buf = vec![0.; len];
        self.lp_coeff_buf = vec![0.; len];
        self.out_buf = vec![0.; len];
        self.reset();
    }
    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        if ctx.frames == 0 {
            return;
        }
        let max_chunk = self.drive_buf.len().max(1);
        let dc_c = (1. - (-std::f64::consts::TAU * 20. / self.rate).exp()) as f32;
        let bias_offset = 0.5_f32.tanh();
        let mut offset = 0usize;
        while offset < ctx.frames {
            let frames = max_chunk.min(ctx.frames - offset);
            for n in 0..frames {
                let v = self.controls.next();
                if self.tick == 0 {
                    let coeffs = design(
                        BiquadKind::Highpass,
                        self.rate,
                        v[0],
                        std::f64::consts::FRAC_1_SQRT_2,
                        0.,
                    );
                    for b in &mut self.hp {
                        b.set_coeffs(coeffs);
                    }
                }
                self.tick = (self.tick + 1) & 31;
                self.drive_buf[n] = super::db_to_linear(v[1]);
                self.color_buf[n] = v[2] as f32;
                self.amount_buf[n] = v[3] as f32;
                self.lp_coeff_buf[n] =
                    (1. - (-std::f64::consts::TAU * v[4] / self.rate).exp()) as f32;
                self.out_buf[n] = super::db_to_linear(v[5]);
                for ch in 0..2 {
                    let x = ctx.inputs[ch][offset + n];
                    self.hp_buf[ch][n] = self.hp[ch].next(x);
                    self.delayed_dry[ch][n] = self.dry_delay[ch][self.delay_pos];
                    self.dry_delay[ch][self.delay_pos] = x;
                }
                self.delay_pos = (self.delay_pos + 1) % LATENCY;
            }
            let drive_buf = &self.drive_buf[..frames];
            let color_buf = &self.color_buf[..frames];
            for ch in 0..2 {
                let wet = self.os[ch].process(&self.hp_buf[ch][..frames], true, &mut |band| {
                    for (i, sample) in band.iter_mut().enumerate() {
                        let idx = i / 4;
                        let xd = *sample * drive_buf[idx];
                        let t = 0.5 * (color_buf[idx] + 1.);
                        let even = (xd + 0.5).tanh() - bias_offset;
                        let odd = xd.tanh();
                        *sample = even * (1. - t) + odd * t;
                    }
                });
                for (n, &value) in wet.iter().enumerate() {
                    self.dc_state[ch] =
                        flush_denormal(self.dc_state[ch] + (value - self.dc_state[ch]) * dc_c);
                    let high = value - self.dc_state[ch];
                    self.lp_state[ch] = flush_denormal(
                        self.lp_state[ch] + (high - self.lp_state[ch]) * self.lp_coeff_buf[n],
                    );
                    ctx.outputs[ch][offset + n] = (self.delayed_dry[ch][n]
                        + self.lp_state[ch] * self.amount_buf[n])
                        * self.out_buf[n];
                }
            }
            offset += frames;
        }
    }
    fn reset(&mut self) {
        self.controls.reset();
        for b in &mut self.hp {
            b.reset();
        }
        for os in &mut self.os {
            os.reset();
        }
        self.dry_delay = [[0.; LATENCY]; 2];
        self.delay_pos = 0;
        self.dc_state = [0.; 2];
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
