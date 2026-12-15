//! 4x-oversampled 5ms-lookahead mastering maximizer with pull-down threshold, pre-gain density
//! character, a gain ramp across the lookahead, program-dependent release, and variable stereo link.
use crate::effects::{
    controls::{Control as C, Controls},
    gain_ramp::GainRamp,
    oversample::{Oversampler4x, LATENCY_4X},
    peak_window::PeakWindow,
};

/// Narrow reconstruction reserve below the selected ceiling for two-stage 4x->1x
/// half-band downsample Gibbs ripple (~-0.13 dB).
const RECONSTRUCTION_MARGIN: f32 = 0.985;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};
use std::sync::OnceLock;

const TABLE: [C; 5] = [
    C::db("thresholdDb", "Threshold", -36., 0., -6.),
    C::db("ceilingDb", "Ceiling", -12., 0., -1.),
    C::linear("character", "Character", 0., 1., 0.25),
    C::log("releaseMs", "Release", 5., 1000., 120.),
    C::linear("stereoLink", "Stereo Link", 0., 1., 1.),
];

pub struct MaximizerPlugin;
impl Plugin for MaximizerPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        static D: OnceLock<PluginDescriptor> = OnceLock::new();
        crate::effects::cached_table_descriptor(
            &D,
            "oxitone.maximizer",
            &TABLE,
            PluginCapabilities::default(),
        )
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
        Ok(Box::new(instance))
    }
}

struct Instance {
    rate: f64,
    max_block: usize,
    controls: Controls<5>,
    os: [Oversampler4x; 2],
    delay: [Vec<f32>; 2],
    position: usize,
    peaks: [PeakWindow; 2],
    ramps: [GainRamp; 2],
    gain: [f64; 2],
    slow_gain: [f64; 2],
}

impl Instance {
    fn new(rate: f64, block: u32) -> Self {
        let max_block = (block as usize).max(1);
        let delay = ((rate * 0.005).round() as usize).max(1) * 4;
        Self {
            rate,
            max_block,
            controls: Controls::new(&TABLE, rate * 4.),
            os: std::array::from_fn(|_| Oversampler4x::new(max_block)),
            delay: std::array::from_fn(|_| vec![0.; delay]),
            position: 0,
            peaks: std::array::from_fn(|_| PeakWindow::new(delay)),
            ramps: std::array::from_fn(|_| GainRamp::new(delay)),
            gain: [1.; 2],
            slow_gain: [1.; 2],
        }
    }
}

impl PluginInstance for Instance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }
    fn prepare(&mut self, rate: f64, block: u32) {
        let max_block = (block as usize).max(1);
        self.rate = rate;
        self.max_block = max_block;
        self.controls.set_rate(rate * 4.);
        let delay = ((rate * 0.005).round() as usize).max(1) * 4;
        self.os = std::array::from_fn(|_| Oversampler4x::new(max_block));
        self.delay = std::array::from_fn(|_| vec![0.; delay]);
        self.peaks = std::array::from_fn(|_| PeakWindow::new(delay));
        self.ramps = std::array::from_fn(|_| GainRamp::new(delay));
        self.reset();
    }
    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.controls.events(ctx.parameter_events);
        if ctx.frames == 0 {
            return;
        }
        crate::effects::pass_inputs(ctx);
        let slow_atk = (-1. / (0.015 * self.rate * 4.)).exp();
        let mut offset = 0usize;
        while offset < ctx.frames {
            let frames = self.max_block.min(ctx.frames - offset);
            let (os_l, os_r) = self.os.split_at_mut(1);
            let left = os_l[0].upsample(&ctx.outputs[0][offset..offset + frames]);
            let right = os_r[0].upsample(&ctx.outputs[1][offset..offset + frames]);
            let delay_len = self.delay[0].len();
            let settled = self.controls.is_settled();
            let mut push = 1.0f32;
            let mut ceiling = 0.9f32;
            let mut char_amt = 0.0f32;
            let mut link = 1.0f64;
            let mut fast_c = 0.0f64;
            let mut slow_c = 0.0f64;
            if settled {
                let v = *self.controls.current();
                push = crate::effects::db_to_linear(v[1] - v[0]);
                ceiling = crate::effects::db_to_linear(v[1])
                    * (RECONSTRUCTION_MARGIN - 0.11 * v[2] as f32);
                char_amt = v[2] as f32;
                link = v[4];
                fast_c = (-1. / ((v[3] * 0.15).max(1.) * 0.001 * self.rate * 4.)).exp();
                slow_c = (-1. / (v[3] * 0.001 * self.rate * 4.)).exp();
            }
            for n in 0..frames * 4 {
                if !settled {
                    let v = self.controls.next();
                    push = crate::effects::db_to_linear(v[1] - v[0]);
                    // Keep the 0.9 reconstruction reserve below the selected ceiling.
                    ceiling = crate::effects::db_to_linear(v[1])
                        * (RECONSTRUCTION_MARGIN - 0.11 * v[2] as f32);
                    char_amt = v[2] as f32;
                    link = v[4];
                    fast_c = (-1. / ((v[3] * 0.15).max(1.) * 0.001 * self.rate * 4.)).exp();
                    slow_c = (-1. / (v[3] * 0.001 * self.rate * 4.)).exp();
                }
                let x = [
                    if left[n].is_finite() {
                        left[n] * push
                    } else {
                        0.
                    },
                    if right[n].is_finite() {
                        right[n] * push
                    } else {
                        0.
                    },
                ];
                let p = [
                    f64::from(self.peaks[0].next(x[0].abs())),
                    f64::from(self.peaks[1].next(x[1].abs())),
                ];
                let p_max = p[0].max(p[1]);
                let ceil64 = f64::from(ceiling);
                for ch in 0..2 {
                    let eff_peak = p[ch] * (1. - link) + p_max * link;
                    let target = (ceil64 / eff_peak.max(1e-12)).min(1.);
                    self.slow_gain[ch] = if target < self.slow_gain[ch] {
                        target + (self.slow_gain[ch] - target) * slow_atk
                    } else {
                        let next = target + (self.slow_gain[ch] - target) * slow_c;
                        if (target - next).abs() < 1e-12 {
                            target
                        } else {
                            next
                        }
                    };
                    self.gain[ch] = if target < self.gain[ch] {
                        target
                    } else {
                        let floor = self.slow_gain[ch].min(target).max(self.gain[ch]);
                        let next = floor + (self.gain[ch] - floor) * fast_c;
                        if (floor - next).abs() < 1e-12 {
                            floor
                        } else {
                            next
                        }
                    };
                }
                let pos = self.position;
                // Each gain drops at once and recovers slowly. The ramp turns every drop into a
                // slope that ends as the peak leaves the delay.
                let mut y = [
                    self.delay[0][pos] * self.ramps[0].next(self.gain[0] as f32),
                    self.delay[1][pos] * self.ramps[1].next(self.gain[1] as f32),
                ];
                // Apply cubic density character post-limiting so |u| <= 1 stays C1 smooth
                // without creating hard-clipped square edges that trigger decimation Gibbs ringing.
                if char_amt > 0. {
                    let ceil_safe = ceiling.max(1e-12);
                    let inv_ceil = 1.0 / ceil_safe;
                    for sample in &mut y {
                        let u = (*sample * inv_ceil).clamp(-1., 1.);
                        let inflated = (1.5 * u - 0.5 * u * u * u) * ceiling;
                        *sample = *sample * (1. - char_amt) + inflated * char_amt;
                    }
                }
                left[n] = y[0];
                right[n] = y[1];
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
        for os in &mut self.os {
            os.reset();
        }
        for d in &mut self.delay {
            d.fill(0.);
        }
        for p in &mut self.peaks {
            p.reset();
        }
        for ramp in &mut self.ramps {
            ramp.reset();
        }
        self.position = 0;
        self.gain = [1.; 2];
        self.slow_gain = [1.; 2];
    }
    fn tail_frames(&self) -> u64 {
        0
    }
    fn latency_frames(&self) -> u64 {
        (self.delay[0].len() / 4 + LATENCY_4X) as u64
    }
}
