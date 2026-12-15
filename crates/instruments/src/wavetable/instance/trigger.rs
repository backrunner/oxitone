//! Prepare the three unison stacks and envelopes on a note trigger.
use super::WavetableSynthInstance;
use crate::wavetable::{modulation::matrix as a, params as p};
impl WavetableSynthInstance {
    pub(super) fn start_voice(&mut self, slot: usize, pitch: u8, velocity: f32, from_glide: bool) {
        self.note_sequence = self.note_sequence.wrapping_add(1);
        let voice = &mut self.pool.slot_mut(slot).voice;
        voice.channel = self.input_channel;
        voice.expression = self.midi.get(self.input_channel);
        voice.poly_pressure = None;
        if !from_glide {
            if voice.amp.is_active() {
                voice.begin_steal_declick();
            }
            voice.reset_playback_state();
        }
        let target = f64::from(pitch);
        if !from_glide || self.values[p::GLIDE] <= 0.0 {
            voice.pitch_semis = target;
            voice.glide_step = 0.0;
        } else {
            let glide_samples = (self.values[p::GLIDE] * self.sample_rate).max(1.0);
            voice.glide_step = (target - voice.pitch_semis) / glide_samples;
        }
        voice.pitch_target = target;
        voice.note = pitch;
        voice.set_velocity(velocity);
        voice.base_freq = 440.0 * 2f64.powf((target - 69.0) / 12.0);
        voice.amp.set_params(
            self.values[p::AMP_ATTACK],
            self.values[p::AMP_DECAY],
            self.values[p::AMP_SUSTAIN] as f32,
            self.values[p::AMP_RELEASE],
        );
        voice.fenv.set_params(
            self.values[p::FILTER_ENV_ATTACK],
            self.values[p::FILTER_ENV_DECAY],
            self.values[p::FILTER_ENV_SUSTAIN] as f32,
            self.values[p::FILTER_ENV_RELEASE],
        );
        voice.configure_envelopes(&self.values);
        voice.amp.note_on();
        voice.fenv.note_on();
        voice.mod_env.note_on();
        voice.lfo2_phase = self.values[a::LFO2 + 2];
        voice.reset_curves();
        for osc in [&mut voice.osc_a, &mut voice.osc_b, &mut voice.osc_c] {
            osc.wide = self.config.performance.wide_unison;
        }
        voice.configure_c(&self.values, &self.tables);
        let mut random = self.note_sequence.wrapping_mul(0x9e3779b9) ^ (pitch as u32);
        random ^= random >> 16;
        random = random.wrapping_mul(0x85ebca6b);
        random ^= random >> 13;
        voice.note_random = (random as f64 / u32::MAX as f64 * 2. - 1.) as f32;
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
        if !from_glide {
            voice.osc_a.seed = random;
            voice.osc_b.seed = random.rotate_left(11);
            voice.osc_c.seed = random.rotate_left(22);
            voice
                .osc_c
                .start_phases(self.values[a::OSC_C + 7], self.values[a::OSC_C + 8]);
            voice.osc_a.start_phases(
                self.values[p::OSC_A_PHASE],
                self.values[p::OSC_A_PHASE_SPREAD],
            );
            voice.osc_b.start_phases(
                self.values[p::OSC_B_PHASE],
                self.values[p::OSC_B_PHASE_SPREAD],
            );
        }
        // A reused mono slot may still carry a nonzero release tail.
        // Its sub must continue in phase just like oscillators A and B.
        let sub_phase = voice.motion.sub_phase;
        voice.motion.reset(pitch, self.values[p::LFO_PHASE]);
        if from_glide {
            voice.motion.sub_phase = sub_phase;
        }
        voice.invalidate_control();
    }
}
