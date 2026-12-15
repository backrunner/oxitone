//! WavetableSynth control logic: runtime parameter application and
//! poly/mono/legato note handling with glide (02-domain-spec.md §内置
//! WavetableSynth). All methods run inside `process` and are RT-safe.

use super::{WavetableSynthInstance, MAX_HELD};
use crate::wavetable::{modulation::matrix as a, params as p};

impl WavetableSynthInstance {
    pub(super) fn set_parameter(&mut self, index: usize, value: f64) {
        self.values[index] = value;
        for i in 0..self.pool.capacity() {
            if self.pool.slot(i).is_active() {
                let voice = &mut self.pool.slot_mut(i).voice;
                voice.invalidate_control();
                if (a::ENV..a::MACROS).contains(&index) {
                    voice.configure_envelopes(&self.values);
                }
            }
        }
        match index {
            p::LEVEL => self.level.set_target(value as f32),
            p::PAN => self.pan.set_target(value as f32),
            p::OSC_MIX => self.mix.set_target(value as f32),
            p::FILTER_CUTOFF => self.cutoff.set_target(value as f32),
            p::FILTER_RESONANCE => self.resonance.set_target(value as f32),
            p::AMP_ATTACK | p::AMP_DECAY | p::AMP_SUSTAIN | p::AMP_RELEASE => {
                for i in 0..self.pool.capacity() {
                    if !self.pool.slot(i).is_active() {
                        continue;
                    }
                    self.pool.slot_mut(i).voice.amp.set_params(
                        self.values[p::AMP_ATTACK],
                        self.values[p::AMP_DECAY],
                        self.values[p::AMP_SUSTAIN] as f32,
                        self.values[p::AMP_RELEASE],
                    );
                }
            }
            p::FILTER_ENV_ATTACK
            | p::FILTER_ENV_DECAY
            | p::FILTER_ENV_SUSTAIN
            | p::FILTER_ENV_RELEASE => {
                for i in 0..self.pool.capacity() {
                    if !self.pool.slot(i).is_active() {
                        continue;
                    }
                    self.pool.slot_mut(i).voice.fenv.set_params(
                        self.values[p::FILTER_ENV_ATTACK],
                        self.values[p::FILTER_ENV_DECAY],
                        self.values[p::FILTER_ENV_SUSTAIN] as f32,
                        self.values[p::FILTER_ENV_RELEASE],
                    );
                }
            }
            a::OSC_C..a::FILTER2
            | p::OSC_A_WAVETABLE
            | a::OCTAVE_A
            | a::OCTAVE_B
            | p::OSC_A_PITCH
            | p::OSC_A_UNISON
            | p::OSC_A_DETUNE
            | p::OSC_A_SPREAD
            | p::OSC_B_WAVETABLE
            | p::OSC_B_PITCH
            | p::OSC_B_UNISON
            | p::OSC_B_DETUNE
            | p::OSC_B_SPREAD => {
                for i in 0..self.pool.capacity() {
                    if !self.pool.slot(i).is_active() {
                        continue;
                    }
                    let voice = &mut self.pool.slot_mut(i).voice;
                    voice.configure_c(&self.values, &self.tables);
                    voice.osc_a.configure(
                        &self.tables[self.values[p::OSC_A_WAVETABLE] as usize],
                        voice.base_freq,
                        self.values[p::OSC_A_PITCH] + self.values[a::OCTAVE_A] * 12.,
                        self.values[p::OSC_A_UNISON] as usize,
                        self.values[p::OSC_A_DETUNE],
                        self.values[p::OSC_A_SPREAD] as f32,
                    );
                    voice.osc_b.configure(
                        &self.tables[self.values[p::OSC_B_WAVETABLE] as usize],
                        voice.base_freq,
                        self.values[p::OSC_B_PITCH] + self.values[a::OCTAVE_B] * 12.,
                        self.values[p::OSC_B_UNISON] as usize,
                        self.values[p::OSC_B_DETUNE],
                        self.values[p::OSC_B_SPREAD] as f32,
                    );
                }
            }
            _ => {}
        }
    }

    pub(super) fn note_on(&mut self, pitch: u8, velocity: f32) {
        match self.values[p::VOICE_MODE] as usize {
            p::MODE_MONO | p::MODE_LEGATO => {
                let legato_continue =
                    self.values[p::VOICE_MODE] as usize == p::MODE_LEGATO && self.held_count > 0;
                if self.held_count < MAX_HELD {
                    self.held_channels[self.held_count] = self.input_channel;
                    self.held[self.held_count] = pitch;
                    self.held_count += 1;
                }
                let (slot, reused) = match self.mono_slot.filter(|&s| self.pool.slot(s).is_active())
                {
                    Some(slot) => (slot, true),
                    None => {
                        let slot = self.pool.allocate(velocity);
                        self.mono_slot = Some(slot);
                        (slot, false)
                    }
                };
                if legato_continue {
                    // Legato: keep envelopes, glide (or snap) to the new pitch.
                    let voice = &mut self.pool.slot_mut(slot).voice;
                    voice.channel = self.input_channel;
                    voice.expression = self.midi.get(self.input_channel);
                    voice.poly_pressure = None;
                    voice.invalidate_control();
                    let target = f64::from(pitch);
                    let glide = self.values[p::GLIDE];
                    if glide > 0.0 {
                        voice.glide_step =
                            (target - voice.pitch_semis) / (glide * self.sample_rate).max(1.0);
                    } else {
                        voice.pitch_semis = target;
                        voice.glide_step = 0.0;
                    }
                    voice.pitch_target = target;
                    voice.note = pitch;
                    voice.set_velocity(velocity);
                    voice.base_freq = 440.0 * 2f64.powf((target - 69.0) / 12.0);
                } else {
                    self.start_voice(slot, pitch, velocity, reused);
                }
            }
            _ => {
                debug_assert_eq!(self.values[p::VOICE_MODE] as usize, p::MODE_POLY);
                let slot = self.pool.allocate(velocity);
                self.start_voice(slot, pitch, velocity, false);
            }
        }
    }

    pub(super) fn note_off(&mut self, pitch: u8) {
        match self.values[p::VOICE_MODE] as usize {
            p::MODE_MONO | p::MODE_LEGATO => {
                if let Some(pos) = self.held[..self.held_count]
                    .iter()
                    .enumerate()
                    .position(|(i, &n)| n == pitch && self.held_channels[i] == self.input_channel)
                {
                    self.held_channels
                        .copy_within(pos + 1..self.held_count, pos);
                    self.held.copy_within(pos + 1..self.held_count, pos);
                    self.held_count -= 1;
                }
                let Some(slot) = self.mono_slot.filter(|&s| self.pool.slot(s).is_active()) else {
                    return;
                };
                if self.pool.slot(slot).voice.note != pitch
                    || self.pool.slot(slot).voice.channel != self.input_channel
                {
                    return;
                }
                if self.held_count > 0 {
                    let prev = self.held[self.held_count - 1];
                    let prev_channel = self.held_channels[self.held_count - 1];
                    let mono = self.values[p::VOICE_MODE] as usize == p::MODE_MONO;
                    let velocity = self.pool.slot(slot).voice.velocity;
                    if mono {
                        let previous = self.input_channel;
                        self.input_channel = prev_channel;
                        self.start_voice(slot, prev, velocity, true);
                        self.input_channel = previous;
                    } else {
                        let voice = &mut self.pool.slot_mut(slot).voice;
                        voice.channel = prev_channel;
                        voice.expression = self.midi.get(prev_channel);
                        voice.poly_pressure = None;
                        voice.invalidate_control();
                        let target = f64::from(prev);
                        let glide = self.values[p::GLIDE];
                        if glide > 0.0 {
                            voice.glide_step =
                                (target - voice.pitch_semis) / (glide * self.sample_rate).max(1.0);
                        } else {
                            voice.pitch_semis = target;
                            voice.glide_step = 0.0;
                        }
                        voice.pitch_target = target;
                        voice.note = prev;
                        voice.base_freq = 440.0 * 2f64.powf((target - 69.0) / 12.0);
                    }
                } else {
                    let voice = &mut self.pool.slot_mut(slot).voice;
                    voice.amp.note_off();
                    voice.fenv.note_off();
                    voice.mod_env.note_off();
                }
            }
            _ => {
                for i in 0..self.pool.capacity() {
                    if !self.pool.slot(i).is_active() {
                        continue;
                    }
                    let voice = &mut self.pool.slot_mut(i).voice;
                    if voice.note == pitch
                        && voice.channel == self.input_channel
                        && voice.amp.is_active()
                    {
                        voice.amp.note_off();
                        voice.fenv.note_off();
                        voice.mod_env.note_off();
                    }
                }
            }
        }
    }
}
