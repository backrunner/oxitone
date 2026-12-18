//! `oxitone.reverb`: predelay into a feedback delay network (see `reverb_tank`), then the shared
//! wet filters, width and ducking. The interface exposes decay, damping and predelay, not the
//! algorithm. All delay lines are preallocated in `prepare`, feedback state is denormal-flushed,
//! and the plugin reports a tail. Output is 100% wet; the host `mix` parameter blends dry.

use std::sync::OnceLock;

use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};

use super::predelay::Predelay;
use super::reverb_tank::Tank;
use crate::effects::controls::{Control as C, Controls};
use crate::effects::descriptor;

const BASE: [C; 3] = [
    C::seconds("decaySeconds", "Decay Time", 0.1, 12.0, 1.8),
    C::linear("damping", "Damping", 0.0, 1.0, 0.4),
    C::linear("predelayMs", "Predelay", 0.0, 100.0, 20.0),
];

/// Frequency and nominal RT60 (seconds) targeted by the tank's damping stage.
/// Used by the source editor without constructing a reverb or rendering audio.
pub fn damping_target(decay_seconds: f64, damping: f64, sample_rate: f64) -> (f64, f64) {
    let hz = super::reverb_tank::DAMPING_HZ.min(sample_rate * 0.4);
    let loss = super::reverb_tank::damping_loss(damping);
    (hz, 60. / (60. / decay_seconds + loss))
}

/// Nominal RT60 (seconds) versus frequency (Hz) before wet filtering. Average
/// the eight feedback lines' dB loss per second. This omits loop modulation,
/// interpolation and diffusion and does not sample a running plugin.
pub fn decay_profile(decay_seconds: f64, damping: f64, sample_rate: f64) -> impl Fn(f64) -> f64 {
    let lines = super::reverb_tank::damping_lines(sample_rate, damping);
    move |hz| {
        let cosine = (std::f64::consts::TAU * hz / sample_rate).cos();
        let loss = lines
            .iter()
            .map(|&(seconds, pole)| {
                let ratio = 2. * pole * (1. - cosine) / (1. - pole).powi(2);
                10. * (1. + ratio).log10() / seconds
            })
            .sum::<f64>()
            / lines.len() as f64;
        60. / (60. / decay_seconds + loss)
    }
}

pub struct ReverbPlugin;

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

impl Plugin for ReverbPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        oxitone_graph::cached_descriptor(&DESCRIPTOR, || {
            descriptor(
                "oxitone.reverb",
                BASE.into_iter()
                    .map(C::spec)
                    .chain(crate::effects::wet_shape::specs())
                    .collect(),
                PluginCapabilities {
                    sidechain_input: false,
                    reports_tail: true,
                    ..Default::default()
                },
            )
        })
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(ReverbInstance::new(host.sample_rate, host.max_block_size))
    }

    fn try_create_configured(
        &self,
        host: &HostContext,
        parameters: &std::collections::BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
    ) -> Result<Box<dyn PluginInstance>, oxitone_core::OxitoneError> {
        crate::effects::reject_state(state)?;
        let mut instance = ReverbInstance::new(host.sample_rate, host.max_block_size);
        instance.base.snap_map(parameters);
        instance.shape.snap_map(parameters);
        instance
            .tank
            .set_decay(instance.base.target[0], instance.base.target[1]);
        Ok(Box::new(instance))
    }
}

struct ReverbInstance {
    sample_rate: f64,
    base: Controls<3>,
    tick: u8,
    first: bool,
    predelay: Predelay,
    tank: Tank,
    tail_remaining: u64,
    shape: crate::effects::wet_shape::WetShape,
}

impl ReverbInstance {
    fn new(sample_rate: f64, _max_block_size: u32) -> Self {
        Self {
            sample_rate,
            base: Controls::new(&BASE, sample_rate),
            tick: 0,
            first: true,
            predelay: Predelay::new(sample_rate),
            tank: Tank::new(sample_rate),
            tail_remaining: 0,
            shape: crate::effects::wet_shape::WetShape::new(sample_rate),
        }
    }

    fn max_tail_frames(&self) -> u64 {
        // -100 dB ≈ 5/3 × RT60, plus predelay and the longest loop.
        let decay = self.base.target[0].max(self.base.current()[0]);
        let requested = (self.base.target[2] * 0.001 * self.sample_rate).round() as usize;
        (self.sample_rate * (decay * (100.0 / 60.0) + 0.15)) as u64
            + requested.max(self.predelay.longest_tap()) as u64
    }
}

impl PluginInstance for ReverbInstance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }

    fn prepare(&mut self, sample_rate: f64, _max_block_size: u32) {
        self.sample_rate = sample_rate;
        self.base.set_rate(sample_rate);
        self.predelay = Predelay::new(sample_rate);
        self.tank = Tank::new(sample_rate);
        self.shape.set_rate(sample_rate);
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.base.events(ctx.parameter_events);
        let frames = ctx.frames;
        if self.first && frames > 0 {
            self.base.reset();
            self.tank
                .set_decay(self.base.target[0], self.base.target[1]);
            self.first = false;
        }
        let predelay_frames = (self.base.target[2] * 0.001 * self.sample_rate).round() as usize;
        let mut block_peak = 0.0f32;
        for n in 0..frames {
            if !self.base.is_settled() {
                let [decay, damping, _] = self.base.next();
                if self.tick == 0 || self.base.is_settled() {
                    self.tank.set_decay(decay, damping);
                }
                self.tick = (self.tick + 1) & 31;
            }
            let mut input = [ctx.inputs[0][n], ctx.inputs[1][n]];
            for sample in &mut input {
                if !sample.is_finite() {
                    *sample = 0.0;
                }
                block_peak = block_peak.max(sample.abs());
            }
            let [l, r] = self.predelay.next(input, predelay_frames);
            let [left, right] = self.tank.next(l, r);
            ctx.outputs[0][n] = left;
            ctx.outputs[1][n] = right;
        }
        self.shape.process(ctx);
        if block_peak > 1e-6 {
            self.tail_remaining = self.max_tail_frames();
        } else {
            self.tail_remaining = self.tail_remaining.saturating_sub(frames as u64);
        }
    }

    fn reset(&mut self) {
        self.predelay.reset();
        self.first = true;
        self.tick = 0;
        self.base.reset();
        self.tank.reset();
        self.tail_remaining = 0;
        self.shape.reset();
    }

    fn tail_frames(&self) -> u64 {
        self.tail_remaining
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
