//! Mastering & creative tape machine: head bump, biased 2x saturation, HF compression, wow/flutter, crosstalk.

mod step;

use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_graph::{HostContext, Plugin, PluginDescriptor, PluginInstance, ProcessContext};

use crate::effects::{controls::Controls, fractional::FractionalDelay, oversample::Oversampler2x};
use step::{process_tape_channel_2x, tape_descriptor, TapeStepParams, UnsettledTapeSlices, TABLE};

pub struct TapePlugin;
impl Plugin for TapePlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        tape_descriptor()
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
        let v = *instance.controls.current();
        instance.update_head_bump(v[0] < 0.5, v[3], v[4]);
        Ok(Box::new(instance))
    }
}

struct Instance {
    rate: f64,
    controls: Controls<11>,
    head_bump: [BiquadF64; 2],
    bump_settings: Option<(bool, f64, f64)>,
    os: [Oversampler2x; 2],
    lines: [FractionalDelay; 2],
    phase: [[f64; 2]; 2],
    dc_low: [f64; 2],
    low: [f64; 2],
    hf_det_low: [f64; 2],
    hf_env: [f64; 2],
    ch_buf: [Vec<f32>; 2],
    drive_buf: Vec<f64>,
    bias_tanh_buf: Vec<f64>,
    hf_comp_buf: Vec<f64>,
    tone_buf: Vec<f64>,
    wow_buf: Vec<f64>,
    flutter_buf: Vec<f64>,
    crosstalk_buf: Vec<f64>,
    out_buf: Vec<f64>,
    speed15_buf: Vec<bool>,
    latency: usize,
    tick: u8,
}

impl Instance {
    fn new(rate: f64, block: u32) -> Self {
        let len = (block as usize).max(1);
        let unity = design(BiquadKind::Peak, rate, 75., 1.1, 0.);
        Self {
            rate,
            controls: Controls::new(&TABLE, rate),
            head_bump: [BiquadF64::new(unity), BiquadF64::new(unity)],
            bump_settings: None,
            os: std::array::from_fn(|_| Oversampler2x::new(len)),
            lines: std::array::from_fn(|_| FractionalDelay::new((rate * 0.02) as usize + 8)),
            phase: [[0.; 2]; 2],
            dc_low: [0.; 2],
            low: [0.; 2],
            hf_det_low: [0.; 2],
            hf_env: [0.; 2],
            ch_buf: [vec![0.; len], vec![0.; len]],
            drive_buf: vec![1.; len],
            bias_tanh_buf: vec![0.; len],
            hf_comp_buf: vec![0.; len],
            tone_buf: vec![12000.; len],
            wow_buf: vec![0.15; len],
            flutter_buf: vec![0.1; len],
            crosstalk_buf: vec![0.; len],
            out_buf: vec![1.; len],
            speed15_buf: vec![false; len],
            latency: (rate * 0.005).round() as usize,
            tick: 0,
        }
    }

    fn update_head_bump(&mut self, speed15: bool, bump_db_raw: f64, bump_hz_raw: f64) {
        let settings = (speed15, bump_db_raw, bump_hz_raw);
        if self.bump_settings == Some(settings) {
            return;
        }
        self.bump_settings = Some(settings);
        let bump_hz = bump_hz_raw * if speed15 { 0.85 } else { 1. };
        let bump_db = bump_db_raw + if speed15 && bump_db_raw > 0. { 1.2 } else { 0. };
        let c = design(BiquadKind::Peak, self.rate, bump_hz, 1.1, bump_db);
        for b in &mut self.head_bump {
            b.set_coeffs(c);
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
        self.os = std::array::from_fn(|_| Oversampler2x::new(len));
        self.lines = std::array::from_fn(|_| FractionalDelay::new((rate * 0.02) as usize + 8));
        self.ch_buf = [vec![0.; len], vec![0.; len]];
        self.drive_buf = vec![1.; len];
        self.bias_tanh_buf = vec![0.; len];
        self.hf_comp_buf = vec![0.; len];
        self.tone_buf = vec![12000.; len];
        self.wow_buf = vec![0.15; len];
        self.flutter_buf = vec![0.1; len];
        self.crosstalk_buf = vec![0.; len];
        self.out_buf = vec![1.; len];
        self.speed15_buf = vec![false; len];
        self.latency = (rate * 0.005).round() as usize;
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        if ctx.frames == 0 {
            return;
        }
        let max_chunk = self.drive_buf.len().max(1);
        let rate2x = self.rate * 2.;
        let hf_att = 1. - (-1. / (0.002 * rate2x)).exp();
        let hf_rel = 1. - (-1. / (0.050 * rate2x)).exp();
        let hf_det_c = 1. - (-std::f64::consts::TAU * 3500. / rate2x).exp();
        let dc_c = 1. - (-std::f64::consts::TAU * 10. / rate2x).exp();
        let latency = self.latency as f64 * 2.;
        let mut offset = 0usize;
        while offset < ctx.frames {
            let frames = max_chunk.min(ctx.frames - offset);
            let settled = self.controls.is_settled();
            let mut settled_params = TapeStepParams {
                latency,
                rate2x,
                drv: 1.0,
                bias_tanh: 0.0,
                hf_c: 0.0,
                base_tone: 12000.0,
                const_coeff: 0.0,
                w_amt: 0.0,
                fl_amt: 0.0,
                hf_det_c,
                hf_att,
                hf_rel,
                dc_c,
            };
            let (mut bleed_c, mut gain_c) = (0.0f64, 1.0f64);
            if settled {
                let v = *self.controls.current();
                let sp15 = v[0] < 0.5;
                // A partial block can leave every later block start off the
                // 32-frame control grid. Apply any changed settings now.
                self.update_head_bump(sp15, v[3], v[4]);
                self.tick = (self.tick.wrapping_add(frames as u8)) & 31;
                let bypass =
                    v[3] == 0.0 && self.head_bump[0].is_silent() && self.head_bump[1].is_silent();
                for ch in 0..2 {
                    let src = &ctx.inputs[ch][offset..offset + frames];
                    if bypass {
                        for (dst, &s) in self.ch_buf[ch][..frames].iter_mut().zip(src) {
                            *dst = if s.is_finite() { s } else { 0.0 };
                        }
                    } else {
                        for (dst, &s) in self.ch_buf[ch][..frames].iter_mut().zip(src) {
                            let clean = if s.is_finite() { s } else { 0.0 };
                            *dst = self.head_bump[ch].next(clean);
                        }
                    }
                }
                settled_params.drv = 10f64.powf(v[1] / 20.);
                settled_params.bias_tanh = (v[2] * 0.45).tanh();
                settled_params.hf_c = v[5];
                settled_params.base_tone = v[6] * if sp15 { 0.82 } else { 1. };
                if settled_params.hf_c == 0.0 {
                    let cutoff = settled_params.base_tone.clamp(600., rate2x * 0.225);
                    settled_params.const_coeff =
                        1. - (-std::f64::consts::TAU * cutoff / rate2x).exp();
                }
                settled_params.w_amt = 0.001 * v[7];
                settled_params.fl_amt = 0.00012 * v[8];
                bleed_c = v[9];
                gain_c = crate::effects::db_to_linear_f64(v[10]);
            } else {
                for n in 0..frames {
                    let v = self.controls.next();
                    let speed15 = v[0] < 0.5;
                    if self.tick == 0
                        || self.controls.is_settled()
                        || self
                            .bump_settings
                            .is_none_or(|(speed, ..)| speed != speed15)
                    {
                        self.update_head_bump(speed15, v[3], v[4]);
                    }
                    self.tick = (self.tick + 1) & 31;
                    self.speed15_buf[n] = speed15;
                    self.drive_buf[n] = 10f64.powf(v[1] / 20.);
                    self.bias_tanh_buf[n] = (v[2] * 0.45).tanh();
                    self.hf_comp_buf[n] = v[5];
                    self.tone_buf[n] = v[6];
                    self.wow_buf[n] = v[7];
                    self.flutter_buf[n] = v[8];
                    self.crosstalk_buf[n] = v[9];
                    self.out_buf[n] = crate::effects::db_to_linear_f64(v[10]);
                    for ch in 0..2 {
                        let raw = ctx.inputs[ch][offset + n];
                        let clean = if raw.is_finite() { raw } else { 0.0 };
                        self.ch_buf[ch][n] = self.head_bump[ch].next(clean);
                    }
                }
            }
            let slices = UnsettledTapeSlices {
                drive: &self.drive_buf[..frames],
                bias_tanh: &self.bias_tanh_buf[..frames],
                hf_comp: &self.hf_comp_buf[..frames],
                tone: &self.tone_buf[..frames],
                wow: &self.wow_buf[..frames],
                flutter: &self.flutter_buf[..frames],
                speed15: &self.speed15_buf[..frames],
            };
            for ch in 0..2 {
                process_tape_channel_2x(
                    &mut self.os[ch],
                    &mut self.ch_buf[ch][..frames],
                    &mut self.phase[ch],
                    &mut self.lines[ch],
                    &mut self.dc_low[ch],
                    &mut self.low[ch],
                    &mut self.hf_det_low[ch],
                    &mut self.hf_env[ch],
                    settled,
                    &settled_params,
                    &slices,
                );
            }
            for n in 0..frames {
                let (l, r) = (f64::from(self.ch_buf[0][n]), f64::from(self.ch_buf[1][n]));
                let bleed = if settled {
                    bleed_c
                } else {
                    self.crosstalk_buf[n]
                };
                let gain = if settled { gain_c } else { self.out_buf[n] };
                ctx.outputs[0][offset + n] = ((l * (1. - bleed * 0.5) + r * bleed) * gain) as f32;
                ctx.outputs[1][offset + n] = ((r * (1. - bleed * 0.5) + l * bleed) * gain) as f32;
            }
            offset += frames;
        }
    }

    fn reset(&mut self) {
        self.controls.reset();
        self.bump_settings = None;
        for b in &mut self.head_bump {
            b.reset();
        }
        for o in &mut self.os {
            o.reset();
        }
        for l in &mut self.lines {
            l.reset();
        }
        self.phase = [[0.; 2]; 2];
        self.dc_low = [0.; 2];
        self.low = [0.; 2];
        self.hf_det_low = [0.; 2];
        self.hf_env = [0.; 2];
        self.tick = 0;
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        self.latency as u64 + crate::effects::oversample::LATENCY_2X as u64
    }
}
