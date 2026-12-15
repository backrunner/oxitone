//! Per-voice stereo noise synthesis, state-variable filters and modulation.

use crate::voice_filter::{Coefficients, VoiceFilter};
use oxitone_dsp::biquad::resonance_q;
use oxitone_dsp::biquad::BiquadKind;
use oxitone_dsp::envelope::{Adsr, AdsrStage};

use crate::wavetable::lfo_value;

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
    pub amp: Adsr,
    pub filter_env: Adsr,
    pub lfo_phase: f64,
    pub note: u8,
    pub raw_velocity: f32,
    pub velocity_gain: f32,
    pub pitch_semis: f64,
    pub pitch_target: f64,
    pub glide_step: f64,
    control_remaining: usize,
    declick_total: u32,
    declick_left: u32,
    carry_l: f32,
    carry_r: f32,
    last_l: f32,
    last_r: f32,
    lfo_amp: f32,
    pan_l: f32,
    pan_r: f32,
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
            amp: Adsr::new(sample_rate),
            filter_env: Adsr::new(sample_rate),
            lfo_phase: 0.0,
            note: 60,
            raw_velocity: 1.0,
            velocity_gain: 1.0,
            pitch_semis: 60.0,
            pitch_target: 60.0,
            glide_step: 0.0,
            control_remaining: 0,
            declick_total: (sample_rate * 0.0015).round().max(8.0) as u32,
            declick_left: 0,
            carry_l: 0.0,
            carry_r: 0.0,
            last_l: 0.0,
            last_r: 0.0,
            lfo_amp: 1.0,
            pan_l: 1.0,
            pan_r: 1.0,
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
        self.control_remaining = 0;
    }

    pub fn reset_playback_state(&mut self, seed: u32, voice_salt: u32, lfo_phase: f64) {
        self.core.reseed(seed, voice_salt);
        self.low_cut_l.reset();
        self.low_cut_r.reset();
        self.filter_l.reset();
        self.filter_r.reset();
        self.lfo_phase = lfo_phase.rem_euclid(1.0);
        self.control_remaining = 0;
    }

    fn advance_glide(&mut self, frames: usize) {
        if self.glide_step == 0.0 || self.pitch_semis == self.pitch_target {
            return;
        }
        let next = self.pitch_semis + self.glide_step * frames as f64;
        if (self.glide_step > 0.0 && next >= self.pitch_target)
            || (self.glide_step < 0.0 && next <= self.pitch_target)
        {
            self.pitch_semis = self.pitch_target;
            self.glide_step = 0.0;
        } else {
            self.pitch_semis = next;
        }
    }

    pub fn render(&mut self, out_l: &mut [f32], out_r: &mut [f32], ctx: &VoiceContext<'_>) {
        let frames = out_l.len();
        let nyquist_guard = (ctx.sample_rate * 0.45).max(100.0);
        let mut offset = 0usize;

        while offset < frames {
            if self.control_remaining == 0 {
                let frame = offset;
                self.chunk_params = NoiseChunkParams::new(
                    ctx.color,
                    f64::from(ctx.density_curve[frame]),
                    f64::from(ctx.width_curve[frame]),
                    ctx.sample_rate,
                );
                let base_cutoff = self
                    .motion
                    .cutoff(ctx.motion, f64::from(ctx.cutoff_curve[frame]));
                let [wander, level, balance] = self.motion.drift(ctx.motion);
                let q = resonance_q(f64::from(ctx.resonance_curve[frame]));

                let lfo = lfo_value(ctx.lfo_shape, self.lfo_phase);

                let env_mod = f64::from(self.filter_env.level()) * ctx.filter_env_amount;
                let key_mod = (self.pitch_semis - 60.0) * ctx.key_track;
                let lfo_cut_mod = lfo * ctx.lfo_cutoff;
                let cutoff = (base_cutoff
                    * 2.0f64.powf((env_mod + key_mod + lfo_cut_mod + wander) / 12.0))
                .clamp(20.0, nyquist_guard);

                let low_cut = f64::from(ctx.low_cut_curve[frame]);
                let highpass = (low_cut > 0.).then(|| {
                    Coefficients::new(
                        BiquadKind::Highpass,
                        ctx.sample_rate,
                        low_cut.max(10.0).min(nyquist_guard),
                        std::f64::consts::FRAC_1_SQRT_2,
                    )
                });
                self.low_cut_l.set_optional(highpass);
                self.low_cut_r.set_optional(highpass);
                let coeffs = ctx
                    .filter_kind
                    .map(|kind| Coefficients::new(kind, ctx.sample_rate, cutoff, q));
                self.filter_l.set_optional(coeffs);
                self.filter_r.set_optional(coeffs);

                self.lfo_amp = (1.0 + lfo * ctx.lfo_level + level).clamp(0.0, 2.0) as f32;
                let pan = (lfo * ctx.lfo_pan + balance).clamp(-1.0, 1.0) as f32;
                self.pan_l = 1.0 - pan.max(0.0);
                self.pan_r = 1.0 + pan.min(0.0);
                let chunk = self.motion.control_frames(ctx.motion);
                self.control_remaining = if ctx.filter_env_amount != 0.0
                    && self.filter_env.stage() == AdsrStage::Attack
                {
                    chunk.min(8)
                } else {
                    chunk
                };
            }

            let n = self.control_remaining.min(frames - offset);
            let lfo_amp = self.lfo_amp;
            let pan_l = self.pan_l;
            let pan_r = self.pan_r;
            let chunk_params = self.chunk_params;
            let inv_declick = 1.0 / (self.declick_total + 1) as f32;
            for i in offset..offset + n {
                let (nl, nr) = self.core.next_pair(ctx.color, &chunk_params);
                let (raw_l, raw_r) = (nl as f32, nr as f32);
                let hpl = self.low_cut_l.next(raw_l);
                let hpr = self.low_cut_r.next(raw_r);
                let low_cut_mix = (ctx.low_cut_curve[i] * 0.1).clamp(0.0, 1.0);
                let fl = self.filter_l.next(raw_l + (hpl - raw_l) * low_cut_mix);
                let fr = self.filter_r.next(raw_r + (hpr - raw_r) * low_cut_mix);
                let env = self.amp.next_sample()
                    * self.velocity_gain
                    * lfo_amp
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
            self.advance_glide(n);
            self.control_remaining -= n;
            offset += n;
        }
    }
}

impl Default for NoiseVoice {
    fn default() -> Self {
        Self::new(48_000.0)
    }
}
