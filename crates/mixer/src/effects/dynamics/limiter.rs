//! Stereo-linked 4x lookahead limiter with peak-window hold, a gain ramp across the lookahead,
//! bounded recovery, external sidechain detection, and periodic LFO ducking.
use crate::effects::{
    controls::{Control as C, Controls},
    gain_ramp::GainRamp,
    lfo_duck::{LfoDucker, LFO_CONTROLS},
    oversample::{Oversampler4x, LATENCY_4X},
    peak_window::PeakWindow,
};

/// Narrow reconstruction reserve below the user ceiling for two-stage 4x->1x
/// half-band downsample Gibbs ripple (~-0.13 dB instead of a hidden -0.92 dB attenuation).
const RECONSTRUCTION_MARGIN: f32 = 0.985;
/// Upsampler portion of `Oversampler4x` round-trip latency in base-rate frames.
const UP_LATENCY_BASE: usize = LATENCY_4X / 2;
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
        oxitone_graph::cached_descriptor(&D, || {
            let mut params = TABLE.map(C::spec).to_vec();
            params.extend(LFO_CONTROLS.map(C::spec));
            crate::effects::descriptor(
                "oxitone.limiter",
                params,
                PluginCapabilities {
                    sidechain_input: true,
                    reports_tail: false,
                    transport_aware: true,
                    ..Default::default()
                },
            )
        })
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
        instance.lfo.snap_map(parameters);
        Ok(Box::new(instance))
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
    ramp: GainRamp,
    det_low: [f64; 2],
    gain: f64,
}

impl Instance {
    fn new(rate: f64, block: u32) -> Self {
        let max_block = (block as usize).max(1);
        let delay = ((rate * 0.005).round() as usize).max(1) * 4;
        Self {
            rate,
            max_block,
            controls: Controls::new(&TABLE, rate * 4.),
            lfo: LfoDucker::with_preroll(rate * 4., delay + UP_LATENCY_BASE * 4),
            os: std::array::from_fn(|_| Oversampler4x::new(max_block)),
            sc_os: std::array::from_fn(|_| Oversampler4x::new(max_block)),
            delay: std::array::from_fn(|_| vec![0.; delay]),
            position: 0,
            peaks: PeakWindow::new(delay),
            ramp: GainRamp::new(delay),
            det_low: [0.; 2],
            gain: 1.,
        }
    }
}

impl PluginInstance for Instance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }

    fn prepare(&mut self, rate: f64, block: u32) {
        let max_block = (block as usize).max(1);
        let delay = ((rate * 0.005).round() as usize).max(1) * 4;
        self.rate = rate;
        self.max_block = max_block;
        self.controls.set_rate(rate * 4.);
        self.lfo
            .set_rate_with_preroll(rate * 4., delay + UP_LATENCY_BASE * 4);
        self.os = std::array::from_fn(|_| Oversampler4x::new(max_block));
        self.sc_os = std::array::from_fn(|_| Oversampler4x::new(max_block));
        self.delay = std::array::from_fn(|_| vec![0.; delay]);
        self.peaks = PeakWindow::new(delay);
        self.ramp = GainRamp::new(delay);
        self.reset();
    }

    fn sync_lookahead_frames(&self) -> u64 {
        (self.delay[0].len() / 4 + UP_LATENCY_BASE) as u64
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        self.lfo.events(ctx.parameter_events);
        self.lfo.set_block_beat(
            ctx.transport.and_then(|t| t.beat_lock_window()),
            ctx.frames * 4,
        );
        if ctx.frames == 0 {
            return;
        }
        crate::effects::pass_inputs(ctx);
        let mut offset = 0usize;
        while offset < ctx.frames {
            let frames = self.max_block.min(ctx.frames - offset);
            let (os_l, os_r) = self.os.split_at_mut(1);
            let left = os_l[0].upsample(&ctx.outputs[0][offset..offset + frames]);
            let right = os_r[0].upsample(&ctx.outputs[1][offset..offset + frames]);
            let sc_slices = match ctx.sidechain {
                Some(sc) if sc.len() >= 2 => {
                    let (sc_l_os, sc_r_os) = self.sc_os.split_at_mut(1);
                    let sc_l = sc_l_os[0].upsample(&sc[0][offset..offset + frames]);
                    let sc_r = sc_r_os[0].upsample(&sc[1][offset..offset + frames]);
                    Some((sc_l, sc_r))
                }
                _ => None,
            };
            let delay_len = self.delay[0].len();
            let steps = frames * 4;
            let settled = self.controls.is_settled();
            let lfo_idle = self.lfo.try_skip_idle(steps);
            let mut input_gain = 1.0f32;
            let mut sc_gain = 1.0f32;
            let mut hp_hz = 20.0f64;
            let mut hp_c = 0.0f64;
            let mut ceiling = 0.9f64;
            let mut release_coeff = 0.0f64;
            if settled {
                let v = *self.controls.current();
                input_gain = crate::effects::db_to_linear(v[2]);
                sc_gain = if sc_slices.is_some() {
                    crate::effects::db_to_linear(v[3])
                } else {
                    1.0
                };
                hp_hz = v[4];
                if hp_hz > 20.0001 {
                    hp_c = 1. - (-TAU * hp_hz / (self.rate * 4.)).exp();
                } else {
                    self.det_low = [0.; 2];
                }
                ceiling = f64::from(crate::effects::db_to_linear(v[0]) * RECONSTRUCTION_MARGIN);
                release_coeff = (-1. / (v[1] * 0.001 * self.rate * 4.)).exp();
            }
            for n in 0..steps {
                if !settled {
                    let v = self.controls.next();
                    input_gain = crate::effects::db_to_linear(v[2]);
                    if sc_slices.is_some() {
                        sc_gain = crate::effects::db_to_linear(v[3]);
                    }
                    hp_hz = v[4];
                    if hp_hz > 20.0001 {
                        hp_c = 1. - (-TAU * hp_hz / (self.rate * 4.)).exp();
                    }
                    ceiling = f64::from(crate::effects::db_to_linear(v[0]) * RECONSTRUCTION_MARGIN);
                    release_coeff = (-1. / (v[1] * 0.001 * self.rate * 4.)).exp();
                }
                let lfo_gain = if lfo_idle { 1.0 } else { self.lfo.next() };
                let xl = left[n] * input_gain;
                let xr = right[n] * input_gain;
                let x = [
                    if xl.is_finite() { xl } else { 0.0 },
                    if xr.is_finite() { xr } else { 0.0 },
                ];
                let (det_l, det_r) = match &sc_slices {
                    Some((sc_l, sc_r)) => (sc_l[n] * sc_gain, sc_r[n] * sc_gain),
                    None => (x[0], x[1]),
                };
                let det_peak = if hp_hz <= 20.0001 {
                    if !settled {
                        self.det_low = [0.; 2];
                    }
                    let l = if det_l.is_finite() { det_l.abs() } else { 0. };
                    let r = if det_r.is_finite() { det_r.abs() } else { 0. };
                    l.max(r)
                } else {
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
                let peak = f64::from(self.peaks.next(det_peak));
                let target = (ceiling / peak.max(1e-12)).min(1.0);
                self.gain = if target < self.gain {
                    target
                } else {
                    let next = target + (self.gain - target) * release_coeff;
                    if (target - next).abs() < 1e-12 {
                        target
                    } else {
                        next
                    }
                };
                // `self.gain` drops at once and recovers slowly. The ramp turns each drop into a
                // slope that ends as the peak leaves the delay.
                let total_gain = self.ramp.next(self.gain as f32) * lfo_gain;
                let pos = self.position;
                left[n] = self.delay[0][pos] * total_gain;
                right[n] = self.delay[1][pos] * total_gain;
                self.delay[0][pos] = x[0];
                self.delay[1][pos] = x[1];
                self.position = if pos + 1 == delay_len { 0 } else { pos + 1 };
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
        self.ramp.reset();
        self.det_low = [0.; 2];
        self.position = 0;
        self.gain = 1.;
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        (self.delay[0].len() / 4 + LATENCY_4X) as u64
    }
}
