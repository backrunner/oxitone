//! WavetableSynth voice: dual mip-mapped wavetable oscillators with unison,
//! stereo state-variable filter, amp ADSR, and optional filter envelope. All state is
//! preallocated; `render` is RT-safe and allocation-free.

use super::motion::{Motion, MotionState};
use crate::voice_filter::VoiceFilter;
use oxitone_dsp::biquad::BiquadKind;
#[path = "voice_oscillator.rs"]
mod oscillator;
#[path = "voice_render.rs"]
mod render;
use oxitone_dsp::envelope::Adsr;
use oxitone_dsp::gain_pan::equal_power_gains;
use oxitone_dsp::oscillator::{Wavetable, WavetableReader};
use oxitone_dsp::unison::{plan_unison, MAX_UNISON};

/// Coefficients sample the smoothed controls and envelope once per voice tick.
pub const FILTER_CHUNK: usize = 32;

/// One oscillator's unison stack: readers plus the precomputed mix plan.
pub struct OscState {
    pub readers: [WavetableReader; MAX_UNISON],
    /// Per-unison frequency ratios, with the osc pitch offset folded in.
    pub ratios: [f64; MAX_UNISON],
    pub gain_l: [f32; MAX_UNISON],
    pub gain_r: [f32; MAX_UNISON],
    pub count: usize,
}

impl OscState {
    fn new() -> Self {
        Self {
            readers: core::array::from_fn(|_| WavetableReader::new()),
            ratios: [1.0; MAX_UNISON],
            gain_l: [0.0; MAX_UNISON],
            gain_r: [0.0; MAX_UNISON],
            count: 1,
        }
    }

    pub fn start_phases(&mut self, phase: f64, spread: f64) {
        for (u, reader) in self.readers.iter_mut().enumerate() {
            reader.set_phase(phase + spread * u as f64 / self.count.max(1) as f64);
        }
    }

    /// Rebuild the unison plan and re-select mip levels. Control rate
    /// (note-on or parameter change), never per sample.
    pub fn configure(
        &mut self,
        table: &Wavetable,
        base_freq: f64,
        pitch_semis: f64,
        unison: usize,
        detune_cents: f64,
        spread: f32,
    ) {
        let plan = plan_unison(unison, detune_cents, spread);
        let pitch_ratio = 2f64.powf(pitch_semis / 12.0);
        self.count = plan.count;
        for u in 0..plan.count {
            let ratio = plan.ratios[u] * pitch_ratio;
            self.ratios[u] = ratio;
            let (gl, gr) = equal_power_gains(plan.pans[u]);
            self.gain_l[u] = gl * plan.gains[u];
            self.gain_r[u] = gr * plan.gains[u];
            self.readers[u].prepare(table, base_freq * ratio);
        }
    }
}

/// Per-render shared inputs (tables, chunk envelopes) so `Voice::render`
/// stays a small argument list.
pub struct VoiceContext<'a> {
    pub table_a: &'a Wavetable,
    pub table_b: &'a Wavetable,
    pub morph_a: &'a Wavetable,
    pub morph_b: &'a Wavetable,
    pub motion: Motion,
    pub advanced: super::advanced::Advanced,
    pub tables: &'a [Wavetable],
    pub sub_wave: usize,
    /// Per-sample osc-B mix (0 = A only), filled once per segment.
    pub mix: &'a [f32],
    /// Per-frame smoothed cutoff Hz / resonance (0..1).
    pub cutoff_curve: &'a [f32],
    pub resonance_curve: &'a [f32],
    pub filter_kind: BiquadKind,
    /// Filter envelope depth in semitones; 0 disables the filter envelope.
    pub fenv_amount_semis: f64,
    pub sample_rate: f64,
}

pub struct Voice {
    pub osc_a: OscState,
    pub osc_b: OscState,
    pub amp: Adsr,
    pub fenv: Adsr,
    pub mod_env: Adsr,
    pub lfo2_phase: f64,
    pub note_random: f32,
    pub sub_reader: WavetableReader,
    pub modulation: [f32; 11],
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
}

impl Voice {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            osc_a: OscState::new(),
            osc_b: OscState::new(),
            amp: Adsr::new(sample_rate),
            fenv: Adsr::new(sample_rate),
            mod_env: Adsr::new(sample_rate),
            lfo2_phase: 0.,
            note_random: 0.,
            sub_reader: WavetableReader::new(),
            modulation: [0.; 11],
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
        }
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
        self.sub_reader.set_phase(0.);
        self.lfo2_phase = 0.;
        self.modulation = [0.; 11];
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
