//! `oxitone.delay` — stereo feedback echo with tempo-synced or free delay time,
//! ping-pong routing, stereo offset, feedback lowpass/highpass tone shaping,
//! tape feedback saturation, quadrature delay modulation, and input-driven wet
//! ducking. Beat-sync convention: `timeBeats` is converted by the compiler into
//! `timeSeconds` parameter events; direct `timeBeats` events are ignored here.
//! Output is 100% wet; host `mix` blends dry. Reports a tail.

mod descriptor;

use crate::effects::common::{glide::Glide, wet_tone::WetTone};
use oxitone_dsp::ftz::flush_denormal;
use oxitone_dsp::gain_pan::stereo_to_mono;
use oxitone_graph::{HostContext, Plugin, PluginDescriptor, PluginInstance, ProcessContext};

use crate::effects::controls::Controls;
use descriptor::{delay_descriptor, BASE, EXTRA, MAX_DELAY_SECONDS};

pub struct DelayPlugin;

impl Plugin for DelayPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        delay_descriptor()
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(DelayInstance::new(host.sample_rate, host.max_block_size))
    }

    fn try_create_configured(
        &self,
        host: &HostContext,
        parameters: &std::collections::BTreeMap<String, f64>,
        state: Option<&serde_json::Value>,
    ) -> Result<Box<dyn PluginInstance>, oxitone_core::OxitoneError> {
        crate::effects::reject_state(state)?;
        let mut instance = DelayInstance::new(host.sample_rate, host.max_block_size);
        instance.base.snap_map(parameters);
        instance.extra.snap_map(parameters);
        instance.time.set(instance.base.target[1]);
        instance.time.reset();
        Ok(Box::new(instance))
    }
}

struct DelayChannel {
    line: Vec<f32>,
    pos: usize,
    written: usize,
}

impl DelayChannel {
    fn new(len: usize) -> Self {
        Self {
            line: vec![0.0; len],
            pos: 0,
            written: 0,
        }
    }

    #[inline]
    fn read(&self, delay: f64) -> f32 {
        crate::effects::fractional::read_ring_lagrange3(
            &self.line[..self.written],
            self.line.len(),
            self.pos,
            delay,
        )
    }

    #[inline]
    fn push(&mut self, value: f32) {
        self.line[self.pos] = value;
        self.pos += 1;
        self.written = self.written.max(self.pos);
        if self.pos == self.line.len() {
            self.pos = 0;
        }
    }

    fn reset(&mut self) {
        self.pos = 0;
        self.written = 0;
    }
}

struct DelayInstance {
    sample_rate: f64,
    time: Glide,
    first: bool,
    base: Controls<7>,
    tone: WetTone,
    channels: [DelayChannel; 2],
    tail_remaining: u64,
    detector: f32,
    duck_gain: f64,
    extra: Controls<4>,
    mod_phase: f64,
}

impl DelayInstance {
    fn new(sample_rate: f64, max_block_size: u32) -> Self {
        let len = (MAX_DELAY_SECONDS * sample_rate) as usize + max_block_size as usize + 4;
        Self {
            sample_rate,
            time: Glide::new(BASE[1].default, sample_rate, 250.),
            first: true,
            base: Controls::new(&BASE, sample_rate),
            tone: WetTone::default(),
            channels: [DelayChannel::new(len), DelayChannel::new(len)],
            tail_remaining: 0,
            detector: 0.,
            duck_gain: 1.,
            extra: Controls::new(&EXTRA, sample_rate),
            mod_phase: 0.,
        }
    }

    fn max_tail_frames(&self) -> u64 {
        let scale = 1.0 + self.extra.target[0].max(self.extra.current()[0]).max(0.);
        let seconds = self.time.target().max(self.time.value());
        let drift = 0.004 * self.extra.target[3].max(self.extra.current()[3]);
        let delay = ((seconds * scale + drift).min(MAX_DELAY_SECONDS) * self.sample_rate).ceil();
        let feedback = self.base.target[2].max(self.base.current()[2]);
        // Count the first echo even at zero feedback. Allow for interpolation.
        let repeats = if feedback > 0. {
            (-5. * 10f64.ln() / feedback.ln()).ceil()
        } else {
            1.
        };
        ((delay + 2.) * repeats) as u64
    }
}

impl PluginInstance for DelayInstance {
    fn initial_parameters_applied(&self) -> bool {
        true
    }

    fn prepare(&mut self, sample_rate: f64, max_block_size: u32) {
        let len = (MAX_DELAY_SECONDS * sample_rate) as usize + max_block_size as usize + 4;
        self.sample_rate = sample_rate;
        self.time = Glide::new(self.time.target(), sample_rate, 250.);
        self.base.set_rate(sample_rate);
        self.channels = [DelayChannel::new(len), DelayChannel::new(len)];
        self.extra.set_rate(sample_rate);
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        self.base.events(ctx.parameter_events);
        self.extra.events(ctx.parameter_events);
        self.time.set(self.base.target[1]);
        let frames = ctx.frames;
        if frames == 0 {
            return;
        }
        if self.first {
            self.time.reset();
            self.extra.reset();
            self.base.reset();
            self.first = false;
        }
        let sr = self.sample_rate;
        let max_delay = MAX_DELAY_SECONDS * sr;
        let mut block_peak = 0.0f32;
        let release = (-1. / (0.12 * sr)).exp() as f32;
        // At very short delay times reach full ducking before the first repeat.
        let attack_seconds = (0.2 * self.time.target()).min(0.003);
        let attack = 1. - (-1. / (attack_seconds * sr)).exp();

        for n in 0..frames {
            let [offset, sat_f64, mod_rate, mod_depth] = self.extra.next();
            let [_, _, feedback, lp, ping, hp, ducking] = self.base.next();
            let ping_pong = ping >= 0.5;
            self.tone.tune(sr, hp, lp);
            let base_delay = self.time.next() * sr;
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
            // Smooth the gain after detection so a single loud sample is
            // still caught without cutting a discontinuity into the wet tail.
            let target = 1. / (1. + ducking * self.detector as f64 * 12.);
            self.duck_gain += attack * (target - self.duck_gain);

            for (ch, channel) in self.channels.iter_mut().enumerate() {
                wet[ch] = channel.read(delays[ch]);
                let mut fb_sig = self.tone.next(ch, wet[ch]);
                if sat > 0.0 {
                    let drive = 1.0 + sat * 3.0;
                    let shaped = (fb_sig * drive).tanh() / drive;
                    fb_sig = fb_sig * (1.0 - sat) + shaped * sat;
                }
                feedback_signal[ch] = fb_sig;
            }
            for (ch, channel) in self.channels.iter_mut().enumerate() {
                let source = if ping_pong { 1 - ch } else { ch };
                let input = if ping_pong {
                    if ch == 0 {
                        stereo_to_mono(ctx.inputs[0][n], ctx.inputs[1][n])
                    } else {
                        0.
                    }
                } else {
                    ctx.inputs[ch][n]
                };
                channel.push(flush_denormal(
                    (f64::from(if input.is_finite() { input } else { 0. })
                        + f64::from(feedback_signal[source]) * feedback) as f32,
                ));
                ctx.outputs[ch][n] = (f64::from(wet[ch]) * self.duck_gain) as f32;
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
            channel.reset();
        }
        self.first = true;
        self.base.reset();
        self.tone = WetTone::default();
        self.duck_gain = 1.;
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

#[cfg(test)]
#[path = "../../../../tests/unit/effects/space/delay.rs"]
mod tests;
