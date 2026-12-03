//! Stereo-linked 4x lookahead limiter with peak-window hold, bounded recovery,
//! external sidechain detection, and periodic LFO ducking.
use super::{
    controls::{Control as C, Controls},
    lfo_duck::{LfoDucker, LFO_CONTROLS},
    oversample::Oversampler4x,
    peak_window::PeakWindow,
};
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::{f64::consts::TAU, sync::OnceLock};

const TABLE: [C; 5] = [
    C::db("ceilingDb", "Ceiling", -12., 0., -1.),
    C::log("releaseMs", "Release", 5., 1000., 120.),
    C::db("inputDb", "Input", -12., 24., 0.),
    C::db("sidechainGainDb", "Sidechain Gain", -24., 36., 0.),
    C::hz("sidechainHighpassHz", "Detector Highpass", 20., 2000., 20.),
];

pub struct LimiterPlugin;

impl Plugin for LimiterPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        D.get_or_init(|| {
            let mut params = TABLE.map(C::spec).to_vec();
            params.extend(LFO_CONTROLS.map(C::spec));
            super::descriptor(
                "oxitone.limiter",
                params,
                PluginCapabilities {
                    sidechain_input: true,
                    reports_tail: false,
                },
            )
        })
    }

    fn create(&self, h: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(Instance::new(h.sample_rate, h.max_block_size))
    }
}

struct Instance {
    rate: f64,
    max_block: usize,
    controls: Controls<5>,
    lfo: LfoDucker,
    os: [Oversampler4x; 2],
    sc_os: [Oversampler4x; 2],
    delay: [Vec<f32>; 2],
    position: usize,
    peaks: PeakWindow,
    det_low: [f64; 2],
    gain: f32,
}

impl Instance {
    fn new(rate: f64, block: u32) -> Self {
        let max_block = (block as usize).max(1);
        let delay = ((rate * 0.005).round() as usize).max(1) * 4;
        Self {
            rate,
            max_block,
            controls: Controls::new(&TABLE, rate * 4.),
            lfo: LfoDucker::with_preroll(rate * 4., delay + 72),
            os: std::array::from_fn(|_| Oversampler4x::new(max_block)),
            sc_os: std::array::from_fn(|_| Oversampler4x::new(max_block)),
            delay: std::array::from_fn(|_| vec![0.; delay]),
            position: 0,
            peaks: PeakWindow::new(delay),
            det_low: [0.; 2],
            gain: 1.,
        }
    }
}

impl PluginInstance for Instance {
    fn prepare(&mut self, rate: f64, block: u32) {
        let max_block = (block as usize).max(1);
        let delay = ((rate * 0.005).round() as usize).max(1) * 4;
        self.rate = rate;
        self.max_block = max_block;
        self.controls.set_rate(rate * 4.);
        self.lfo.set_rate_with_preroll(rate * 4., delay + 72);
        self.os = std::array::from_fn(|_| Oversampler4x::new(max_block));
        self.sc_os = std::array::from_fn(|_| Oversampler4x::new(max_block));
        self.delay = std::array::from_fn(|_| vec![0.; delay]);
        self.peaks = PeakWindow::new(delay);
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        self.lfo.events(ctx.parameter_events);
        if ctx.frames == 0 {
            return;
        }
        let mut offset = 0usize;
        while offset < ctx.frames {
            let frames = self.max_block.min(ctx.frames - offset);
            let (os_l, os_r) = self.os.split_at_mut(1);
            let left = os_l[0].upsample(&ctx.inputs[0][offset..offset + frames]);
            let right = os_r[0].upsample(&ctx.inputs[1][offset..offset + frames]);
            let sc_slices = match ctx.sidechain {
                Some(sc) if sc.len() >= 2 => {
                    let (sc_l_os, sc_r_os) = self.sc_os.split_at_mut(1);
                    let sc_l = sc_l_os[0].upsample(&sc[0][offset..offset + frames]);
                    let sc_r = sc_r_os[0].upsample(&sc[1][offset..offset + frames]);
                    Some((sc_l, sc_r))
                }
                _ => None,
            };
            for n in 0..frames * 4 {
                let v = self.controls.next();
                let lfo_gain = self.lfo.next();
                let input_gain = super::db_to_linear(v[2]);
                let x = [left[n] * input_gain, right[n] * input_gain];
                let (det_l, det_r) = match &sc_slices {
                    Some((sc_l, sc_r)) => {
                        let sc_gain = super::db_to_linear(v[3]);
                        (sc_l[n] * sc_gain, sc_r[n] * sc_gain)
                    }
                    None => (x[0], x[1]),
                };
                let hp_hz = v[4];
                let det_peak = if hp_hz <= 20.0001 {
                    self.det_low = [0.; 2];
                    let l = if det_l.is_finite() { det_l.abs() } else { 0. };
                    let r = if det_r.is_finite() { det_r.abs() } else { 0. };
                    l.max(r)
                } else {
                    let hp_c = 1. - (-TAU * hp_hz / (self.rate * 4.)).exp();
                    let mut peak = 0f32;
                    for (ch, det_in) in [det_l, det_r].into_iter().enumerate() {
                        let det64 = if det_in.is_finite() {
                            det_in as f64
                        } else {
                            0.
                        };
                        self.det_low[ch] += hp_c * (det64 - self.det_low[ch]);
                        if !self.det_low[ch].is_finite() || self.det_low[ch].abs() < 1e-20 {
                            self.det_low[ch] = 0.;
                        }
                        peak = peak.max(((det64 - self.det_low[ch]) as f32).abs());
                    }
                    peak
                };
                let peak = self.peaks.next(det_peak);
                // 0.92 dB reconstruction reserve, measured again by the export true-peak meter.
                let ceiling = super::db_to_linear(v[0]) * 0.9;
                let target = (ceiling / peak.max(1e-12)).min(1.);
                let coefficient = (-1. / (v[1] * 0.001 * self.rate * 4.)).exp() as f32;
                self.gain = if target < self.gain {
                    target
                } else {
                    target + (self.gain - target) * coefficient
                };
                let total_gain = self.gain * lfo_gain;
                left[n] = self.delay[0][self.position] * total_gain;
                right[n] = self.delay[1][self.position] * total_gain;
                for (ch, value) in x.into_iter().enumerate() {
                    self.delay[ch][self.position] = value;
                }
                self.position = (self.position + 1) % self.delay[0].len();
            }
            ctx.outputs[0][offset..offset + frames].copy_from_slice(os_l[0].downsample(frames));
            ctx.outputs[1][offset..offset + frames].copy_from_slice(os_r[0].downsample(frames));
            offset += frames;
        }
    }

    fn reset(&mut self) {
        self.controls.reset();
        self.lfo.reset();
        for os in &mut self.os {
            os.reset();
        }
        for os in &mut self.sc_os {
            os.reset();
        }
        for d in &mut self.delay {
            d.fill(0.);
        }
        self.peaks.reset();
        self.det_low = [0.; 2];
        self.position = 0;
        self.gain = 1.;
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        (self.delay[0].len() / 4 + 36) as u64
    }
}
