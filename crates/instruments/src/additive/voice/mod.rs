//! Per-voice additive oscillator bank (up to 64 bandlimited partials) with
//! stereo partial spread, high-harmonic damping, LFO, mod envelope, and ADSR.

mod partials;

pub(super) use partials::warm_pan_table;

use crate::control_ramp::{Ramp, Relative, Tick};
use crate::glide::Glide;

use super::spectrum::{compute_spectrum, fast_sin_unit, PartialBin, SpectrumConfig, MAX_PARTIALS};
use oxitone_dsp::envelope::Adsr;

pub const CONTROL_CHUNK: usize = 32;

/// Immutable control parameters passed from `AdditiveSynthInstance` per segment.
#[derive(Clone, Copy)]
pub struct VoiceContext<'a> {
    pub sample_rate: f64,
    pub partials: usize,
    pub rolloff_curve: &'a [f32],
    pub even_odd: f64,
    pub fundamental_curve: &'a [f32],
    pub stretch: f64,
    pub formant_curve: &'a [f32],
    pub formant_width: f64,
    pub formant_depth: f64,
    pub comb: f64,
    pub harmonic_decay: f64,
    pub shimmer: f64,
    pub spread_curve: &'a [f32],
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
    /// Highest and final pitch of the tick, and the shape the amplitudes were computed for.
    spectrum: Option<([f64; 2], SpectrumConfig)>,
    amplitudes: [f32; MAX_PARTIALS],
    amp_l: [f32; MAX_PARTIALS],
    amp_r: [f32; MAX_PARTIALS],
    step_l: [f32; MAX_PARTIALS],
    step_r: [f32; MAX_PARTIALS],
    pan_l: [f32; MAX_PARTIALS],
    pan_r: [f32; MAX_PARTIALS],
    last_spread: f32,
    partial_decay: [f32; MAX_PARTIALS],
    active_partials: usize,
    render_partials: usize,
    amp_initialized: bool,
    elapsed: usize,
    declick_total: u32,
    declick_left: u32,
    carry_l: f32,
    carry_r: f32,
    last_l: f32,
    last_r: f32,
    pub amp: Adsr,
    pub mod_env: Adsr,
    pub lfo_phase: f64,
    pub note: u8,
    pub raw_velocity: f32,
    pub velocity_gain: f32,
    note_glide: Glide,
    tick: Tick,
    pitch: Ramp,
    glide: Relative,
    /// The next tick starts on its own pitch instead of gliding from the last one.
    pitch_jump: bool,
}

impl AdditiveVoice {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            phases: [0.0; MAX_PARTIALS],
            inc: [0.0; MAX_PARTIALS],
            spectrum: None,
            amplitudes: [0.; MAX_PARTIALS],
            amp_l: [0.0; MAX_PARTIALS],
            amp_r: [0.0; MAX_PARTIALS],
            step_l: [0.0; MAX_PARTIALS],
            step_r: [0.0; MAX_PARTIALS],
            pan_l: [std::f32::consts::FRAC_1_SQRT_2; MAX_PARTIALS],
            pan_r: [std::f32::consts::FRAC_1_SQRT_2; MAX_PARTIALS],
            last_spread: 0.0,
            partial_decay: [1.0; MAX_PARTIALS],
            active_partials: 0,
            render_partials: 0,
            amp_initialized: false,
            elapsed: 0,
            declick_total: (sample_rate * 0.0015).round().max(8.0) as u32,
            declick_left: 0,
            carry_l: 0.0,
            carry_r: 0.0,
            last_l: 0.0,
            last_r: 0.0,
            amp: Adsr::new(sample_rate),
            mod_env: Adsr::new(sample_rate),
            lfo_phase: 0.0,
            note: 0,
            raw_velocity: 1.0,
            velocity_gain: 1.0,
            note_glide: Glide::new(60.0),
            tick: Tick::new(),
            pitch: Ramp::fixed(261.63),
            glide: Relative::STILL,
            pitch_jump: true,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) {
        self.amp = Adsr::new(sample_rate);
        self.mod_env = Adsr::new(sample_rate);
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
        self.mod_env.reset();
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

    pub fn start_phases(&mut self, spread: f64) {
        self.phases[0] = 0.0;
        for (h, phase) in self.phases.iter_mut().enumerate().skip(1) {
            *phase = (spread * ((h as f64 * 0.618_033_988_75).fract())).rem_euclid(1.0);
        }
        self.partial_decay.fill(1.0);
        self.amp_initialized = false;
        self.elapsed = 0;
        self.tick = Tick::new();
        self.pitch_jump = true;
    }

    pub fn reset_playback_state(&mut self) {
        self.phases.fill(0.0);
        self.inc.fill(0.0);
        self.amplitudes.fill(0.0);
        self.amp_l.fill(0.0);
        self.amp_r.fill(0.0);
        self.step_l.fill(0.0);
        self.step_r.fill(0.0);
        self.spectrum = None;
        self.active_partials = 0;
        self.render_partials = 0;
        self.amp_initialized = false;
        self.partial_decay.fill(1.0);
        self.elapsed = 0;
        self.lfo_phase = 0.0;
        self.tick = Tick::new();
        self.pitch_jump = true;
    }

    /// Glide to `note` over `samples`, or jump there when that is zero.
    pub fn move_to(&mut self, note: u8, samples: f64) {
        self.pitch_jump |= self.note_glide.move_to(note, samples);
        self.note = note;
    }

    pub fn render(&mut self, out_l: &mut [f32], out_r: &mut [f32], ctx: &VoiceContext<'_>) {
        let mut offset = 0usize;
        let total = out_l.len();
        while offset < total {
            if self.tick.due() {
                self.begin_tick(ctx, offset);
            }
            let n = self.tick.remaining().min(total - offset);
            let remaining = self.tick.remaining() as f64;
            let active = self.render_partials;
            let quads = active / 4;
            let mono = self.last_spread == 0.0;
            let inv_declick = 1.0 / (self.declick_total + 1) as f32;
            for i in 0..n {
                let glide = self.glide.at(remaining - i as f64);
                let env = self.amp.next_sample() * self.velocity_gain;
                let _ = self.mod_env.next_sample();
                let (mut vl, mut vr) = if mono {
                    let (mut s0, mut s1, mut s2, mut s3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                    for g in 0..quads {
                        let b = g * 4;
                        s0 += fast_sin_unit(self.phases[b]) * self.amp_l[b];
                        s1 += fast_sin_unit(self.phases[b + 1]) * self.amp_l[b + 1];
                        s2 += fast_sin_unit(self.phases[b + 2]) * self.amp_l[b + 2];
                        s3 += fast_sin_unit(self.phases[b + 3]) * self.amp_l[b + 3];
                        for k in 0..4 {
                            self.amp_l[b + k] += self.step_l[b + k];
                            let np = self.phases[b + k] + self.inc[b + k] * glide;
                            self.phases[b + k] = if np >= 1.0 { np - 1.0 } else { np };
                        }
                    }
                    let mut sum = (s0 + s1) + (s2 + s3);
                    for h in (quads * 4)..active {
                        let p = self.phases[h];
                        sum += fast_sin_unit(p) * self.amp_l[h];
                        self.amp_l[h] += self.step_l[h];
                        let next_p = p + self.inc[h] * glide;
                        self.phases[h] = if next_p >= 1.0 { next_p - 1.0 } else { next_p };
                    }
                    let v = sum * env;
                    (v, v)
                } else {
                    let (mut l0, mut l1, mut l2, mut l3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                    let (mut r0, mut r1, mut r2, mut r3) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                    for g in 0..quads {
                        let b = g * 4;
                        let v0 = fast_sin_unit(self.phases[b]);
                        let v1 = fast_sin_unit(self.phases[b + 1]);
                        let v2 = fast_sin_unit(self.phases[b + 2]);
                        let v3 = fast_sin_unit(self.phases[b + 3]);
                        l0 += v0 * self.amp_l[b];
                        l1 += v1 * self.amp_l[b + 1];
                        l2 += v2 * self.amp_l[b + 2];
                        l3 += v3 * self.amp_l[b + 3];
                        r0 += v0 * self.amp_r[b];
                        r1 += v1 * self.amp_r[b + 1];
                        r2 += v2 * self.amp_r[b + 2];
                        r3 += v3 * self.amp_r[b + 3];
                        for k in 0..4 {
                            self.amp_l[b + k] += self.step_l[b + k];
                            self.amp_r[b + k] += self.step_r[b + k];
                            let np = self.phases[b + k] + self.inc[b + k] * glide;
                            self.phases[b + k] = if np >= 1.0 { np - 1.0 } else { np };
                        }
                    }
                    let mut sum_l = (l0 + l1) + (l2 + l3);
                    let mut sum_r = (r0 + r1) + (r2 + r3);
                    for h in (quads * 4)..active {
                        let p = self.phases[h];
                        let s = fast_sin_unit(p);
                        sum_l += s * self.amp_l[h];
                        sum_r += s * self.amp_r[h];
                        self.amp_l[h] += self.step_l[h];
                        self.amp_r[h] += self.step_r[h];
                        let next_p = p + self.inc[h] * glide;
                        self.phases[h] = if next_p >= 1.0 { next_p - 1.0 } else { next_p };
                    }
                    (sum_l * env, sum_r * env)
                };
                if self.declick_left > 0 {
                    let fade = self.declick_left as f32 * inv_declick;
                    vl = self.carry_l * fade + vl * (1.0 - fade);
                    vr = self.carry_r * fade + vr * (1.0 - fade);
                    self.declick_left -= 1;
                }
                self.last_l = vl;
                self.last_r = vr;
                out_l[offset + i] += vl;
                out_r[offset + i] += vr;
                let next_lfo = self.lfo_phase + ctx.lfo_inc;
                self.lfo_phase = if next_lfo >= 1.0 {
                    next_lfo - 1.0
                } else {
                    next_lfo
                };
            }
            if mono {
                self.amp_r[..active].copy_from_slice(&self.amp_l[..active]);
            }
            self.elapsed += n;
            self.tick.advance(n);
            self.note_glide.advance(n);
            offset += n;
        }
    }
}

impl Default for AdditiveVoice {
    fn default() -> Self {
        Self::new(48_000.0)
    }
}
