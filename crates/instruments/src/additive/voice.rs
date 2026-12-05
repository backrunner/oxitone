//! Per-voice additive oscillator bank (up to 64 bandlimited partials) with
//! stereo partial spread, high-harmonic damping, LFO, mod envelope, and ADSR.

use std::sync::OnceLock;

use oxitone_dsp::envelope::Adsr;
use oxitone_dsp::gain_pan::equal_power_gains;

use super::spectrum::{compute_spectrum, fast_sin_unit, PartialBin, SpectrumConfig, MAX_PARTIALS};

pub const CONTROL_CHUNK: usize = 32;

fn pan_sin_table() -> &'static [f32; MAX_PARTIALS] {
    static TABLE: OnceLock<[f32; MAX_PARTIALS]> = OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|idx| {
            if idx == 0 {
                0.0
            } else {
                (idx as f32 * 1.93).sin()
            }
        })
    })
}

/// Immutable control parameters passed from `AdditiveSynthInstance` per segment.
#[derive(Clone, Copy)]
pub struct VoiceContext<'a> {
    pub sample_rate: f64,
    pub partials: usize,
    pub rolloff_chunks: &'a [f64],
    pub even_odd: f64,
    pub fundamental_chunks: &'a [f64],
    pub stretch: f64,
    pub formant_chunks: &'a [f64],
    pub formant_width: f64,
    pub formant_depth: f64,
    pub comb: f64,
    pub harmonic_decay: f64,
    pub shimmer: f64,
    pub spread_chunks: &'a [f32],
    pub mod_rolloff: f64,
    pub mod_formant: f64,
    pub lfo_shape: usize,
    pub lfo_inc: f64,
    pub lfo_pitch: f64,
    pub lfo_formant: f64,
    pub lfo_even_odd: f64,
}

pub struct AdditiveVoice {
    phases: [f64; MAX_PARTIALS],
    inc: [f64; MAX_PARTIALS],
    amp_l: [f32; MAX_PARTIALS],
    amp_r: [f32; MAX_PARTIALS],
    pan_l: [f32; MAX_PARTIALS],
    pan_r: [f32; MAX_PARTIALS],
    last_spread: f32,
    partial_decay: [f32; MAX_PARTIALS],
    active_partials: usize,
    pub amp: Adsr,
    pub mod_env: Adsr,
    pub lfo_phase: f64,
    pub note: u8,
    pub raw_velocity: f32,
    pub velocity_gain: f32,
    pub pitch_semis: f64,
    pub pitch_target: f64,
    pub glide_step: f64,
    control_remaining: usize,
}

impl AdditiveVoice {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            phases: [0.0; MAX_PARTIALS],
            inc: [0.0; MAX_PARTIALS],
            amp_l: [0.0; MAX_PARTIALS],
            amp_r: [0.0; MAX_PARTIALS],
            pan_l: [std::f32::consts::FRAC_1_SQRT_2; MAX_PARTIALS],
            pan_r: [std::f32::consts::FRAC_1_SQRT_2; MAX_PARTIALS],
            last_spread: 0.0,
            partial_decay: [1.0; MAX_PARTIALS],
            active_partials: 0,
            amp: Adsr::new(sample_rate),
            mod_env: Adsr::new(sample_rate),
            lfo_phase: 0.0,
            note: 0,
            raw_velocity: 1.0,
            velocity_gain: 1.0,
            pitch_semis: 60.0,
            pitch_target: 60.0,
            glide_step: 0.0,
            control_remaining: 0,
        }
    }

    pub fn invalidate_control(&mut self) {
        self.control_remaining = 0;
    }

    pub fn start_phases(&mut self, spread: f64) {
        self.phases[0] = 0.0;
        for h in 1..MAX_PARTIALS {
            self.phases[h] = (spread * ((h as f64 * 0.618_033_988_75).fract())).rem_euclid(1.0);
        }
        self.partial_decay.fill(1.0);
        self.control_remaining = 0;
    }

    pub fn reset_playback_state(&mut self) {
        self.phases.fill(0.0);
        self.partial_decay.fill(1.0);
        self.lfo_phase = 0.0;
        self.control_remaining = 0;
    }

    fn advance_glide(&mut self, frames: f64) {
        if self.glide_step == 0.0 || self.pitch_semis == self.pitch_target {
            return;
        }
        let next = self.pitch_semis + self.glide_step * frames;
        let overshot = (self.glide_step > 0.0) == (next > self.pitch_target);
        self.pitch_semis = if overshot { self.pitch_target } else { next };
    }

    fn update_control(&mut self, ctx: &VoiceContext<'_>, chunk_idx: usize, chunk_frames: usize) {
        let lfo = crate::wavetable::lfo_value(ctx.lfo_shape, self.lfo_phase);
        let mod_val = f64::from(self.mod_env.level());
        let modulated_semis = self.pitch_semis + lfo * ctx.lfo_pitch;
        let base_freq = 440.0 * 2f64.powf((modulated_semis - 69.0) / 12.0);
        let formant_semis = mod_val * ctx.mod_formant + lfo * ctx.lfo_formant;
        let eff_formant =
            (ctx.formant_chunks[chunk_idx] * 2f64.powf(formant_semis / 12.0)).clamp(40.0, 18_000.0);

        let cfg = SpectrumConfig {
            partials: ctx.partials,
            rolloff: ctx.rolloff_chunks[chunk_idx] - mod_val * ctx.mod_rolloff * 1.2,
            even_odd: ctx.even_odd + lfo * ctx.lfo_even_odd,
            fundamental: ctx.fundamental_chunks[chunk_idx],
            stretch: ctx.stretch,
            formant_hz: eff_formant,
            formant_width: ctx.formant_width,
            formant_depth: ctx.formant_depth,
            comb: ctx.comb,
            shimmer: ctx.shimmer,
        };
        let mut bins = [PartialBin::default(); MAX_PARTIALS];
        self.active_partials = compute_spectrum(base_freq, ctx.sample_rate, &cfg, &mut bins);

        let inv_sr = 1.0 / ctx.sample_rate;
        let dt = chunk_frames as f64 * inv_sr;
        let spread = ctx.spread_chunks[chunk_idx];
        if spread != self.last_spread {
            self.last_spread = spread;
            if spread == 0.0 {
                self.pan_l.fill(std::f32::consts::FRAC_1_SQRT_2);
                self.pan_r.fill(std::f32::consts::FRAC_1_SQRT_2);
            } else {
                let pan_sin = pan_sin_table();
                self.pan_l[0] = std::f32::consts::FRAC_1_SQRT_2;
                self.pan_r[0] = std::f32::consts::FRAC_1_SQRT_2;
                for idx in 1..MAX_PARTIALS {
                    let (gl, gr) = equal_power_gains(spread * pan_sin[idx]);
                    self.pan_l[idx] = gl;
                    self.pan_r[idx] = gr;
                }
            }
        }
        let damp_step = if ctx.harmonic_decay > 0.0 {
            (-ctx.harmonic_decay * 6.0 / 31.0 * dt).exp()
        } else {
            1.0
        };
        let mut damp = 1.0f64;
        for idx in 0..self.active_partials {
            self.inc[idx] = bins[idx].freq_hz * inv_sr;
            if idx > 0 && ctx.harmonic_decay > 0.0 {
                damp *= damp_step;
                self.partial_decay[idx] = (self.partial_decay[idx] * damp as f32).max(0.0);
            }
            let mag = bins[idx].amp * self.partial_decay[idx];
            self.amp_l[idx] = mag * self.pan_l[idx];
            self.amp_r[idx] = mag * self.pan_r[idx];
        }
    }

    pub fn render(&mut self, out_l: &mut [f32], out_r: &mut [f32], ctx: &VoiceContext<'_>) {
        let mut offset = 0usize;
        let total = out_l.len();
        while offset < total {
            let chunk_idx = offset / CONTROL_CHUNK;
            if self.control_remaining == 0 {
                let step_len = CONTROL_CHUNK.min(total - offset);
                self.update_control(ctx, chunk_idx, step_len);
                self.control_remaining = step_len;
            }
            let n = self.control_remaining.min(total - offset);
            let active = self.active_partials;
            let quads = active / 4;
            let mono = self.last_spread == 0.0;
            for i in 0..n {
                let env = self.amp.next_sample() * self.velocity_gain;
                let _ = self.mod_env.next_sample();
                if mono {
                    let (mut s0, mut s1, mut s2, mut s3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                    for g in 0..quads {
                        let b = g * 4;
                        let p0 = self.phases[b];
                        let p1 = self.phases[b + 1];
                        let p2 = self.phases[b + 2];
                        let p3 = self.phases[b + 3];
                        s0 += fast_sin_unit(p0) * self.amp_l[b];
                        s1 += fast_sin_unit(p1) * self.amp_l[b + 1];
                        s2 += fast_sin_unit(p2) * self.amp_l[b + 2];
                        s3 += fast_sin_unit(p3) * self.amp_l[b + 3];
                        let n0 = p0 + self.inc[b];
                        let n1 = p1 + self.inc[b + 1];
                        let n2 = p2 + self.inc[b + 2];
                        let n3 = p3 + self.inc[b + 3];
                        self.phases[b] = if n0 >= 1.0 { n0 - 1.0 } else { n0 };
                        self.phases[b + 1] = if n1 >= 1.0 { n1 - 1.0 } else { n1 };
                        self.phases[b + 2] = if n2 >= 1.0 { n2 - 1.0 } else { n2 };
                        self.phases[b + 3] = if n3 >= 1.0 { n3 - 1.0 } else { n3 };
                    }
                    let mut sum = (s0 + s1) + (s2 + s3);
                    for h in (quads * 4)..active {
                        let p = self.phases[h];
                        sum += fast_sin_unit(p) * self.amp_l[h];
                        let next_p = p + self.inc[h];
                        self.phases[h] = if next_p >= 1.0 { next_p - 1.0 } else { next_p };
                    }
                    let v = sum * env;
                    out_l[offset + i] += v;
                    out_r[offset + i] += v;
                } else {
                    let (mut l0, mut l1, mut l2, mut l3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                    let (mut r0, mut r1, mut r2, mut r3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                    for g in 0..quads {
                        let b = g * 4;
                        let p0 = self.phases[b];
                        let p1 = self.phases[b + 1];
                        let p2 = self.phases[b + 2];
                        let p3 = self.phases[b + 3];
                        let v0 = fast_sin_unit(p0);
                        let v1 = fast_sin_unit(p1);
                        let v2 = fast_sin_unit(p2);
                        let v3 = fast_sin_unit(p3);
                        l0 += v0 * self.amp_l[b];
                        l1 += v1 * self.amp_l[b + 1];
                        l2 += v2 * self.amp_l[b + 2];
                        l3 += v3 * self.amp_l[b + 3];
                        r0 += v0 * self.amp_r[b];
                        r1 += v1 * self.amp_r[b + 1];
                        r2 += v2 * self.amp_r[b + 2];
                        r3 += v3 * self.amp_r[b + 3];
                        let n0 = p0 + self.inc[b];
                        let n1 = p1 + self.inc[b + 1];
                        let n2 = p2 + self.inc[b + 2];
                        let n3 = p3 + self.inc[b + 3];
                        self.phases[b] = if n0 >= 1.0 { n0 - 1.0 } else { n0 };
                        self.phases[b + 1] = if n1 >= 1.0 { n1 - 1.0 } else { n1 };
                        self.phases[b + 2] = if n2 >= 1.0 { n2 - 1.0 } else { n2 };
                        self.phases[b + 3] = if n3 >= 1.0 { n3 - 1.0 } else { n3 };
                    }
                    let mut sum_l = (l0 + l1) + (l2 + l3);
                    let mut sum_r = (r0 + r1) + (r2 + r3);
                    for h in (quads * 4)..active {
                        let p = self.phases[h];
                        let s = fast_sin_unit(p);
                        sum_l += s * self.amp_l[h];
                        sum_r += s * self.amp_r[h];
                        let next_p = p + self.inc[h];
                        self.phases[h] = if next_p >= 1.0 { next_p - 1.0 } else { next_p };
                    }
                    out_l[offset + i] += sum_l * env;
                    out_r[offset + i] += sum_r * env;
                }
                let next_lfo = self.lfo_phase + ctx.lfo_inc;
                self.lfo_phase = if next_lfo >= 1.0 {
                    next_lfo - 1.0
                } else {
                    next_lfo
                };
            }
            self.advance_glide(n as f64);
            self.control_remaining -= n;
            offset += n;
        }
    }
}

impl Default for AdditiveVoice {
    fn default() -> Self {
        Self::new(48_000.0)
    }
}
