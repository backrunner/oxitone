//! Parameter and voice-management control logic for `NoiseSynthInstance`.

use oxitone_graph::abi::NoteEventKind;

use super::instance::{NoiseSynthInstance, MAX_HELD};
use super::params as p;

impl NoiseSynthInstance {
    pub(super) fn handle_note_event(&mut self, kind: NoteEventKind, pitch: u8, velocity: f32) {
        match kind {
            NoteEventKind::NoteOn => self.note_on(pitch, velocity),
            NoteEventKind::NoteOff => self.note_off(pitch),
        }
    }

    pub(super) fn set_parameter(&mut self, index: usize, value: f64) {
        self.values[index] = value;
        for i in 0..self.pool.capacity() {
            if self.pool.slot(i).is_active() {
                self.pool.slot_mut(i).voice.invalidate_control();
            }
        }
        match index {
            p::LEVEL => self.level.set_target(value as f32),
            p::PAN => self.pan.set_target(value as f32),
            p::DENSITY => self.density.set_target(value as f32),
            p::WIDTH => self.width.set_target(value as f32),
            p::FILTER_CUTOFF => self.filter_cutoff.set_target(value as f32),
            p::LOW_CUT => self.low_cut.set_target(value as f32),
            p::FILTER_RESONANCE => self.filter_resonance.set_target(value as f32),
            p::VELOCITY_SENSITIVITY => {
                let sens = value as f32;
                for i in 0..self.pool.capacity() {
                    if self.pool.slot(i).is_active() {
                        let v = &mut self.pool.slot_mut(i).voice;
                        v.velocity_gain = (1.0 - sens) + sens * v.raw_velocity.clamp(0.0, 1.0);
                    }
                }
            }
            p::AMP_ATTACK | p::AMP_DECAY | p::AMP_SUSTAIN | p::AMP_RELEASE => {
                for i in 0..self.pool.capacity() {
                    if self.pool.slot(i).is_active() {
                        self.pool.slot_mut(i).voice.amp.set_params(
                            self.values[p::AMP_ATTACK],
                            self.values[p::AMP_DECAY],
                            self.values[p::AMP_SUSTAIN] as f32,
                            self.values[p::AMP_RELEASE],
                        );
                    }
                }
            }
            p::FILTER_ENV_ATTACK
            | p::FILTER_ENV_DECAY
            | p::FILTER_ENV_SUSTAIN
            | p::FILTER_ENV_RELEASE => {
                for i in 0..self.pool.capacity() {
                    if self.pool.slot(i).is_active() {
                        self.pool.slot_mut(i).voice.filter_env.set_params(
                            self.values[p::FILTER_ENV_ATTACK],
                            self.values[p::FILTER_ENV_DECAY],
                            self.values[p::FILTER_ENV_SUSTAIN] as f32,
                            self.values[p::FILTER_ENV_RELEASE],
                        );
                    }
                }
            }
            _ => {}
        }
    }

    fn velocity_gain(&self, velocity: f32) -> f32 {
        let sens = self.values[p::VELOCITY_SENSITIVITY] as f32;
        let vel = if velocity.is_finite() {
            velocity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        (1.0 - sens) + sens * vel
    }

    fn start_voice(&mut self, slot: usize, pitch: u8, velocity: f32, from_glide: bool) {
        let target = f64::from(pitch);
        let vel = if velocity.is_finite() {
            velocity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let vel_gain = self.velocity_gain(vel);
        let seed = self.values[p::SEED].round().clamp(0.0, 9999.0) as u32;
        self.trigger_counter = self.trigger_counter.wrapping_add(1);
        let salt = (slot as u32) ^ self.trigger_counter.wrapping_mul(0x9E37_79B9);
        let lfo_phase = self.values[p::LFO_PHASE];

        let v = &mut self.pool.slot_mut(slot).voice;
        v.motion = super::motion::Motion::new(seed ^ salt);
        if !from_glide {
            v.begin_steal_declick();
            v.reset_playback_state(seed, salt, lfo_phase);
        } else {
            v.lfo_phase = lfo_phase.rem_euclid(1.0);
        }
        if !from_glide || self.values[p::GLIDE] <= 0.0 {
            v.pitch_semis = target;
            v.glide_step = 0.0;
        } else {
            v.glide_step =
                (target - v.pitch_semis) / (self.values[p::GLIDE] * self.sample_rate).max(1.0);
        }
        v.pitch_target = target;
        v.note = pitch;
        v.raw_velocity = vel;
        v.velocity_gain = vel_gain;
        v.amp.set_params(
            self.values[p::AMP_ATTACK],
            self.values[p::AMP_DECAY],
            self.values[p::AMP_SUSTAIN] as f32,
            self.values[p::AMP_RELEASE],
        );
        v.filter_env.set_params(
            self.values[p::FILTER_ENV_ATTACK],
            self.values[p::FILTER_ENV_DECAY],
            self.values[p::FILTER_ENV_SUSTAIN] as f32,
            self.values[p::FILTER_ENV_RELEASE],
        );
        v.amp.note_on();
        v.filter_env.note_on();
        v.invalidate_control();
    }

    fn note_on(&mut self, pitch: u8, velocity: f32) {
        match self.values[p::VOICE_MODE] as usize {
            p::MODE_MONO | p::MODE_LEGATO => {
                let legato =
                    self.values[p::VOICE_MODE] as usize == p::MODE_LEGATO && self.held_count > 0;
                if self.held_count < MAX_HELD {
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
                if legato {
                    self.glide_mono_pitch(slot, pitch, Some(velocity));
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

    fn glide_mono_pitch(&mut self, slot: usize, pitch: u8, velocity: Option<f32>) {
        let glide = self.values[p::GLIDE];
        let sr = self.sample_rate;
        let vel_gain = velocity.map(|vel| (vel, self.velocity_gain(vel)));
        let v = &mut self.pool.slot_mut(slot).voice;
        let target = f64::from(pitch);
        v.glide_step = if glide > 0.0 {
            (target - v.pitch_semis) / (glide * sr).max(1.0)
        } else {
            v.pitch_semis = target;
            0.0
        };
        v.pitch_target = target;
        v.note = pitch;
        v.invalidate_control();
        if let Some((raw, gain)) = vel_gain {
            v.raw_velocity = raw;
            v.velocity_gain = gain;
        }
    }

    fn note_off(&mut self, pitch: u8) {
        match self.values[p::VOICE_MODE] as usize {
            p::MODE_MONO | p::MODE_LEGATO => {
                if let Some(pos) = self.held[..self.held_count]
                    .iter()
                    .position(|&n| n == pitch)
                {
                    self.held.copy_within(pos + 1..self.held_count, pos);
                    self.held_count -= 1;
                }
                let Some(slot) = self.mono_slot.filter(|&s| self.pool.slot(s).is_active()) else {
                    return;
                };
                if self.pool.slot(slot).voice.note != pitch {
                    return;
                }
                if self.held_count > 0 {
                    let prev = self.held[self.held_count - 1];
                    if self.values[p::VOICE_MODE] as usize == p::MODE_MONO {
                        let vel = self.pool.slot(slot).voice.raw_velocity;
                        self.start_voice(slot, prev, vel, true);
                    } else {
                        self.glide_mono_pitch(slot, prev, None);
                    }
                } else {
                    let v = &mut self.pool.slot_mut(slot).voice;
                    v.amp.note_off();
                    v.filter_env.note_off();
                }
            }
            _ => {
                for i in 0..self.pool.capacity() {
                    if !self.pool.slot(i).is_active() {
                        continue;
                    }
                    let v = &mut self.pool.slot_mut(i).voice;
                    if v.note == pitch && v.amp.is_active() {
                        v.amp.note_off();
                        v.filter_env.note_off();
                    }
                }
            }
        }
    }
}
