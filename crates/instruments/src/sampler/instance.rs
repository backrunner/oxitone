//! Sampler plugin instance: single-sample varispeed instrument. Note pitch
//! relative to `rootKey` sets the playback rate (`2^((pitch-rootKey)/12)`),
//! velocity maps to level through `velocitySensitivity` as
//! `(1 - s) + s * velocity`. Loop mode `forward` uses the prepared sample's
//! loop points. `process` is allocation-free.

use std::sync::Arc;

use oxitone_core::wire::ResampleQuality;
use oxitone_dsp::gain_pan::OnePoleSmoother;
use oxitone_graph::abi::{NoteEventKind, PluginInstance, ProcessContext};
use oxitone_samples::PreparedSample;

use super::params as p;
use crate::sample_voice::SampleVoicePool;

pub(super) const MAX_VOICES: usize = 32;
const SMOOTH_MS: f64 = 5.0;

pub struct SamplerInstance {
    pub(super) sample_rate: f64,
    max_block: usize,
    resample_quality: ResampleQuality,
    pub(super) values: Vec<f64>,
    pub(super) sample: Option<Arc<PreparedSample>>,
    pub(super) bank: Option<crate::multisampler::Bank>,
    pub(super) voice_regions: [usize; MAX_VOICES],
    pub(super) pool: SampleVoicePool,
    level: OnePoleSmoother,
    pan: OnePoleSmoother,
    zeros: Vec<f32>,
}

impl SamplerInstance {
    pub fn new(
        sample_rate: f64,
        max_block: usize,
        values: Vec<f64>,
        sample: Option<Arc<PreparedSample>>,
    ) -> Self {
        Self::with_quality(
            ResampleQuality::Sinc256,
            sample_rate,
            max_block,
            values,
            sample,
        )
    }

    pub fn with_quality(
        resample_quality: ResampleQuality,
        sample_rate: f64,
        max_block: usize,
        values: Vec<f64>,
        sample: Option<Arc<PreparedSample>>,
    ) -> Self {
        let mut instance = Self {
            sample_rate,
            max_block,
            resample_quality,
            values,
            sample,
            bank: None,
            voice_regions: [0; MAX_VOICES],
            pool: SampleVoicePool::with_quality(
                MAX_VOICES,
                resample_quality,
                sample_rate,
                max_block,
            ),
            level: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            pan: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            zeros: vec![0.0; max_block],
        };
        instance.snap_smoothers();
        instance
    }

    pub(crate) fn with_bank(
        resample_quality: ResampleQuality,
        sample_rate: f64,
        max_block: usize,
        values: Vec<f64>,
        bank: crate::multisampler::Bank,
    ) -> Self {
        let mut instance =
            Self::with_quality(resample_quality, sample_rate, max_block, values, None);
        instance.bank = Some(bank);
        instance
    }

    fn snap_smoothers(&mut self) {
        self.level.snap(self.values[p::LEVEL] as f32);
        self.pan.snap(self.values[p::PAN] as f32);
    }

    fn set_parameter(&mut self, index: usize, value: f64) {
        self.values[index] = value;
        match index {
            p::LEVEL => self.level.set_target(value as f32),
            p::PAN => self.pan.set_target(value as f32),
            p::AMP_ATTACK | p::AMP_DECAY | p::AMP_SUSTAIN | p::AMP_RELEASE => {
                let adsr = self.adsr_params();
                for i in 0..self.pool.len() {
                    if self.pool.voice(i).active {
                        let (a, d, s, r) = adsr;
                        self.pool.voice_mut(i).amp.set_params(a, d, s, r);
                    }
                }
            }
            _ => {}
        }
    }

    fn render_segment(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        for i in 0..self.pool.len() {
            if !self.pool.voice(i).active {
                continue;
            }
            let sample = if let Some(bank) = &self.bank {
                &*bank.regions[self.voice_regions[i]].sample
            } else {
                self.sample
                    .as_deref()
                    .expect("active sampler voice has a sample")
            };
            let chans: [&[f32]; 2] = [
                &sample.channels[0],
                sample.channels.get(1).unwrap_or(&sample.channels[0]),
            ];
            let voice = self.pool.voice_mut(i);
            voice.render(&chans, &self.zeros, out_l, out_r);
            voice.level = voice.amp.level() * voice.gain();
            if !voice.has_declick() && (voice.is_drained() || !voice.amp.is_active()) {
                self.pool.release(i);
            }
        }
        crate::synth_gain::apply_stereo_balance_output(
            &mut self.level,
            &mut self.pan,
            out_l,
            out_r,
        );
    }
}

impl PluginInstance for SamplerInstance {
    fn prepare(&mut self, sample_rate: f64, max_block_size: u32) {
        let max_block = max_block_size as usize;
        if sample_rate != self.sample_rate || max_block != self.max_block {
            self.sample_rate = sample_rate;
            self.max_block = max_block;
            self.pool = SampleVoicePool::with_quality(
                MAX_VOICES,
                self.resample_quality,
                sample_rate,
                max_block,
            );
            self.level = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.pan = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.zeros = vec![0.0; max_block];
        }
        self.snap_smoothers();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        let frames = ctx.frames.min(self.max_block);
        let (out_l, out_r) = ctx.outputs.split_at_mut(1);
        let out_l = &mut out_l[0][..frames];
        let out_r = &mut out_r[0][..frames];
        out_l.fill(0.0);
        out_r.fill(0.0);
        if self.sample.is_none() && self.bank.is_none() {
            return;
        }
        let specs = if self.bank.is_some() {
            crate::multisampler::parameter_specs()
        } else {
            super::parameter_specs()
        };
        crate::block::walk_block(frames, ctx.note_events, ctx.parameter_events, |step| {
            use crate::block::Walk;
            match step {
                Walk::Parameters(events) => {
                    for event in events {
                        if let Some(index) = crate::params::index_of(specs, event.parameter_id) {
                            let value =
                                crate::params::sanitize_event_value(&specs[index], event.value);
                            self.set_parameter(index, value);
                        }
                    }
                }
                Walk::Notes(notes) => {
                    for note in notes {
                        match note.kind {
                            NoteEventKind::NoteOn => self.note_on(note.pitch, note.velocity),
                            NoteEventKind::NoteOff => self.note_off(note.pitch),
                        }
                    }
                }
                Walk::Render(offset, len) => self.render_segment(
                    &mut out_l[offset..offset + len],
                    &mut out_r[offset..offset + len],
                ),
            }
        });
    }

    fn reset(&mut self) {
        self.pool.reset();
        self.snap_smoothers();
    }

    fn tail_frames(&self) -> u64 {
        if self.pool.active_count() == 0 {
            return 0;
        }
        let release = (self.values[p::AMP_RELEASE] * self.sample_rate) as u64;
        let mut longest = 0u64;
        for i in 0..self.pool.len() {
            let voice = self.pool.voice(i);
            if !voice.active {
                continue;
            }
            let stream = (voice.remaining_input_frames() as f64 / voice.rate()) as u64
                + voice.filter_tail_frames();
            longest = longest.max(stream);
        }
        longest + release + 2
    }

    fn initial_parameters_applied(&self) -> bool {
        true
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
