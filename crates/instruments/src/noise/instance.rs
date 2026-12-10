//! Realtime-safe `PluginInstance` for `oxitone.noise@1.0.0`.
//! Preallocates 32 voices and control smoothers; `process` and `reset` are allocation-free.

use oxitone_dsp::biquad::BiquadKind;
use oxitone_dsp::envelope::Adsr;
use oxitone_dsp::gain_pan::OnePoleSmoother;
use oxitone_dsp::voice::VoicePool;
use oxitone_graph::abi::{PluginInstance, ProcessContext};

use super::params as p;
use super::voice::{NoiseVoice, VoiceContext, CONTROL_CHUNK};

const MAX_VOICES: usize = 32;
pub(super) const MAX_HELD: usize = 16;
const SMOOTH_MS: f64 = 5.0;

pub struct NoiseSynthInstance {
    pub(super) sample_rate: f64,
    max_block: usize,
    pub(super) values: Vec<f64>,
    pub(super) pool: VoicePool<NoiseVoice, MAX_VOICES>,
    pub(super) level: OnePoleSmoother,
    pub(super) pan: OnePoleSmoother,
    pub(super) density: OnePoleSmoother,
    pub(super) width: OnePoleSmoother,
    pub(super) filter_cutoff: OnePoleSmoother,
    pub(super) filter_resonance: OnePoleSmoother,
    density_chunks: Vec<f64>,
    width_chunks: Vec<f64>,
    cutoff_chunks: Vec<f64>,
    resonance_chunks: Vec<f64>,
    pub(super) held: [u8; MAX_HELD],
    pub(super) held_count: usize,
    pub(super) mono_slot: Option<usize>,
    pub(super) trigger_counter: u32,
}

impl NoiseSynthInstance {
    pub fn new(sample_rate: f64, max_block: usize, values: Vec<f64>) -> Self {
        let cap = max_block / CONTROL_CHUNK + 2;
        let mut instance = Self {
            sample_rate,
            max_block,
            values,
            pool: VoicePool::new(),
            level: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            pan: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            density: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            width: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            filter_cutoff: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            filter_resonance: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            density_chunks: vec![0.0; cap],
            width_chunks: vec![0.0; cap],
            cutoff_chunks: vec![0.0; cap],
            resonance_chunks: vec![0.0; cap],
            held: [0; MAX_HELD],
            held_count: 0,
            mono_slot: None,
            trigger_counter: 0,
        };
        instance.fix_voice_sample_rates();
        instance.snap_smoothers();
        instance
    }

    fn fix_voice_sample_rates(&mut self) {
        for i in 0..self.pool.capacity() {
            let v = &mut self.pool.slot_mut(i).voice;
            v.amp = Adsr::new(self.sample_rate);
            v.filter_env = Adsr::new(self.sample_rate);
        }
    }

    fn snap_smoothers(&mut self) {
        self.level.snap(self.values[p::LEVEL] as f32);
        self.pan.snap(self.values[p::PAN] as f32);
        self.density.snap(self.values[p::DENSITY] as f32);
        self.width.snap(self.values[p::WIDTH] as f32);
        self.filter_cutoff
            .snap(self.values[p::FILTER_CUTOFF] as f32);
        self.filter_resonance
            .snap(self.values[p::FILTER_RESONANCE] as f32);
    }

    fn render_segment(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let frames = out_l.len();
        let chunks = frames.div_ceil(CONTROL_CHUNK);
        for c in 0..chunks {
            let n = CONTROL_CHUNK.min(frames - c * CONTROL_CHUNK);
            let (mut d, mut w, mut hz, mut r) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for _ in 0..n {
                d = self.density.next_sample();
                w = self.width.next_sample();
                hz = self.filter_cutoff.next_sample();
                r = self.filter_resonance.next_sample();
            }
            self.density_chunks[c] = f64::from(d);
            self.width_chunks[c] = f64::from(w);
            self.cutoff_chunks[c] = f64::from(hz);
            self.resonance_chunks[c] = f64::from(r);
        }
        let filter_kind = [
            BiquadKind::Lowpass,
            BiquadKind::Highpass,
            BiquadKind::Bandpass,
        ][(self.values[p::FILTER_TYPE] as usize).min(2)];
        let ctx = VoiceContext {
            sample_rate: self.sample_rate,
            color: self.values[p::COLOR] as usize,
            density_chunks: &self.density_chunks[..chunks],
            width_chunks: &self.width_chunks[..chunks],
            filter_kind,
            cutoff_chunks: &self.cutoff_chunks[..chunks],
            resonance_chunks: &self.resonance_chunks[..chunks],
            key_track: self.values[p::FILTER_KEY_TRACK],
            filter_env_amount: self.values[p::FILTER_ENV_AMOUNT],
            lfo_shape: self.values[p::LFO_SHAPE] as usize,
            lfo_inc: self.values[p::LFO_RATE] / self.sample_rate,
            lfo_cutoff: self.values[p::LFO_CUTOFF],
            lfo_level: self.values[p::LFO_LEVEL],
            lfo_pan: self.values[p::LFO_PAN],
        };
        for i in 0..self.pool.capacity() {
            if !self.pool.slot(i).is_active() {
                continue;
            }
            let v = &mut self.pool.slot_mut(i).voice;
            v.render(out_l, out_r, &ctx);
            let level = v.amp.level() * v.velocity_gain;
            let active = v.amp.is_active();
            self.pool.update_level(i, level);
            if !active {
                self.pool.release(i);
                if self.mono_slot == Some(i) {
                    self.mono_slot = None;
                }
            }
        }
        let mut k = 0usize;
        while k < frames {
            let end = (k + CONTROL_CHUNK).min(frames);
            let pan = self.pan.value();
            let (gl, gr) = (1.0 - pan.max(0.0), 1.0 + pan.min(0.0));
            for j in k..end {
                let gain = self.level.next_sample();
                self.pan.next_sample();
                out_l[j] *= gain * gl;
                out_r[j] *= gain * gr;
            }
            k = end;
        }
    }
}

impl PluginInstance for NoiseSynthInstance {
    fn prepare(&mut self, sample_rate: f64, max_block_size: u32) {
        let max_block = max_block_size as usize;
        if sample_rate != self.sample_rate {
            self.sample_rate = sample_rate;
            self.pool = VoicePool::new();
            self.level = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.pan = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.density = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.width = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.filter_cutoff = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.filter_resonance = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.fix_voice_sample_rates();
            self.mono_slot = None;
            self.held_count = 0;
            self.trigger_counter = 0;
        }
        if max_block != self.max_block {
            self.max_block = max_block;
            let cap = max_block / CONTROL_CHUNK + 2;
            self.density_chunks = vec![0.0; cap];
            self.width_chunks = vec![0.0; cap];
            self.cutoff_chunks = vec![0.0; cap];
            self.resonance_chunks = vec![0.0; cap];
        }
        self.snap_smoothers();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        let (out_l, out_r) = ctx.outputs.split_at_mut(1);
        out_l[0][..ctx.frames].fill(0.0);
        out_r[0][..ctx.frames].fill(0.0);
        let frames = ctx.frames.min(self.max_block);
        let out_l = &mut out_l[0][..frames];
        let out_r = &mut out_r[0][..frames];
        let specs = super::parameter_specs();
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
                        self.handle_note_event(note.kind, note.pitch, note.velocity);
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
        self.pool.clear();
        self.mono_slot = None;
        self.held_count = 0;
        self.trigger_counter = 0;
        self.snap_smoothers();
    }

    fn tail_frames(&self) -> u64 {
        if self.pool.active_count() == 0 {
            return 0;
        }
        ((self.values[p::AMP_ATTACK] + self.values[p::AMP_DECAY] + self.values[p::AMP_RELEASE])
            * self.sample_rate) as u64
            + 2
    }

    fn initial_parameters_applied(&self) -> bool {
        true
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
