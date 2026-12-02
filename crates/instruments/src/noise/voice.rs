//! Per-voice stereo noise synthesis, modulated biquad filtering, ADSR envelopes, and LFO.

use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_dsp::envelope::Adsr;

use crate::wavetable::lfo_value;

use super::color::{NoiseChunkParams, StereoNoiseCore};

pub const CONTROL_CHUNK: usize = 32;

/// Immutable per-segment parameters passed from `NoiseSynthInstance`.
#[derive(Clone, Copy)]
pub struct VoiceContext<'a> {
    pub sample_rate: f64,
    pub color: usize,
    pub density_chunks: &'a [f64],
    pub width_chunks: &'a [f64],
    pub filter_kind: BiquadKind,
    pub cutoff_chunks: &'a [f64],
    pub resonance_chunks: &'a [f64],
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
    filter_l: BiquadF64,
    filter_r: BiquadF64,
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
    lfo_amp: f32,
    pan_l: f32,
    pan_r: f32,
    chunk_params: NoiseChunkParams,
}

impl NoiseVoice {
    pub fn new(sample_rate: f64) -> Self {
        let coeffs = design(BiquadKind::Lowpass, sample_rate, 20_000.0, 0.5, 0.0);
        Self {
            core: StereoNoiseCore::new(1, 0),
            filter_l: BiquadF64::new(coeffs),
            filter_r: BiquadF64::new(coeffs),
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
            lfo_amp: 1.0,
            pan_l: 1.0,
            pan_r: 1.0,
            chunk_params: NoiseChunkParams::new(0, 1.0, 1.0, sample_rate),
        }
    }

    pub fn invalidate_control(&mut self) {
        self.control_remaining = 0;
    }

    pub fn reset_playback_state(&mut self, seed: u32, voice_salt: u32, lfo_phase: f64) {
        self.core.reseed(seed, voice_salt);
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
            let chunk_idx = offset / CONTROL_CHUNK;
            if self.control_remaining == 0 {
                let step_len = CONTROL_CHUNK.min(frames - offset);
                self.chunk_params = NoiseChunkParams::new(
                    ctx.color,
                    ctx.density_chunks[chunk_idx],
                    ctx.width_chunks[chunk_idx],
                    ctx.sample_rate,
                );
                let base_cutoff = ctx.cutoff_chunks[chunk_idx];
                let q = 0.5 + 9.5 * ctx.resonance_chunks[chunk_idx].clamp(0.0, 1.0);

                let lfo = lfo_value(ctx.lfo_shape, self.lfo_phase);
                self.lfo_phase = (self.lfo_phase + ctx.lfo_inc * step_len as f64).rem_euclid(1.0);

                let env_mod = f64::from(self.filter_env.level()) * ctx.filter_env_amount;
                let key_mod = (self.pitch_semis - 60.0) * ctx.key_track;
                let lfo_cut_mod = lfo * ctx.lfo_cutoff;
                let cutoff = (base_cutoff * 2.0f64.powf((env_mod + key_mod + lfo_cut_mod) / 12.0))
                    .clamp(20.0, nyquist_guard);

                let coeffs = design(ctx.filter_kind, ctx.sample_rate, cutoff, q, 0.0);
                self.filter_l.set_coeffs(coeffs);
                self.filter_r.set_coeffs(coeffs);

                self.lfo_amp = (1.0 + lfo * ctx.lfo_level).clamp(0.0, 2.0) as f32;
                let pan = (lfo * ctx.lfo_pan).clamp(-1.0, 1.0) as f32;
                self.pan_l = 1.0 - pan.max(0.0);
                self.pan_r = 1.0 + pan.min(0.0);
                self.control_remaining = step_len;
            }

            let n = self.control_remaining.min(frames - offset);
            let lfo_amp = self.lfo_amp;
            let pan_l = self.pan_l;
            let pan_r = self.pan_r;
            let chunk_params = self.chunk_params;
            for i in offset..offset + n {
                let (nl, nr) = self
                    .core
                    .next_pair(ctx.color, chunk_params.density, &chunk_params);
                let fl = self.filter_l.next(nl as f32);
                let fr = self.filter_r.next(nr as f32);
                let env = self.amp.next_sample() * self.velocity_gain * lfo_amp;
                let _ = self.filter_env.next_sample();
                out_l[i] += fl * env * pan_l;
                out_r[i] += fr * env * pan_r;
            }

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
