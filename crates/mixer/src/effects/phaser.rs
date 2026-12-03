//! `oxitone.phaser` — LFO-modulated first-order allpass cascade (4 or 8
//! stages) with a feedback path, running at 2x oversampling
//! (03-audio-runtime-spec.md §数值精度: 含反馈的 Phaser 必须 oversample).
//! Output is a fixed 50/50 dry+wet blend (the notches come from the blend);
//! the host `mix` parameter scales the whole effect. LFO phase is `f64`,
//! continuous parameters are smoothed per 2x sample, and sweep frequencies
//! are clamped strictly below Nyquist.

use std::sync::OnceLock;

use oxitone_dsp::ftz::flush_denormal;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};

use super::controls::{Control as C, Controls};
use super::oversample::Oversampler2x;

const MAX_STAGES: usize = 8;

const TABLE: [C; 5] = [
    C::hz("rateHz", "Rate", 0.05, 10.0, 0.5),
    C::linear("depth", "Depth", 0.0, 1.0, 0.7),
    C::hz("centerHz", "Center Frequency", 100.0, 8000.0, 800.0),
    C::linear("feedback", "Feedback", 0.0, 0.9, 0.3),
    C::choice("stages", "Stages (0=4 1=8)", 1.0, 0.0),
];

pub struct PhaserPlugin;

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

impl Plugin for PhaserPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        DESCRIPTOR.get_or_init(|| {
            super::descriptor(
                "oxitone.phaser",
                TABLE.map(C::spec).to_vec(),
                PluginCapabilities::default(),
            )
        })
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(PhaserInstance::new(host.sample_rate, host.max_block_size))
    }
}

/// First-order allpass: y = a*x + z; z = x - a*y.
#[derive(Clone, Copy)]
struct Allpass {
    z: f32,
}

impl Allpass {
    #[inline]
    fn next(&mut self, x: f32, a: f32) -> f32 {
        let y = a * x + self.z;
        self.z = flush_denormal(x - a * y);
        y
    }
}

struct ChannelState {
    stages: [Allpass; MAX_STAGES],
    feedback: f32,
    os: Oversampler2x,
    controls: Controls<5>,
    phase: f64,
}

impl ChannelState {
    fn new(sample_rate: f64, max_block: usize, initial_phase: f64) -> Self {
        Self {
            stages: [Allpass { z: 0.0 }; MAX_STAGES],
            feedback: 0.0,
            os: Oversampler2x::new(max_block),
            controls: Controls::new(&TABLE, sample_rate * 2.0),
            phase: initial_phase,
        }
    }
}

struct PhaserInstance {
    sample_rate: f64,
    max_block: usize,
    channels: [ChannelState; 2],
}

impl PhaserInstance {
    fn new(sample_rate: f64, max_block_size: u32) -> Self {
        let max_block = (max_block_size as usize).max(1);
        Self {
            sample_rate,
            max_block,
            channels: [
                ChannelState::new(sample_rate, max_block, 0.0),
                ChannelState::new(sample_rate, max_block, 0.25),
            ],
        }
    }

    fn process_channel(
        channel: &mut ChannelState,
        buf: &mut [f32],
        sample_rate: f64,
        max_block: usize,
    ) {
        let fs2 = 2.0 * sample_rate;
        let max_freq = fs2 * 0.45;
        let frames = buf.len();
        let mut offset = 0;
        while offset < frames {
            let chunk = (frames - offset).min(max_block);
            let slice = &mut buf[offset..offset + chunk];
            let band = channel.os.upsample(slice);
            for x in band.iter_mut() {
                let v = channel.controls.next();
                let lfo = (channel.phase * core::f64::consts::TAU).sin();
                channel.phase = (channel.phase + v[0] / fs2) % 1.0;
                // ±2 octaves around the center frequency, strictly below Nyquist.
                let freq = (v[2] * 2f64.powf(v[1] * 2.0 * lfo)).clamp(20.0, max_freq);
                let t = (core::f64::consts::PI * freq / fs2).tan();
                let a = ((t - 1.0) / (t + 1.0)) as f32;
                let stage_count = if v[4] >= 0.5 { 8 } else { 4 };
                if stage_count == 4 {
                    for stage in &mut channel.stages[4..] {
                        stage.z = 0.0;
                    }
                }
                let dry = *x;
                let mut y = dry + channel.feedback * v[3] as f32;
                for stage in channel.stages.iter_mut().take(stage_count) {
                    y = stage.next(y, a);
                }
                channel.feedback = flush_denormal(y);
                *x = 0.5 * (dry + y);
            }
            let down = channel.os.downsample(chunk);
            slice.copy_from_slice(down);
            offset += chunk;
        }
    }
}

impl PluginInstance for PhaserInstance {
    fn prepare(&mut self, sample_rate: f64, max_block_size: u32) {
        let max_block = (max_block_size as usize).max(1);
        self.sample_rate = sample_rate;
        self.max_block = max_block;
        for channel in &mut self.channels {
            channel.controls.set_rate(sample_rate * 2.0);
            channel.os = Oversampler2x::new(max_block);
        }
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        for channel in &mut self.channels {
            channel.controls.events(ctx.parameter_events);
        }
        super::pass_inputs(ctx);
        let frames = ctx.frames;
        let sample_rate = self.sample_rate;
        let max_block = self.max_block;
        let (left, right) = ctx.outputs.split_at_mut(1);
        Self::process_channel(
            &mut self.channels[0],
            &mut left[0][..frames],
            sample_rate,
            max_block,
        );
        Self::process_channel(
            &mut self.channels[1],
            &mut right[0][..frames],
            sample_rate,
            max_block,
        );
    }

    fn reset(&mut self) {
        for (ch, channel) in self.channels.iter_mut().enumerate() {
            for stage in &mut channel.stages {
                stage.z = 0.0;
            }
            channel.feedback = 0.0;
            channel.os.reset();
            channel.controls.reset();
            channel.phase = if ch == 0 { 0.0 } else { 0.25 };
        }
    }

    fn tail_frames(&self) -> u64 {
        0
    }

    fn latency_frames(&self) -> u64 {
        self.channels[0].os.latency_frames()
    }
}
