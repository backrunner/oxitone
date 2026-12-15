//! WavetableSynth voice: mip-mapped wavetable oscillators with unison,
//! stereo state-variable filter, amp ADSR, and optional filter envelope. All state is
//! preallocated; `render` is RT-safe and allocation-free.

pub(super) mod filters;
mod oscillator;
mod render;
mod tick;

use super::instance::expression;
use super::modulation::{matrix, Motion, MotionState};
use crate::voice_filter::VoiceFilter;
pub use oscillator::OscState;
use oxitone_dsp::biquad::BiquadKind;
use oxitone_dsp::envelope::Adsr;
use oxitone_dsp::oscillator::{Wavetable, WavetableReader};

/// Coefficients sample the smoothed controls and envelope once per voice tick.
pub const FILTER_CHUNK: usize = 32;

/// Per-render shared inputs (tables, chunk envelopes) so `Voice::render`
/// stays a small argument list.
pub struct VoiceContext<'a> {
    pub config: &'a super::state::Config,
    pub table_a: &'a Wavetable,
    pub table_b: &'a Wavetable,
    pub morph_a: &'a Wavetable,
    pub morph_b: &'a Wavetable,
    pub motion: Motion,
    pub advanced: matrix::Advanced,
    pub tables: &'a [Wavetable],
    pub custom: &'a [Vec<Wavetable>; 3],
    pub sub_wave: usize,
    /// Per-sample osc-B mix (0 = A only), filled once per segment.
    pub mix: &'a [f32],
    /// Per-frame smoothed cutoff Hz / resonance (0..1).
    pub cutoff_curve: &'a [f32],
    pub resonance_curve: &'a [f32],
    pub filter_kind: Option<BiquadKind>,
    /// Filter envelope depth in semitones; 0 disables the filter envelope.
    pub fenv_amount_semis: f64,
    pub sample_rate: f64,
}

pub struct Voice {
    pub channel: u8,
    pub expression: expression::Expression,
    pub poly_pressure: Option<f32>,
    pub osc_a: OscState,
    pub osc_b: OscState,
    pub osc_c: OscState,
    pub amp: Adsr,
    pub fenv: Adsr,
    pub mod_env: Adsr,
    pub lfo2_phase: f64,
    pub note_random: f32,
    pub sub_reader: WavetableReader,
    pub modulation: matrix::Modulation,
    curve_phases: [f64; 2],
    pitches: [f64; 3],
    second: [VoiceFilter; 2],
    filter_l: VoiceFilter,
    filter_r: VoiceFilter,
    pub note: u8,
    pub velocity: f32,
    pub(super) gain: oxitone_dsp::gain_pan::OnePoleSmoother,
    /// Current pitch in MIDI semitones (glide integrates toward the target).
    pub pitch_semis: f64,
    pub pitch_target: f64,
    /// Semitones per sample; 0 when not gliding.
    pub glide_step: f64,
    pub base_freq: f64,
    pub motion: MotionState,
    control_remaining: usize,
    render_freq: f64,
    pub(super) declick_total: u32,
    pub(super) declick_left: u32,
    pub(super) carry_l: f32,
    pub(super) carry_r: f32,
    pub(super) last_l: f32,
    pub(super) last_r: f32,
}

impl Voice {
    pub fn reset_preserving_cursors(&mut self, rate: f64) {
        let mut clean = Self::new(rate);
        std::mem::swap(&mut self.osc_a.cursors, &mut clean.osc_a.cursors);
        std::mem::swap(&mut self.osc_b.cursors, &mut clean.osc_b.cursors);
        std::mem::swap(&mut self.osc_c.cursors, &mut clean.osc_c.cursors);
        *self = clean;
    }
    pub fn new(sample_rate: f64) -> Self {
        Self {
            channel: expression::SCORE,
            expression: Default::default(),
            poly_pressure: None,
            osc_a: OscState::new(),
            osc_b: OscState::new(),
            osc_c: OscState::new(),
            amp: Adsr::new(sample_rate),
            fenv: Adsr::new(sample_rate),
            mod_env: Adsr::new(sample_rate),
            lfo2_phase: 0.,
            note_random: 0.,
            sub_reader: WavetableReader::new(),
            modulation: [0.; matrix::TARGETS],
            curve_phases: [0.; 2],
            pitches: [1.; 3],
            second: [VoiceFilter::new(), VoiceFilter::new()],
            filter_l: VoiceFilter::new(),
            filter_r: VoiceFilter::new(),
            note: 0,
            velocity: 0.0,
            gain: oxitone_dsp::gain_pan::OnePoleSmoother::new(sample_rate, 0.75),
            pitch_semis: 60.0,
            pitch_target: 60.0,
            glide_step: 0.0,
            base_freq: 261.63,
            motion: MotionState::new(),
            control_remaining: 0,
            render_freq: 261.63,
            declick_total: (sample_rate * 0.0015).round().max(8.0) as u32,
            declick_left: 0,
            carry_l: 0.0,
            carry_r: 0.0,
            last_l: 0.0,
            last_r: 0.0,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) {
        self.gain = oxitone_dsp::gain_pan::OnePoleSmoother::new(sample_rate, 0.75);
        self.amp = Adsr::new(sample_rate);
        self.fenv = Adsr::new(sample_rate);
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
        self.fenv.reset();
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

    /// Reset per-note playback state (oscillator phases, filter state).
    /// Called on non-legato voice (re)starts: a fresh note must not inherit
    /// the previous occupant's phase/filter memory — that state evolves
    /// during the release tail's silent render, which ends at segment
    /// (block) granularity and would otherwise make the rendered output
    /// depend on the host's block size (03-audio-runtime-spec.md §Offline
    /// parity). Envelope levels are intentionally kept (click-free
    /// retrigger starts the attack from the current level).
    pub fn reset_playback_state(&mut self) {
        self.control_remaining = 0;
        for reader in &mut self.osc_a.readers {
            reader.set_phase(0.0);
        }
        for reader in &mut self.osc_b.readers {
            reader.set_phase(0.0);
        }
        self.filter_l.reset();
        self.filter_r.reset();
        self.second.iter_mut().for_each(VoiceFilter::reset);
        self.osc_c.start_phases(0., 0.);
        self.sub_reader.set_phase(0.);
        self.lfo2_phase = 0.;
        self.modulation.fill(0.);
    }

    pub fn set_velocity(&mut self, value: f32) {
        self.velocity = value;
        if self.amp.level() > 0. {
            self.gain.set_target(value);
        } else {
            self.gain.snap(value);
        }
    }

    pub fn invalidate_control(&mut self) {
        self.control_remaining = 0;
        // Even at constant pitch, removing FM or warp changes the allowed bandwidth.
        self.render_freq = 0.;
    }

    fn advance_glide(&mut self, frames: f64) {
        if self.glide_step == 0.0 || self.pitch_semis == self.pitch_target {
            return;
        }
        let next = self.pitch_semis + self.glide_step * frames;
        let overshot = (self.glide_step > 0.0) == (next > self.pitch_target);
        self.pitch_semis = if overshot { self.pitch_target } else { next };
    }
}

impl Default for Voice {
    fn default() -> Self {
        Self::new(48_000.0)
    }
}
