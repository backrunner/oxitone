//! Realtime-safe `PluginInstance` for `oxitone.additive@1.0.0`.
//! Preallocates 32 voices and control smoothers; `process` is allocation-free.

use oxitone_dsp::envelope::Adsr;
use oxitone_dsp::gain_pan::OnePoleSmoother;
use oxitone_dsp::voice::VoicePool;
use oxitone_graph::abi::{PluginInstance, ProcessContext};

use super::params as p;
use super::voice::{AdditiveVoice, VoiceContext, CONTROL_CHUNK};

const MAX_VOICES: usize = 32;
pub(super) const MAX_HELD: usize = 16;
const SMOOTH_MS: f64 = 5.0;

pub struct AdditiveSynthInstance {
    pub(super) sample_rate: f64,
    max_block: usize,
    pub(super) values: Vec<f64>,
    pub(super) pool: VoicePool<AdditiveVoice, MAX_VOICES>,
    pub(super) level: OnePoleSmoother,
    pub(super) pan: OnePoleSmoother,
    pub(super) rolloff: OnePoleSmoother,
    pub(super) fundamental: OnePoleSmoother,
    pub(super) formant_center: OnePoleSmoother,
    pub(super) spread: OnePoleSmoother,
    rolloff_chunks: Vec<f64>,
    fundamental_chunks: Vec<f64>,
    formant_chunks: Vec<f64>,
    spread_chunks: Vec<f32>,
    pub(super) held: [u8; MAX_HELD],
    pub(super) held_count: usize,
    pub(super) mono_slot: Option<usize>,
}

impl AdditiveSynthInstance {
    pub fn new(sample_rate: f64, max_block: usize, values: Vec<f64>) -> Self {
        let cap = max_block / CONTROL_CHUNK + 2;
        let mut instance = Self {
            sample_rate,
            max_block,
            values,
            pool: VoicePool::new(),
            level: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            pan: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            rolloff: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            fundamental: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            formant_center: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            spread: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            rolloff_chunks: vec![0.0; cap],
            fundamental_chunks: vec![0.0; cap],
            formant_chunks: vec![0.0; cap],
            spread_chunks: vec![0.0; cap],
            held: [0; MAX_HELD],
            held_count: 0,
            mono_slot: None,
        };
        instance.fix_voice_sample_rates();
        instance.snap_smoothers();
        instance
    }

    fn fix_voice_sample_rates(&mut self) {
        for i in 0..self.pool.capacity() {
            let v = &mut self.pool.slot_mut(i).voice;
            v.amp = Adsr::new(self.sample_rate);
            v.mod_env = Adsr::new(self.sample_rate);
        }
    }

    fn snap_smoothers(&mut self) {
        self.level.snap(self.values[p::LEVEL] as f32);
        self.pan.snap(self.values[p::PAN] as f32);
        self.rolloff.snap(self.values[p::ROLLOFF] as f32);
        self.fundamental.snap(self.values[p::FUNDAMENTAL] as f32);
        self.formant_center
            .snap(self.values[p::FORMANT_CENTER] as f32);
        self.spread.snap(self.values[p::SPREAD] as f32);
    }

    fn render_segment(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let frames = out_l.len();
        let chunks = frames.div_ceil(CONTROL_CHUNK);
        for c in 0..chunks {
            let n = CONTROL_CHUNK.min(frames - c * CONTROL_CHUNK);
            let (mut r, mut f, mut hz, mut s) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for _ in 0..n {
                r = self.rolloff.next_sample();
                f = self.fundamental.next_sample();
                hz = self.formant_center.next_sample();
                s = self.spread.next_sample();
            }
            self.rolloff_chunks[c] = f64::from(r);
            self.fundamental_chunks[c] = f64::from(f);
            self.formant_chunks[c] = f64::from(hz);
            self.spread_chunks[c] = s;
        }
        let ctx = VoiceContext {
            sample_rate: self.sample_rate,
            partials: self.values[p::PARTIALS] as usize,
            rolloff_chunks: &self.rolloff_chunks[..chunks],
            even_odd: self.values[p::EVEN_ODD],
            fundamental_chunks: &self.fundamental_chunks[..chunks],
            stretch: self.values[p::STRETCH],
            formant_chunks: &self.formant_chunks[..chunks],
            formant_width: self.values[p::FORMANT_WIDTH],
            formant_depth: self.values[p::FORMANT_DEPTH],
            comb: self.values[p::COMB],
            harmonic_decay: self.values[p::HARMONIC_DECAY],
            shimmer: self.values[p::SHIMMER],
            spread_chunks: &self.spread_chunks[..chunks],
            mod_rolloff: self.values[p::MOD_ENV_ROLLOFF],
            mod_formant: self.values[p::MOD_ENV_FORMANT],
            lfo_shape: self.values[p::LFO_SHAPE] as usize,
            lfo_inc: self.values[p::LFO_RATE] / self.sample_rate,
            lfo_pitch: self.values[p::LFO_PITCH],
            lfo_formant: self.values[p::LFO_FORMANT],
            lfo_even_odd: self.values[p::LFO_EVEN_ODD],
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

impl PluginInstance for AdditiveSynthInstance {
    fn prepare(&mut self, sample_rate: f64, max_block_size: u32) {
        let max_block = max_block_size as usize;
        if sample_rate != self.sample_rate {
            self.sample_rate = sample_rate;
            self.pool = VoicePool::new();
            self.level = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.pan = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.rolloff = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.fundamental = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.formant_center = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.spread = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.fix_voice_sample_rates();
            self.mono_slot = None;
            self.held_count = 0;
        }
        if max_block != self.max_block {
            self.max_block = max_block;
            let cap = max_block / CONTROL_CHUNK + 2;
            self.rolloff_chunks = vec![0.0; cap];
            self.fundamental_chunks = vec![0.0; cap];
            self.formant_chunks = vec![0.0; cap];
            self.spread_chunks = vec![0.0; cap];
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
