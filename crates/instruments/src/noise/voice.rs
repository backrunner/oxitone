//! Per-voice stereo noise synthesis, state-variable filters and modulation.

mod tick;

use crate::control_ramp::{Ramp, Tick};
use crate::glide::Glide;
use crate::voice_filter::{FilterRamp, VoiceFilter};
use oxitone_dsp::biquad::BiquadKind;
use oxitone_dsp::envelope::Adsr;

use super::color::{NoiseChunkParams, StereoNoiseCore};
use super::motion::{Motion, MotionParams};

pub const CONTROL_CHUNK: usize = 32;

/// Immutable per-segment parameters passed from `NoiseSynthInstance`.
#[derive(Clone, Copy)]
pub struct VoiceContext<'a> {
    pub sample_rate: f64,
    pub color: usize,
    pub density_curve: &'a [f32],
    pub width_curve: &'a [f32],
    pub filter_kind: Option<BiquadKind>,
    pub low_cut_curve: &'a [f32],
    pub motion: MotionParams,
    pub cutoff_curve: &'a [f32],
    pub resonance_curve: &'a [f32],
    pub key_track: f64,
    pub filter_env_amount: f64,
    pub lfo_shape: usize,
    pub lfo_inc: f64,
    pub lfo_cutoff: f64,
    pub lfo_level: f64,
    pub lfo_pan: f64,
}

pub struct NoiseVoice {
    core: StereoNoiseCore,
    pub motion: Motion,
    low_cut_l: VoiceFilter,
    low_cut_r: VoiceFilter,
    filter_l: VoiceFilter,
    filter_r: VoiceFilter,
    low_cut: FilterRamp,
    filter: FilterRamp,
    /// Level and the left and right pan gains.
    gains: [Ramp; 3],
    pub amp: Adsr,
    pub filter_env: Adsr,
    pub lfo_phase: f64,
    pub note: u8,
    pub raw_velocity: f32,
    pub velocity_gain: f32,
    pub glide: Glide,
    tick: Tick,
    fresh: bool,
    declick_total: u32,
    declick_left: u32,
    carry_l: f32,
    carry_r: f32,
    last_l: f32,
    last_r: f32,
    chunk_params: NoiseChunkParams,
}

impl NoiseVoice {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            core: StereoNoiseCore::new(1, 0),
            motion: Motion::new(1),
            low_cut_l: VoiceFilter::new(),
            low_cut_r: VoiceFilter::new(),
            filter_l: VoiceFilter::new(),
            filter_r: VoiceFilter::new(),
            low_cut: FilterRamp::new(),
            filter: FilterRamp::new(),
            gains: [Ramp::fixed(1.); 3],
            amp: Adsr::new(sample_rate),
            filter_env: Adsr::new(sample_rate),
            lfo_phase: 0.0,
            note: 60,
            raw_velocity: 1.0,
            velocity_gain: 1.0,
            glide: Glide::new(60.0),
            tick: Tick::new(),
            fresh: true,
            declick_total: (sample_rate * 0.0015).round().max(8.0) as u32,
            declick_left: 0,
            carry_l: 0.0,
            carry_r: 0.0,
            last_l: 0.0,
            last_r: 0.0,
            chunk_params: NoiseChunkParams::new(0, 1.0, 1.0, sample_rate),
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) {
        self.amp = Adsr::new(sample_rate);
        self.filter_env = Adsr::new(sample_rate);
        self.declick_total = (sample_rate * 0.0015).round().max(8.0) as u32;
    }

    pub fn begin_steal_declick(&mut self) {
        if self.last_l != 0.0 || self.last_r != 0.0 {
            self.carry_l = self.last_l;
            self.carry_r = self.last_r;
            self.declick_left = self.declick_total;
        } else {
            self.declick_left = 0;
            self.carry_l = 0.0;
            self.carry_r = 0.0;
        }
        self.amp.reset();
        self.filter_env.reset();
    }

    pub fn has_declick(&self) -> bool {
        self.declick_left > 0
    }

    pub fn clear_declick(&mut self) {
        self.declick_left = 0;
        self.carry_l = 0.0;
        self.carry_r = 0.0;
        self.last_l = 0.0;
        self.last_r = 0.0;
    }

    pub fn invalidate_control(&mut self) {
        self.tick.interrupt();
    }

    pub fn reset_playback_state(&mut self, seed: u32, voice_salt: u32, lfo_phase: f64) {
        self.core.reseed(seed, voice_salt);
        self.low_cut_l.reset();
        self.low_cut_r.reset();
        self.filter_l.reset();
        self.filter_r.reset();
        self.lfo_phase = lfo_phase.rem_euclid(1.0);
        self.tick = Tick::new();
        self.fresh = true;
    }

    pub fn render(&mut self, out_l: &mut [f32], out_r: &mut [f32], ctx: &VoiceContext<'_>) {
        let frames = out_l.len();
        let mut offset = 0usize;

        while offset < frames {
            if self.tick.due() {
                self.begin_tick(ctx, offset);
            }
            let n = self.tick.remaining().min(frames - offset);
            let moving = self.low_cut.is_moving() || self.filter.is_moving();
            let tick = self.tick;
            let remaining = tick.remaining() as f64;
            let gains = self.gains;
            let chunk_params = self.chunk_params;
            let inv_declick = 1.0 / (self.declick_total + 1) as f32;
            for i in offset..offset + n {
                let left = tick.left_at(remaining - (i - offset) as f64);
                if moving {
                    self.tune_filters(left);
                }
                let [level, pan_l, pan_r] = gains.map(|gain| gain.at(left) as f32);
                let (nl, nr) = self.core.next_pair(ctx.color, &chunk_params);
                let (raw_l, raw_r) = (nl as f32, nr as f32);
                let hpl = self.low_cut_l.next(raw_l);
                let hpr = self.low_cut_r.next(raw_r);
                let low_cut_mix = (ctx.low_cut_curve[i] * 0.1).clamp(0.0, 1.0);
                let fl = self.filter_l.next(raw_l + (hpl - raw_l) * low_cut_mix);
                let fr = self.filter_r.next(raw_r + (hpr - raw_r) * low_cut_mix);
                let env = self.amp.next_sample()
                    * self.velocity_gain
                    * level
                    * self.motion.next_gain(ctx.motion);
                let _ = self.filter_env.next_sample();
                let (mut vl, mut vr) = (fl * env * pan_l, fr * env * pan_r);
                if self.declick_left > 0 {
                    let fade = self.declick_left as f32 * inv_declick;
                    vl = self.carry_l * fade + vl * (1.0 - fade);
                    vr = self.carry_r * fade + vr * (1.0 - fade);
                    self.declick_left -= 1;
                }
                self.last_l = vl;
                self.last_r = vr;
                out_l[i] += vl;
                out_r[i] += vr;
            }

            self.lfo_phase = (self.lfo_phase + ctx.lfo_inc * n as f64).rem_euclid(1.0);
            self.motion.advance_drift(ctx.motion, n);
            self.tick.advance(n);
            self.glide.advance(n);
            offset += n;
        }
    }
}

impl Default for NoiseVoice {
    fn default() -> Self {
        Self::new(48_000.0)
    }
}
