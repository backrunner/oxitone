//! Realtime-safe `PluginInstance` for `oxitone.noise@1.0.0`.
//! Preallocates 32 voices and control smoothers; `process` and `reset` are allocation-free.

use oxitone_dsp::biquad::BiquadKind;
use oxitone_dsp::gain_pan::OnePoleSmoother;
use oxitone_dsp::voice::VoicePool;
use oxitone_graph::abi::{PluginInstance, ProcessContext};

use super::motion::MotionParams;
use super::params as p;
use super::voice::{NoiseVoice, VoiceContext};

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
    pub(super) low_cut: OnePoleSmoother,
    pub(super) filter_resonance: OnePoleSmoother,
    density_curve: Vec<f32>,
    width_curve: Vec<f32>,
    cutoff_curve: Vec<f32>,
    low_cut_curve: Vec<f32>,
    resonance_curve: Vec<f32>,
    pub(super) held: [u8; MAX_HELD],
    pub(super) held_count: usize,
    pub(super) mono_slot: Option<usize>,
    pub(super) trigger_counter: u32,
}

impl NoiseSynthInstance {
    pub fn new(sample_rate: f64, max_block: usize, values: Vec<f64>) -> Self {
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
            low_cut: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            filter_resonance: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            density_curve: vec![0.0; max_block],
            width_curve: vec![0.0; max_block],
            cutoff_curve: vec![0.0; max_block],
            low_cut_curve: vec![0.0; max_block],
            resonance_curve: vec![0.0; max_block],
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
            self.pool
                .slot_mut(i)
                .voice
                .set_sample_rate(self.sample_rate);
        }
    }

    fn snap_smoothers(&mut self) {
        self.level.snap(self.values[p::LEVEL] as f32);
        self.pan.snap(self.values[p::PAN] as f32);
        self.density.snap(self.values[p::DENSITY] as f32);
        self.width.snap(self.values[p::WIDTH] as f32);
        self.low_cut.snap(self.values[p::LOW_CUT] as f32);
        self.filter_cutoff
            .snap(self.values[p::FILTER_CUTOFF] as f32);
        self.filter_resonance
            .snap(self.values[p::FILTER_RESONANCE] as f32);
    }

    fn render_segment(&mut self, out_l: &mut [f32], out_r: &mut [f32], beats_per_frame: f64) {
        let frames = out_l.len();
        crate::synth_gain::fill_curve(&mut self.density, &mut self.density_curve[..frames]);
        crate::synth_gain::fill_curve(&mut self.width, &mut self.width_curve[..frames]);
        crate::synth_gain::fill_curve(&mut self.filter_cutoff, &mut self.cutoff_curve[..frames]);
        crate::synth_gain::fill_curve(&mut self.low_cut, &mut self.low_cut_curve[..frames]);
        crate::synth_gain::fill_curve(
            &mut self.filter_resonance,
            &mut self.resonance_curve[..frames],
        );
        let filter_kind = [
            BiquadKind::Lowpass,
            BiquadKind::Highpass,
            BiquadKind::Bandpass,
        ]
        .get(self.values[p::FILTER_TYPE] as usize)
        .copied();
        let ctx = VoiceContext {
            sample_rate: self.sample_rate,
            color: self.values[p::COLOR] as usize,
            density_curve: &self.density_curve[..frames],
            width_curve: &self.width_curve[..frames],
            filter_kind,
            low_cut_curve: &self.low_cut_curve[..frames],
            motion: MotionParams::new(&self.values, beats_per_frame, self.sample_rate),
            cutoff_curve: &self.cutoff_curve[..frames],
            resonance_curve: &self.resonance_curve[..frames],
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
            let active = v.amp.is_active() || v.has_declick();
            if !active {
                v.clear_declick();
            }
            self.pool.update_level(i, level);
            if !active {
                self.pool.release(i);
                if self.mono_slot == Some(i) {
                    self.mono_slot = None;
                }
            }
        }
        crate::synth_gain::apply_output(&mut self.level, &mut self.pan, out_l, out_r);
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
            self.low_cut = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.filter_resonance = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.fix_voice_sample_rates();
            self.mono_slot = None;
            self.held_count = 0;
            self.trigger_counter = 0;
        }
        if max_block != self.max_block {
            self.max_block = max_block;
            self.density_curve = vec![0.0; max_block];
            self.width_curve = vec![0.0; max_block];
            self.cutoff_curve = vec![0.0; max_block];
            self.low_cut_curve = vec![0.0; max_block];
            self.resonance_curve = vec![0.0; max_block];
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
        let beat_step = crate::block::mean_bpm(ctx.transport, frames, self.sample_rate)
            / (60. * self.sample_rate);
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
                    beat_step,
                ),
            }
        });
    }

    fn reset(&mut self) {
        // VoicePool::clear releases slots but retains their envelope levels.
        for i in 0..self.pool.capacity() {
            let voice = &mut self.pool.slot_mut(i).voice;
            voice.amp.reset();
            voice.filter_env.reset();
            voice.clear_declick();
        }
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
        let declick = (self.sample_rate * 0.0015).ceil() as u64;
        let env =
            ((self.values[p::AMP_ATTACK] + self.values[p::AMP_DECAY] + self.values[p::AMP_RELEASE])
                * self.sample_rate) as u64;
        env.max(declick) + 2
    }

    fn initial_parameters_applied(&self) -> bool {
        true
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
