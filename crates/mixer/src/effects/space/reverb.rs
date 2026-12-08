//! `oxitone.reverb`: predelay into a feedback delay network (see `reverb_tank`), then the shared
//! wet filters, width and ducking. The interface exposes decay, damping and predelay, not the
//! algorithm. All delay lines are preallocated in `prepare`, feedback state is denormal-flushed,
//! and the plugin reports a tail. Output is 100% wet; the host `mix` parameter blends dry.

use std::sync::OnceLock;

use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};

use super::reverb_tank::Tank;
use crate::effects::controls::Control as C;
use crate::effects::descriptor;

const MAX_PREDELAY_SECONDS: f64 = 0.1;

const BASE: [C; 3] = [
    C::seconds("decaySeconds", "Decay Time", 0.1, 12.0, 1.8),
    C::linear("damping", "Damping", 0.0, 1.0, 0.4),
    C::linear("predelayMs", "Predelay", 0.0, 100.0, 20.0),
];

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
}

/// Preallocated delay line read a whole number of frames behind the write cursor.
struct Predelay {
    buf: Vec<f32>,
    pos: usize,
}

impl Predelay {
    fn new(sample_rate: f64) -> Self {
        Self {
            buf: vec![0.0; (MAX_PREDELAY_SECONDS * sample_rate) as usize + 2],
            pos: 0,
        }
    }

    /// Store `x` and return the sample stored `frames` calls earlier (`x` itself for zero).
    #[inline]
    fn next(&mut self, x: f32, frames: usize) -> f32 {
        self.buf[self.pos] = x;
        let read = if self.pos >= frames {
            self.pos - frames
        } else {
            self.pos + self.buf.len() - frames
        };
        self.pos += 1;
        if self.pos == self.buf.len() {
            self.pos = 0;
        }
        self.buf[read]
    }

    fn clear(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }
}

struct ReverbInstance {
    sample_rate: f64,
    decay_seconds: f64,
    damping: f64,
    /// Decay and damping the tank was last set to.
    applied: (f64, f64),
    predelay_ms: f64,
    predelay: [Predelay; 2],
    tank: Tank,
    tail_remaining: u64,
    shape: crate::effects::wet_shape::WetShape,
}

impl ReverbInstance {
    fn new(sample_rate: f64, _max_block_size: u32) -> Self {
        let mut instance = Self {
            sample_rate,
            decay_seconds: 1.8,
            damping: 0.4,
            applied: (f64::NAN, f64::NAN),
            predelay_ms: 20.0,
            predelay: [Predelay::new(sample_rate), Predelay::new(sample_rate)],
            tank: Tank::new(sample_rate),
            tail_remaining: 0,
            shape: crate::effects::wet_shape::WetShape::new(sample_rate),
        };
        instance.update_decay();
        instance
    }

    fn set_parameter(&mut self, id: &str, value: f64) {
        if !value.is_finite() {
            return;
        }
        match id {
            "decaySeconds" => self.decay_seconds = value.clamp(0.1, 12.0),
            "damping" => self.damping = value.clamp(0.0, 1.0),
            "predelayMs" => self.predelay_ms = value.clamp(0.0, 100.0),
            _ => {}
        }
    }

    /// Control rate: recompute the loop gains and filters only when a parameter moved.
    fn update_decay(&mut self) {
        let wanted = (self.decay_seconds, self.damping);
        if wanted != self.applied {
            self.applied = wanted;
            self.tank.set_decay(self.decay_seconds, self.damping);
        }
    }

    fn max_tail_frames(&self) -> u64 {
        // -100 dB ≈ 5/3 × RT60, plus predelay and the longest loop.
        (self.decay_seconds * self.sample_rate * (100.0 / 60.0)
            + (self.predelay_ms / 1000.0 + 0.15) * self.sample_rate) as u64
    }
}

impl PluginInstance for ReverbInstance {
    fn prepare(&mut self, sample_rate: f64, _max_block_size: u32) {
        self.sample_rate = sample_rate;
        self.applied = (f64::NAN, f64::NAN);
        self.predelay = [Predelay::new(sample_rate), Predelay::new(sample_rate)];
        self.tank = Tank::new(sample_rate);
        self.shape.set_rate(sample_rate);
        self.reset();
        self.update_decay();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        for event in ctx.parameter_events {
            self.set_parameter(event.parameter_id, event.value);
        }
        self.update_decay();
        let frames = ctx.frames;
        let predelay_frames = ((self.predelay_ms / 1000.0 * self.sample_rate) as usize)
            .min(self.predelay[0].buf.len() - 1);
        let mut block_peak = 0.0f32;
        for n in 0..frames {
            let mut input = [ctx.inputs[0][n], ctx.inputs[1][n]];
            for (sample, predelay) in input.iter_mut().zip(&mut self.predelay) {
                if !sample.is_finite() {
                    *sample = 0.0;
                }
                block_peak = block_peak.max(sample.abs());
                *sample = predelay.next(*sample, predelay_frames);
            }
            let [left, right] = self.tank.next(input[0], input[1]);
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
        for line in &mut self.predelay {
            line.clear();
        }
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
