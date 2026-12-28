//! 2x-oversampled psychoacoustic bass enhancer with sub-octave reinforcement and rumble cut.

mod descriptor;

use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_dsp::ftz::flush_denormal_f64;
use oxitone_dsp::gain_pan::stereo_to_mono;
use oxitone_graph::{HostContext, Plugin, PluginDescriptor, PluginInstance, ProcessContext};

use crate::effects::{controls::Controls, crossover::Split, oversample::Oversampler2x};
use descriptor::{bass_enhancer_descriptor, shape_bass_harmonics, TABLE};

const LATENCY: usize = crate::effects::oversample::LATENCY_2X;

pub struct BassEnhancerPlugin;
impl Plugin for BassEnhancerPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        bass_enhancer_descriptor()
    }
    fn create(&self, h: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(Instance::new(h.sample_rate, h.max_block_size))
    }
    fn try_create_configured(
        &self,
        h: &HostContext,
        parameters: &std::collections::BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
    ) -> Result<Box<dyn PluginInstance>, oxitone_core::OxitoneError> {
        crate::effects::reject_state(state)?;
        let mut instance = Instance::new(h.sample_rate, h.max_block_size);
        instance.controls.snap_map(parameters);
        let fc = instance.controls.target[0];
        instance.split = [Split::new(h.sample_rate, fc), Split::new(h.sample_rate, fc)];
        Ok(Box::new(instance))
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
    sub_armed: bool,
    sub_sign: f32,
    sub_env: [f64; 2],
    dc_state: [f64; 2],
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
            sub_armed: true,
            sub_sign: 1.,
            sub_env: [0.; 2],
            dc_state: [0.; 2],
            tick: 0,
            post_tick: [0; 2],
        }
    }
}

impl PluginInstance for Instance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }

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
        let dc_c = 1. - (-std::f64::consts::TAU * 20. / self.rate).exp();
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
                let in0 = if ctx.inputs[0][offset + n].is_finite() {
                    ctx.inputs[0][offset + n]
                } else {
                    0.0
                };
                let in1 = if ctx.inputs[1][offset + n].is_finite() {
                    ctx.inputs[1][offset + n]
                } else {
                    0.0
                };
                let split_bands = [self.split[0].next(in0), self.split[1].next(in1)];
                let low_mono = stereo_to_mono(split_bands[0][0], split_bands[1][0]);
                if self.sub_armed && low_mono > 1e-4 {
                    self.sub_sign = -self.sub_sign;
                    self.sub_armed = false;
                } else if low_mono < -1e-4 {
                    self.sub_armed = true;
                }
                for ch in 0..2 {
                    let [low, high] = split_bands[ch];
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
                    let sub_raw = self.sub_lp[ch].next(self.sub_sign * self.sub_env[ch] as f32);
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
                        *s = shape_bass_harmonics(*s, drive[idx], chars[idx]);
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
                    let v64 = f64::from(value);
                    self.dc_state[ch] =
                        flush_denormal_f64(self.dc_state[ch] + (v64 - self.dc_state[ch]) * dc_c);
                    let hp1 = self.harm_hp[ch][0].next((v64 - self.dc_state[ch]) as f32);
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
        self.sub_armed = true;
        self.sub_sign = 1.;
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
