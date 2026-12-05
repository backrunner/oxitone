//! `oxitone.delay` — stereo feedback echo with tempo-synced or free delay time,
//! ping-pong routing, stereo offset, feedback lowpass/highpass tone shaping,
//! tape feedback saturation, quadrature delay modulation, and input-driven wet
//! ducking. Beat-sync convention: `timeBeats` is converted by the compiler into
//! `timeSeconds` parameter events; direct `timeBeats` events are ignored here.
//! Output is 100% wet; host `mix` blends dry. Reports a tail.

use std::sync::OnceLock;

use oxitone_dsp::ftz::flush_denormal;
use oxitone_dsp::gain_pan::OnePoleSmoother;
use oxitone_graph::{
    HostContext, Plugin, PluginCapabilities, PluginDescriptor, PluginInstance, ProcessContext,
};

use super::controls::{Control as C, Controls};
use super::descriptor;

const MAX_DELAY_SECONDS: f64 = 24.0;

const BASE: [C; 7] = [
    C::beats(
        "timeBeats",
        "Time (beats, compiler-converted)",
        0.03125,
        8.0,
        0.5,
    ),
    C::seconds(
        "timeSeconds",
        "Time (seconds, DSP-facing)",
        0.001,
        MAX_DELAY_SECONDS,
        0.25,
    ),
    C::linear("feedback", "Feedback", 0.0, 0.95, 0.35),
    C::hz(
        "feedbackFilterHz",
        "Feedback Filter",
        100.0,
        18_000.0,
        8000.0,
    ),
    C::choice("pingPong", "Ping Pong", 1.0, 0.0),
    C::hz("highpassHz", "Feedback Low Cut", 20.0, 2000.0, 20.0),
    C::linear("ducking", "Wet Ducking", 0.0, 1.0, 0.0),
];

const EXTRA: [C; 4] = [
    C::bipolar("stereoOffset", "Stereo Offset", -0.25, 0.25, 0.0),
    C::linear("saturation", "Tape Saturation", 0.0, 1.0, 0.0),
    C::hz("modRateHz", "Mod Rate", 0.05, 6.0, 0.5),
    C::linear("modDepth", "Mod Depth", 0.0, 1.0, 0.0),
];

pub struct DelayPlugin;

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

impl Plugin for DelayPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        DESCRIPTOR.get_or_init(|| {
            descriptor(
                "oxitone.delay",
                BASE.into_iter().chain(EXTRA).map(C::spec).collect(),
                PluginCapabilities {
                    sidechain_input: false,
                    reports_tail: true,
                },
            )
        })
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(DelayInstance::new(host.sample_rate, host.max_block_size))
    }
}

struct DelayChannel {
    line: Vec<f32>,
    pos: usize,
    filter_state: f32,
    low_state: f32,
}

impl DelayChannel {
    fn new(len: usize) -> Self {
        Self {
            line: vec![0.0; len],
            pos: 0,
            filter_state: 0.0,
            low_state: 0.,
        }
    }
}

struct DelayInstance {
    sample_rate: f64,
    time_seconds: f64,
    feedback: f64,
    filter_hz: f64,
    time_smooth: OnePoleSmoother,
    snap_next_time: bool,
    channels: [DelayChannel; 2],
    tail_remaining: u64,
    ping_pong: bool,
    highpass: f64,
    ducking: f32,
    detector: f32,
    extra: Controls<4>,
    mod_phase: f64,
}

impl DelayInstance {
    fn new(sample_rate: f64, max_block_size: u32) -> Self {
        let len = (MAX_DELAY_SECONDS * sample_rate) as usize + max_block_size as usize + 2;
        let mut time_smooth = OnePoleSmoother::new(sample_rate, 250.0);
        time_smooth.snap((0.25 * sample_rate) as f32);
        Self {
            sample_rate,
            time_seconds: 0.25,
            feedback: 0.35,
            filter_hz: 8000.0,
            time_smooth,
            snap_next_time: true,
            channels: [DelayChannel::new(len), DelayChannel::new(len)],
            tail_remaining: 0,
            ping_pong: false,
            highpass: 20.,
            ducking: 0.,
            detector: 0.,
            extra: Controls::new(&EXTRA, sample_rate),
            mod_phase: 0.,
        }
    }

    fn set_parameter(&mut self, id: &str, value: f64) {
        if !value.is_finite() {
            return;
        }
        match id {
            // Host/compiler converts beats → seconds via the tempo map.
            "timeBeats" => {}
            "timeSeconds" => {
                self.time_seconds = value.clamp(0.001, MAX_DELAY_SECONDS);
                self.time_smooth
                    .set_target((self.time_seconds * self.sample_rate) as f32);
            }
            "feedback" => self.feedback = value.clamp(0.0, 0.95),
            "feedbackFilterHz" => self.filter_hz = value.clamp(100.0, 18_000.0),
            "pingPong" => self.ping_pong = value >= 0.5,
            "highpassHz" => self.highpass = value.clamp(20., 2000.),
            "ducking" => self.ducking = value.clamp(0., 1.) as f32,
            _ => {}
        }
    }

    fn max_tail_frames(&self) -> u64 {
        let scale = 1.0 + self.extra.target[0].max(0.0);
        let delay = (self.time_seconds * scale).min(MAX_DELAY_SECONDS) * self.sample_rate;
        if self.feedback < 0.01 {
            return delay as u64;
        }
        // Repeats until -100 dB: feedback^n < 1e-5.
        let repeats = (-5.0 * 10f64.ln() / self.feedback.ln()).ceil();
        (delay * repeats) as u64
    }
}

impl PluginInstance for DelayInstance {
    fn prepare(&mut self, sample_rate: f64, max_block_size: u32) {
        let len = (MAX_DELAY_SECONDS * sample_rate) as usize + max_block_size as usize + 2;
        self.sample_rate = sample_rate;
        self.time_smooth = OnePoleSmoother::new(sample_rate, 250.0);
        self.time_smooth
            .snap((self.time_seconds * sample_rate) as f32);
        self.channels = [DelayChannel::new(len), DelayChannel::new(len)];
        self.extra.set_rate(sample_rate);
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        for event in ctx.parameter_events {
            self.set_parameter(event.parameter_id, event.value);
        }
        if self.snap_next_time {
            self.time_smooth
                .snap((self.time_seconds * self.sample_rate) as f32);
            self.snap_next_time = false;
        }
        self.extra.events(ctx.parameter_events);
        let frames = ctx.frames;
        let feedback = self.feedback as f32;
        let filter_coeff =
            (1.0 - (-2.0 * core::f64::consts::PI * self.filter_hz / self.sample_rate).exp()) as f32;
        let len = self.channels[0].line.len();
        let max_delay = (len - 2) as f64;
        let mut block_peak = 0.0f32;
        let hp = (1. - (-std::f64::consts::TAU * self.highpass / self.sample_rate).exp()) as f32;
        let release = (-1. / (0.12 * self.sample_rate)).exp() as f32;
        let sr = self.sample_rate;

        for n in 0..frames {
            let [offset, sat_f64, mod_rate, mod_depth] = self.extra.next();
            let base_delay = (self.time_smooth.next_sample() as f64).clamp(1.0, max_delay);
            let mod_span = mod_depth * 0.004 * sr; // ±4 ms quadrature flutter
            let lfo_l = if mod_depth > 0.0 {
                (self.mod_phase * core::f64::consts::TAU).sin() * mod_span
            } else {
                0.0
            };
            let lfo_r = if mod_depth > 0.0 {
                (self.mod_phase * core::f64::consts::TAU).cos() * mod_span
            } else {
                0.0
            };
            self.mod_phase = (self.mod_phase + mod_rate / sr) % 1.0;

            let delays = [
                (base_delay + lfo_l).clamp(1.0, max_delay),
                (base_delay * (1.0 + offset) + lfo_r).clamp(1.0, max_delay),
            ];
            let sat = sat_f64 as f32;

            let mut wet = [0.; 2];
            let mut feedback_signal = [0.; 2];
            let linked = ctx.inputs[0][n].abs().max(ctx.inputs[1][n].abs());
            let clean_peak = if linked.is_finite() { linked } else { 0. };
            block_peak = block_peak.max(clean_peak);
            self.detector = flush_denormal(clean_peak.max(self.detector * release));
            let duck = 1. / (1. + self.ducking * self.detector * 12.);

            for (ch, channel) in self.channels.iter_mut().enumerate() {
                let read = channel.pos as f64 - delays[ch] + len as f64;
                let (i0, frac) = (read as usize % len, read.fract() as f32);
                wet[ch] = channel.line[i0] * (1.0 - frac) + channel.line[(i0 + 1) % len] * frac;
                channel.filter_state = flush_denormal(
                    channel.filter_state + (wet[ch] - channel.filter_state) * filter_coeff,
                );
                channel.low_state = flush_denormal(
                    channel.low_state + (channel.filter_state - channel.low_state) * hp,
                );
                let mut fb_sig = if self.highpass > 20. {
                    channel.filter_state - channel.low_state
                } else {
                    channel.filter_state
                };
                if sat > 0.0 {
                    let drive = 1.0 + sat * 3.0;
                    let shaped = (fb_sig * drive).tanh() / drive;
                    fb_sig = fb_sig * (1.0 - sat) + shaped * sat;
                }
                feedback_signal[ch] = fb_sig;
            }
            for (ch, channel) in self.channels.iter_mut().enumerate() {
                let source = if self.ping_pong { 1 - ch } else { ch };
                let input = if self.ping_pong {
                    if ch == 0 {
                        (ctx.inputs[0][n] + ctx.inputs[1][n]) * 0.5
                    } else {
                        0.
                    }
                } else {
                    ctx.inputs[ch][n]
                };
                channel.line[channel.pos] =
                    flush_denormal(input + feedback_signal[source] * feedback);
                channel.pos = (channel.pos + 1) % len;
                ctx.outputs[ch][n] = wet[ch] * duck;
            }
        }
        if block_peak > 1e-6 {
            self.tail_remaining = self.max_tail_frames();
        } else {
            self.tail_remaining = self.tail_remaining.saturating_sub(frames as u64);
        }
    }

    fn reset(&mut self) {
        for channel in &mut self.channels {
            channel.line.fill(0.0);
            channel.pos = 0;
            channel.filter_state = 0.0;
            channel.low_state = 0.;
        }
        self.time_smooth
            .snap((self.time_seconds * self.sample_rate) as f32);
        self.snap_next_time = true;
        self.extra.reset();
        self.mod_phase = 0.;
        self.tail_remaining = 0;
        self.detector = 0.;
    }
    fn tail_frames(&self) -> u64 {
        self.tail_remaining
    }
    fn latency_frames(&self) -> u64 {
        0
    }
}
