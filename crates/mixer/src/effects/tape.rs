//! Mastering & creative tape machine: head bump, biased 2x saturation, HF compression, wow/flutter, crosstalk.
use super::{
    controls::{Control as C, Controls},
    fractional::FractionalDelay,
    oversample::Oversampler2x,
};
use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

const TABLE: [C; 11] = [
    C::choice("speed", "Tape Speed", 1., 1.),
    C::db("driveDb", "Drive", 0., 24., 6.),
    C::bipolar("bias", "Bias", -1., 1., 0.),
    C::db("headBumpDb", "Head Bump", 0., 9., 0.),
    C::hz("headBumpHz", "Bump Freq", 40., 150., 75.),
    C::linear("hfComp", "HF Compression", 0., 1., 0.),
    C::hz("toneHz", "Bandwidth", 1000., 20000., 12000.),
    C::linear("wow", "Wow", 0., 1., 0.15),
    C::linear("flutter", "Flutter", 0., 1., 0.1),
    C::linear("crosstalk", "Crosstalk", 0., 0.2, 0.),
    C::db("outputDb", "Output", -24., 12., 0.),
];

pub struct TapePlugin;
impl Plugin for TapePlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        D.get_or_init(|| {
            super::descriptor(
                "oxitone.tape",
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
    head_bump: [BiquadF64; 2],
    os: [Oversampler2x; 2],
    lines: [FractionalDelay; 2],
    phase: [[f64; 2]; 2],
    low: [f64; 2],
    hf_det_low: [f64; 2],
    hf_env: [f64; 2],
    ch_buf: [Vec<f32>; 2],
    drive_buf: Vec<f64>,
    bias_buf: Vec<f64>,
    hf_comp_buf: Vec<f64>,
    tone_buf: Vec<f64>,
    wow_buf: Vec<f64>,
    flutter_buf: Vec<f64>,
    crosstalk_buf: Vec<f32>,
    out_buf: Vec<f32>,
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
            os: std::array::from_fn(|_| Oversampler2x::new(len)),
            lines: std::array::from_fn(|_| FractionalDelay::new((rate * 0.02) as usize + 8)),
            phase: [[0.; 2]; 2],
            low: [0.; 2],
            hf_det_low: [0.; 2],
            hf_env: [0.; 2],
            ch_buf: [vec![0.; len], vec![0.; len]],
            drive_buf: vec![1.; len],
            bias_buf: vec![0.; len],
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
}

impl PluginInstance for Instance {
    fn prepare(&mut self, rate: f64, block: u32) {
        let len = (block as usize).max(1);
        self.rate = rate;
        self.controls.set_rate(rate);
        self.os = std::array::from_fn(|_| Oversampler2x::new(len));
        self.lines = std::array::from_fn(|_| FractionalDelay::new((rate * 0.02) as usize + 8));
        self.ch_buf = [vec![0.; len], vec![0.; len]];
        self.drive_buf = vec![1.; len];
        self.bias_buf = vec![0.; len];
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
        let latency = self.latency as f64 * 2.;
        let mut offset = 0usize;
        while offset < ctx.frames {
            let frames = max_chunk.min(ctx.frames - offset);
            for n in 0..frames {
                let v = self.controls.next();
                let speed15 = v[0] < 0.5;
                if self.tick == 0 {
                    let bump_hz = v[4] * if speed15 { 0.85 } else { 1. };
                    let bump_db = v[3] + if speed15 && v[3] > 0. { 1.2 } else { 0. };
                    let c = design(BiquadKind::Peak, self.rate, bump_hz, 1.1, bump_db);
                    for b in &mut self.head_bump {
                        b.set_coeffs(c);
                    }
                }
                self.tick = (self.tick + 1) & 31;
                self.speed15_buf[n] = speed15;
                self.drive_buf[n] = 10f64.powf(v[1] / 20.);
                self.bias_buf[n] = v[2] * 0.45;
                self.hf_comp_buf[n] = v[5];
                self.tone_buf[n] = v[6];
                self.wow_buf[n] = v[7];
                self.flutter_buf[n] = v[8];
                self.crosstalk_buf[n] = v[9] as f32;
                self.out_buf[n] = super::db_to_linear(v[10]);
                for ch in 0..2 {
                    self.ch_buf[ch][n] = self.head_bump[ch].next(ctx.inputs[ch][offset + n]);
                }
            }
            let drive = &self.drive_buf[..frames];
            let bias = &self.bias_buf[..frames];
            let hf_comp = &self.hf_comp_buf[..frames];
            let tone = &self.tone_buf[..frames];
            let wow = &self.wow_buf[..frames];
            let flutter = &self.flutter_buf[..frames];
            let speed15 = &self.speed15_buf[..frames];
            for ch in 0..2 {
                let phase = &mut self.phase[ch];
                let line = &mut self.lines[ch];
                let low = &mut self.low[ch];
                let hf_det = &mut self.hf_det_low[ch];
                let hf_env = &mut self.hf_env[ch];
                let output =
                    self.os[ch].process_roundtrip(&self.ch_buf[ch][..frames], &mut |band| {
                        for (i, x) in band.iter_mut().enumerate() {
                            let idx = i / 2;
                            let w = (std::f64::consts::TAU * phase[0]).sin()
                                + 0.2 * (std::f64::consts::TAU * phase[0] * 3.).sin();
                            let fl = (std::f64::consts::TAU * phase[1]).sin();
                            let delayed = line.read(
                                latency
                                    + rate2x * (0.001 * wow[idx] * w + 0.00012 * flutter[idx] * fl),
                            );
                            let b = bias[idx];
                            let driven = (*x as f64 * drive[idx] + b).tanh() - b.tanh();
                            *hf_det += hf_det_c * (driven - *hf_det);
                            if hf_det.abs() < 1e-20 {
                                *hf_det = 0.;
                            }
                            let high_part = (driven - *hf_det).abs();
                            *hf_env += (high_part - *hf_env)
                                * if high_part > *hf_env { hf_att } else { hf_rel };
                            if *hf_env < 1e-20 {
                                *hf_env = 0.;
                            }
                            let speed_scale = if speed15[idx] { 0.82 } else { 1. };
                            let cutoff = (tone[idx] * speed_scale
                                / (1. + hf_comp[idx] * 6. * (*hf_env).min(2.)))
                            .clamp(600., rate2x * 0.225);
                            let coeff = 1. - (-std::f64::consts::TAU * cutoff / rate2x).exp();
                            *low += coeff * (driven - *low);
                            if low.abs() < 1e-20 {
                                *low = 0.;
                            }
                            line.push(*low as f32);
                            *x = delayed;
                            phase[0] = (phase[0] + 0.37 / rate2x).fract();
                            phase[1] = (phase[1] + 6.71 / rate2x).fract();
                        }
                    });
                self.ch_buf[ch][..frames].copy_from_slice(output);
            }
            for n in 0..frames {
                let l = self.ch_buf[0][n];
                let r = self.ch_buf[1][n];
                let bleed = self.crosstalk_buf[n];
                let gain = self.out_buf[n];
                ctx.outputs[0][offset + n] = (l * (1. - bleed * 0.5) + r * bleed) * gain;
                ctx.outputs[1][offset + n] = (r * (1. - bleed * 0.5) + l * bleed) * gain;
            }
            offset += frames;
        }
    }

    fn reset(&mut self) {
        self.controls.reset();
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
        self.low = [0.; 2];
        self.hf_det_low = [0.; 2];
        self.hf_env = [0.; 2];
        self.tick = 0;
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        self.latency as u64 + 24
    }
}
