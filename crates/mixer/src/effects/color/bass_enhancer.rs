//! 2x-oversampled psychoacoustic bass enhancer with sub-octave reinforcement and rumble cut.
use crate::effects::{
    controls::{Control as C, Controls},
    crossover::Split,
    oversample::Oversampler2x,
};
use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_dsp::ftz::flush_denormal;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

const LATENCY: usize = crate::effects::oversample::LATENCY_2X;

const TABLE: [C; 8] = [
    C::hz("frequencyHz", "Bass Cutoff", 40., 250., 100.),
    C::linear("harmonics", "Harmonics", 0., 1., 0.45),
    C::db("driveDb", "Drive", 0., 24., 9.),
    C::bipolar("character", "Even / Odd", -1., 1., -0.3),
    C::linear("subAmount", "Sub Weight", 0., 1., 0.2),
    C::hz("rumbleHz", "Rumble Cut", 20., 60., 28.),
    C::linear("dryLow", "Original Bass", 0., 1., 1.),
    C::db("outputDb", "Output", -24., 12., 0.),
];

pub struct BassEnhancerPlugin;
impl Plugin for BassEnhancerPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.bass-enhancer",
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
    controls: Controls<8>,
    split: [Split; 2],
    os: [Oversampler2x; 2],
    sub_lp: [BiquadF64; 2],
    harm_hp: [[BiquadF64; 2]; 2],
    harm_lp: [BiquadF64; 2],
    rumble_hp: [[BiquadF64; 2]; 2],
    low_delay: [[f32; LATENCY]; 2],
    high_delay: [[f32; LATENCY]; 2],
    sub_delay: [[f32; LATENCY]; 2],
    delay_pos: usize,
    low_buf: [Vec<f32>; 2],
    delayed_low: [Vec<f32>; 2],
    delayed_high: [Vec<f32>; 2],
    delayed_sub: [Vec<f32>; 2],
    harm_buf: Vec<f32>,
    drive_buf: Vec<f32>,
    char_buf: Vec<f32>,
    sub_amt_buf: Vec<f32>,
    dry_low_buf: Vec<f32>,
    fc_buf: Vec<f64>,
    rumble_buf: Vec<f64>,
    out_buf: Vec<f32>,
    sub_prev: [f32; 2],
    sub_sign: [f32; 2],
    sub_env: [f64; 2],
    dc_state: [f32; 2],
    tick: u8,
    post_tick: [u8; 2],
}

impl Instance {
    fn new(rate: f64, block: u32) -> Self {
        let len = (block as usize).max(1);
        let q = std::f64::consts::FRAC_1_SQRT_2;
        let slp = design(BiquadKind::Lowpass, rate, 85., q, 0.);
        let hhp = design(BiquadKind::Highpass, rate, 100., q, 0.);
        let hlp = design(BiquadKind::Lowpass, rate, 450., q, 0.);
        let rhp = design(BiquadKind::Highpass, rate, 28., q, 0.);
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            split: [Split::new(rate, 100.), Split::new(rate, 100.)],
            os: std::array::from_fn(|_| Oversampler2x::new(len)),
            sub_lp: [BiquadF64::new(slp), BiquadF64::new(slp)],
            harm_hp: [
                [BiquadF64::new(hhp), BiquadF64::new(hhp)],
                [BiquadF64::new(hhp), BiquadF64::new(hhp)],
            ],
            harm_lp: [BiquadF64::new(hlp), BiquadF64::new(hlp)],
            rumble_hp: [
                [BiquadF64::new(rhp), BiquadF64::new(rhp)],
                [BiquadF64::new(rhp), BiquadF64::new(rhp)],
            ],
            low_delay: [[0.; LATENCY]; 2],
            high_delay: [[0.; LATENCY]; 2],
            sub_delay: [[0.; LATENCY]; 2],
            delay_pos: 0,
            low_buf: [vec![0.; len], vec![0.; len]],
            delayed_low: [vec![0.; len], vec![0.; len]],
            delayed_high: [vec![0.; len], vec![0.; len]],
            delayed_sub: [vec![0.; len], vec![0.; len]],
            harm_buf: vec![0.45; len],
            drive_buf: vec![1.; len],
            char_buf: vec![-0.3; len],
            sub_amt_buf: vec![0.2; len],
            dry_low_buf: vec![1.; len],
            fc_buf: vec![100.; len],
            rumble_buf: vec![28.; len],
            out_buf: vec![1.; len],
            sub_prev: [0.; 2],
            sub_sign: [1.; 2],
            sub_env: [0.; 2],
            dc_state: [0.; 2],
            tick: 0,
            post_tick: [0; 2],
        }
    }
}

impl PluginInstance for Instance {
    fn prepare(&mut self, rate: f64, block: u32) {
        let len = (block as usize).max(1);
        self.rate = rate;
        self.controls.set_rate(rate);
        self.split = [
            Split::new(rate, self.controls.target[0]),
            Split::new(rate, self.controls.target[0]),
        ];
        self.os = std::array::from_fn(|_| Oversampler2x::new(len));
        self.low_buf = [vec![0.; len], vec![0.; len]];
        self.delayed_low = [vec![0.; len], vec![0.; len]];
        self.delayed_high = [vec![0.; len], vec![0.; len]];
        self.delayed_sub = [vec![0.; len], vec![0.; len]];
        self.harm_buf = vec![0.45; len];
        self.drive_buf = vec![1.; len];
        self.char_buf = vec![-0.3; len];
        self.sub_amt_buf = vec![0.2; len];
        self.dry_low_buf = vec![1.; len];
        self.fc_buf = vec![100.; len];
        self.rumble_buf = vec![28.; len];
        self.out_buf = vec![1.; len];
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        if ctx.frames == 0 {
            return;
        }
        let max_chunk = self.drive_buf.len().max(1);
        let sub_atk = 1. - (-1. / (0.005 * self.rate)).exp();
        let sub_rel = 1. - (-1. / (0.060 * self.rate)).exp();
        let dc_c = (1. - (-std::f64::consts::TAU * 20. / self.rate).exp()) as f32;
        let mut offset = 0usize;
        while offset < ctx.frames {
            let frames = max_chunk.min(ctx.frames - offset);
            for n in 0..frames {
                let v = self.controls.next();
                if self.tick == 0 {
                    let q = std::f64::consts::FRAC_1_SQRT_2;
                    let fc = v[0];
                    let slp = design(BiquadKind::Lowpass, self.rate, fc * 0.85, q, 0.);
                    for ch in 0..2 {
                        self.split[ch].update(self.rate, fc);
                        self.sub_lp[ch].set_coeffs(slp);
                    }
                }
                self.tick = (self.tick + 1) & 31;
                self.harm_buf[n] = v[1] as f32;
                self.drive_buf[n] = crate::effects::db_to_linear(v[2]);
                self.char_buf[n] = v[3] as f32;
                self.sub_amt_buf[n] = v[4] as f32;
                self.fc_buf[n] = v[0];
                self.rumble_buf[n] = v[5];
                self.dry_low_buf[n] = v[6] as f32;
                self.out_buf[n] = crate::effects::db_to_linear(v[7]);
                for ch in 0..2 {
                    let [low, high] = self.split[ch].next(ctx.inputs[ch][offset + n]);
                    let abs_l = low.abs() as f64;
                    self.sub_env[ch] += (abs_l - self.sub_env[ch])
                        * if abs_l > self.sub_env[ch] {
                            sub_atk
                        } else {
                            sub_rel
                        };
                    if self.sub_env[ch] < 1e-20 {
                        self.sub_env[ch] = 0.;
                    }
                    if low > 0. && self.sub_prev[ch] <= 0. {
                        self.sub_sign[ch] = -self.sub_sign[ch];
                    }
                    self.sub_prev[ch] = low;
                    let sub_raw = self.sub_lp[ch].next(self.sub_sign[ch] * self.sub_env[ch] as f32);
                    self.low_buf[ch][n] = low;
                    self.delayed_low[ch][n] = self.low_delay[ch][self.delay_pos];
                    self.delayed_high[ch][n] = self.high_delay[ch][self.delay_pos];
                    self.delayed_sub[ch][n] = self.sub_delay[ch][self.delay_pos];
                    self.low_delay[ch][self.delay_pos] = low;
                    self.high_delay[ch][self.delay_pos] = high;
                    self.sub_delay[ch][self.delay_pos] = sub_raw;
                }
                self.delay_pos = (self.delay_pos + 1) % LATENCY;
            }
            let drive = &self.drive_buf[..frames];
            let chars = &self.char_buf[..frames];
            for ch in 0..2 {
                let wet = self.os[ch].process_roundtrip(&self.low_buf[ch][..frames], &mut |band| {
                    for (i, s) in band.iter_mut().enumerate() {
                        let idx = i / 2;
                        let xd = *s * drive[idx];
                        let t = 0.5 * (chars[idx] + 1.);
                        let even = (xd * xd) / (1. + xd * xd) * 1.6;
                        let odd = xd.tanh() - xd / (1. + xd * xd);
                        *s = even * (1. - t) + odd * t;
                    }
                });
                for (n, &value) in wet.iter().enumerate() {
                    if self.post_tick[ch] == 0 {
                        let q = std::f64::consts::FRAC_1_SQRT_2;
                        let fc = self.fc_buf[n];
                        let hhp = design(BiquadKind::Highpass, self.rate, fc, q, 0.);
                        let hlp =
                            design(BiquadKind::Lowpass, self.rate, (fc * 4.5).min(1200.), q, 0.);
                        let rhp =
                            design(BiquadKind::Highpass, self.rate, self.rumble_buf[n], q, 0.);
                        self.harm_hp[ch][0].set_coeffs(hhp);
                        self.harm_hp[ch][1].set_coeffs(hhp);
                        self.harm_lp[ch].set_coeffs(hlp);
                        self.rumble_hp[ch][0].set_coeffs(rhp);
                        self.rumble_hp[ch][1].set_coeffs(rhp);
                    }
                    self.post_tick[ch] = (self.post_tick[ch] + 1) & 31;
                    self.dc_state[ch] =
                        flush_denormal(self.dc_state[ch] + (value - self.dc_state[ch]) * dc_c);
                    let hp1 = self.harm_hp[ch][0].next(value - self.dc_state[ch]);
                    let hp = self.harm_hp[ch][1].next(hp1);
                    let harm = self.harm_lp[ch].next(hp) * self.harm_buf[n] * 1.4;
                    let low_mix = self.delayed_low[ch][n] * self.dry_low_buf[n]
                        + harm
                        + self.delayed_sub[ch][n] * self.sub_amt_buf[n] * 0.85;
                    let summed = low_mix + self.delayed_high[ch][n];
                    let stage1 = self.rumble_hp[ch][0].next(summed);
                    let clean = self.rumble_hp[ch][1].next(stage1);
                    ctx.outputs[ch][offset + n] = clean * self.out_buf[n];
                }
            }
            offset += frames;
        }
    }

    fn reset(&mut self) {
        self.controls.reset();
        for ch in 0..2 {
            self.split[ch].reset();
            self.os[ch].reset();
            self.sub_lp[ch].reset();
            self.harm_hp[ch][0].reset();
            self.harm_hp[ch][1].reset();
            self.harm_lp[ch].reset();
            self.rumble_hp[ch][0].reset();
            self.rumble_hp[ch][1].reset();
        }
        self.low_delay = [[0.; LATENCY]; 2];
        self.high_delay = [[0.; LATENCY]; 2];
        self.sub_delay = [[0.; LATENCY]; 2];
        self.delay_pos = 0;
        self.sub_prev = [0.; 2];
        self.sub_sign = [1.; 2];
        self.sub_env = [0.; 2];
        self.dc_state = [0.; 2];
        self.tick = 0;
        self.post_tick = [0; 2];
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        LATENCY as u64
    }
}
