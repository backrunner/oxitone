//! Drumkit realtime DSP instance: 32 preallocated varispeed sample voices,
//! one-shot or gate trigger, mutual choke groups, per-pad pan/tuning,
//! per-role level/tune/decay macros, and stereo tone tilt EQ. RT-safe.

use oxitone_core::wire::ResampleQuality;
use oxitone_dsp::envelope::AdsrStage;
use oxitone_dsp::gain_pan::{stereo_balance_gains, OnePoleSmoother};
use oxitone_graph::abi::{NoteEventKind, PluginInstance, ProcessContext};

use super::bank::{role_decay, role_level, role_tune, DrumBank, StereoTiltEq};
use super::params as p;
use super::MAX_VOICES;
use crate::sample_voice::{SampleVoicePool, VoiceStart, MAX_RATE, MIN_RATE};

const SMOOTH_MS: f64 = 5.0;
const CHOKE_RELEASE_S: f64 = 0.005;
const GATE_RELEASE_S: f64 = 0.025;

pub struct DrumkitInstance {
    sample_rate: f64,
    max_block: usize,
    resample_quality: ResampleQuality,
    values: Vec<f64>,
    bank: DrumBank,
    voice_regions: [usize; MAX_VOICES],
    voice_choke_groups: [u8; MAX_VOICES],
    voice_choked: [bool; MAX_VOICES],
    pool: SampleVoicePool,
    tilt: StereoTiltEq,
    level: OnePoleSmoother,
    pan: OnePoleSmoother,
    zeros: Vec<f32>,
}

impl DrumkitInstance {
    pub(crate) fn new(
        resample_quality: ResampleQuality,
        sample_rate: f64,
        max_block: usize,
        values: Vec<f64>,
        bank: DrumBank,
    ) -> Self {
        let tone = values[p::TONE] as f32;
        let mut instance = Self {
            sample_rate,
            max_block,
            resample_quality,
            values,
            bank,
            voice_regions: [0; MAX_VOICES],
            voice_choke_groups: [0; MAX_VOICES],
            voice_choked: [false; MAX_VOICES],
            pool: SampleVoicePool::with_quality(
                MAX_VOICES,
                resample_quality,
                sample_rate,
                max_block,
            ),
            tilt: StereoTiltEq::new(sample_rate, tone),
            level: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            pan: OnePoleSmoother::new(sample_rate, SMOOTH_MS),
            zeros: vec![0.0; max_block],
        };
        instance.snap_smoothers();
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
            _ => {}
        }
    }

    fn note_on(&mut self, pitch: u8, velocity: f32) {
        let vel = if velocity.is_finite() {
            velocity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let Some(index) = self.bank.select(pitch, vel) else {
            return;
        };
        let region = &self.bank.regions[index];
        if region.choke_group > 0 {
            for i in 0..self.pool.len() {
                if self.pool.voice(i).active
                    && self.voice_choke_groups[i] == region.choke_group
                    && !self.voice_choked[i]
                {
                    let voice = self.pool.voice_mut(i);
                    voice.amp.set_curves(0.0, 0.0, -0.35);
                    voice.amp.set_params(0.0, 0.0, 1.0, CHOKE_RELEASE_S);
                    voice.amp.note_off();
                    self.voice_choked[i] = true;
                }
            }
        }
        let semitones = (f64::from(pitch) - region.root)
            + region.tune_semitones
            + self.values[p::TRANSPOSE]
            + role_tune(&self.values, region.role);
        let rate = 2f64.powf(semitones / 12.0).clamp(MIN_RATE, MAX_RATE);
        let sensitivity = self.values[p::VELOCITY_SENSITIVITY];
        let vel_gain = (1.0 - sensitivity) + sensitivity * f64::from(vel);
        let gain = (region.gain * role_level(&self.values, region.role) * vel_gain) as f32;
        let attack = self.values[p::ATTACK];
        let eff_decay =
            (self.values[p::DECAY] * role_decay(&self.values, region.role)).clamp(0.05, 1.0);
        let natural_sec = (region.sample.frames() as f64 / self.sample_rate) / rate;
        let (adsr, decay_curve) = if eff_decay >= 0.999 {
            ((attack, 0.0, 1.0, GATE_RELEASE_S), (0.0, 0.0, 0.0))
        } else {
            (
                (
                    attack,
                    (natural_sec * eff_decay).max(0.012),
                    0.0,
                    GATE_RELEASE_S,
                ),
                (0.0, -0.45, -0.35),
            )
        };
        let pan = region.pan as f32;
        let stream_len = region.sample.frames();

        let slot = self.pool.allocate(gain);
        self.voice_regions[slot] = index;
        self.voice_choke_groups[slot] = self.bank.regions[index].choke_group;
        self.voice_choked[slot] = false;
        let voice = self.pool.voice_mut(slot);
        voice
            .amp
            .set_curves(decay_curve.0, decay_curve.1, decay_curve.2);
        voice.start(VoiceStart {
            note: pitch,
            rate,
            base: 0,
            stream_len,
            loop_region: None,
            reverse: false,
            gain,
            pan,
            adsr,
        });
    }

    fn note_off(&mut self, pitch: u8) {
        if (self.values[p::PLAY_MODE] as usize) == p::PLAY_MODE_ONESHOT {
            return;
        }
        for i in 0..self.pool.len() {
            if self.pool.voice(i).active
                && !self.voice_choked[i]
                && self.pool.voice(i).note == pitch
            {
                self.pool.voice_mut(i).amp.note_off();
            }
        }
    }

    fn render_segment(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let frames = out_l.len();
        for i in 0..self.pool.len() {
            if !self.pool.voice(i).active {
                continue;
            }
            let sample = &*self.bank.regions[self.voice_regions[i]].sample;
            let chans: [&[f32]; 2] = [
                &sample.channels[0],
                sample.channels.get(1).unwrap_or(&sample.channels[0]),
            ];
            let voice = self.pool.voice_mut(i);
            voice.render(&chans, &self.zeros, out_l, out_r);
            voice.level = voice.amp.level() * voice.gain();
            if voice.is_drained()
                || !voice.amp.is_active()
                || (voice.amp.stage() == AdsrStage::Sustain && voice.amp.level() == 0.0)
            {
                self.pool.release(i);
                self.voice_choke_groups[i] = 0;
                self.voice_choked[i] = false;
            }
        }
        let tone = self.values[p::TONE] as f32;
        self.tilt.process(self.sample_rate, tone, out_l, out_r);
        if self.level.is_settled() && self.pan.is_settled() {
            let gain = self.level.value();
            let (gl, gr) = stereo_balance_gains(self.pan.value());
            let (gain_l, gain_r) = (gain * gl, gain * gr);
            for j in 0..frames {
                out_l[j] *= gain_l;
                out_r[j] *= gain_r;
            }
        } else {
            for j in 0..frames {
                let gain = self.level.next_sample();
                let (gl, gr) = stereo_balance_gains(self.pan.next_sample());
                out_l[j] *= gain * gl;
                out_r[j] *= gain * gr;
            }
        }
    }
}

impl PluginInstance for DrumkitInstance {
    fn prepare(&mut self, sample_rate: f64, max_block_size: u32) {
        let max_block = (max_block_size as usize).max(1);
        if sample_rate != self.sample_rate || max_block != self.max_block {
            self.sample_rate = sample_rate;
            self.max_block = max_block;
            self.pool = SampleVoicePool::with_quality(
                MAX_VOICES,
                self.resample_quality,
                sample_rate,
                max_block,
            );
            self.tilt = StereoTiltEq::new(sample_rate, self.values[p::TONE] as f32);
            self.level = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.pan = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.zeros = vec![0.0; max_block];
        }
        self.reset();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        let (out_l, out_r) = ctx.outputs.split_at_mut(1);
        out_l[0][..ctx.frames].fill(0.0);
        out_r[0][..ctx.frames].fill(0.0);
        let frames = ctx.frames.min(self.max_block);
        let out_l = &mut out_l[0][..frames];
        let out_r = &mut out_r[0][..frames];
        if self.bank.regions.is_empty() {
            return;
        }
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
        self.voice_choke_groups.fill(0);
        self.voice_choked.fill(false);
        self.tilt.reset();
        self.snap_smoothers();
    }

    fn tail_frames(&self) -> u64 {
        if self.pool.active_count() == 0 {
            return 0;
        }
        let mut longest = 0u64;
        for i in 0..self.pool.len() {
            let voice = self.pool.voice(i);
            if !voice.active {
                continue;
            }
            let stream = (voice.remaining_input_frames() as f64 / voice.rate()) as u64;
            longest = longest.max(stream);
        }
        longest + 64
    }

    fn initial_parameters_applied(&self) -> bool {
        true
    }

    fn latency_frames(&self) -> u64 {
        0
    }
}
