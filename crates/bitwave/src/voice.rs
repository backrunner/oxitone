use std::f64::consts::TAU;

use oxitone_plugin::NoteEvent;

use crate::controls::Controls;
use crate::oscillators::{Noise, Phase};
use crate::FACTOR;

#[cfg(test)]
#[path = "../tests/unit/voice.rs"]
mod tests;

const DUTIES: [f64; 4] = [0.125, 0.25, 0.5, 0.75];
const CHORDS: [&[f64]; 6] = [
    &[0.0],
    &[0.0, 12.0],
    &[0.0, 4.0, 7.0],
    &[0.0, 3.0, 7.0],
    &[0.0, 5.0, 7.0],
    &[0.0, 7.0, 12.0, 19.0],
];

#[derive(Clone, Copy)]
pub(crate) struct Voice {
    pub pitch: u8,
    pub token: u64,
    age: u64,
    pub last: [f64; 4],
    pub releasing: bool,
    velocity: f64,
    envelope: Envelope,
    root: f64,
    step: f64,
    pulse_a: Phase,
    pulse_b: Phase,
    triangle: Phase,
    noise: Noise,
    vibrato_phase: f64,
    arp_phase: f64,
    next_update: u64,
    update_count: u64,
    steal: [f64; 4],
    fade_frames: u32,
}

impl Voice {
    pub fn new(note: &NoteEvent, params: &Controls, rate: f64, steal: Option<[f64; 4]>) -> Self {
        Self {
            pitch: note.pitch,
            token: note.event_token,
            age: 0,
            last: steal.unwrap_or_default(),
            releasing: false,
            velocity: if note.velocity.is_finite() {
                f64::from(note.velocity).clamp(0.0, 1.0)
            } else {
                0.0
            },
            envelope: Envelope::new(params, rate),
            root: 440.0 * 2.0_f64.powf((f64::from(note.pitch) - 69.0) / 12.0) / rate,
            step: 0.0,
            pulse_a: Phase::default(),
            pulse_b: Phase::default(),
            triangle: Phase::default(),
            noise: Noise::default(),
            vibrato_phase: 0.0,
            arp_phase: 0.0,
            next_update: 0,
            update_count: 0,
            steal: steal.unwrap_or_default(),
            fade_frames: if steal.is_some() {
                (rate * 0.001).round() as u32
            } else {
                0
            },
        }
    }

    pub fn release(&mut self) {
        self.releasing = true;
        self.envelope.release_level = self.envelope.held(self.age);
    }

    pub fn tail(&self) -> u64 {
        self.envelope.remaining
    }

    fn pitch_step(&mut self, params: &Controls, time: f64, rate: f64) {
        let update = self.age >= self.next_update;
        if update {
            self.update_count += 1;
            self.next_update = (self.update_count as f64 * rate / (60 * FACTOR) as f64).round()
                as u64
                * FACTOR as u64;
        }
        if params.clock == 0.0 || update {
            let chord = CHORDS[params.arp as usize];
            let arp = chord[(self.arp_phase / rate) as usize % chord.len()];
            let sweep = params.sweep * (1.0 - time / params.sweep_time).max(0.0).powi(2);
            let depth = params.vibrato * ((time - 0.055) / 0.075).clamp(0.0, 1.0);
            let vibrato = if depth > 0.0 {
                depth * (self.vibrato_phase * TAU).sin()
            } else {
                0.0
            };
            let offset = arp + sweep + vibrato;
            self.step = if offset == 0.0 {
                self.root
            } else {
                self.root * 2.0_f64.powf(offset / 12.0)
            };
        }
        self.vibrato_phase =
            (self.vibrato_phase + params.vibrato_rate * FACTOR as f64 / rate).fract();
        // Keep integer-Hz rates exact at frame boundaries, including the 60 Hz clock.
        // Twelve steps is a common period for 2-, 3- and 4-step chords.
        self.arp_phase += params.arp_rate * FACTOR as f64;
        if self.arp_phase >= 12.0 * rate {
            self.arp_phase -= 12.0 * rate;
        }
    }

    pub fn finished(&self) -> bool {
        self.envelope.remaining == 0 || (!self.releasing && self.envelope.finished(self.age))
    }

    pub fn tick(&mut self, params: &Controls, rate: f64, ratio_b: f64) -> [f64; 4] {
        let amp = if self.releasing {
            self.envelope.released()
        } else {
            self.envelope.held(self.age)
        };
        let time = self.age as f64 / rate;
        // Update musical pitch on host sample boundaries. Phase, the envelope,
        // noise, saturation and the DAC still run in the oversampled band.
        if self.age.is_multiple_of(FACTOR as u64) {
            self.pitch_step(params, time, rate);
        }
        let noise_fade = if params.noise_decay == 0.0 {
            1.0
        } else {
            (1.0 - time / params.noise_decay).max(0.0).powi(2)
        };
        let mut signals = [
            self.pulse_a
                .pulse(self.step, DUTIES[params.duty_a as usize]),
            self.pulse_b
                .pulse(self.step * ratio_b, DUTIES[params.duty_b as usize]),
            self.triangle
                .triangle(self.step * [0.5, 1.0, 2.0][params.octave as usize]),
            self.noise.tick(
                params.noise_hz / rate,
                params.noise_mode != 0.0,
                120.0 / rate,
            ) * noise_fade,
        ];
        let carry = if self.age < u64::from(self.fade_frames) {
            1.0 - self.age as f64 / f64::from(self.fade_frames)
        } else {
            0.0
        };
        for (sample, old) in signals.iter_mut().zip(self.steal) {
            *sample = *sample * amp * self.velocity * (1.0 - carry) + old * carry;
        }
        self.last = signals;
        self.age += 1;
        signals
    }
}

#[derive(Clone, Copy)]
struct Envelope {
    attack: u64,
    decay: u64,
    sustain: f64,
    release: u64,
    remaining: u64,
    release_level: f64,
}

impl Envelope {
    fn new(params: &Controls, rate: f64) -> Self {
        let frames = |seconds: f64| (seconds * rate).round() as u64;
        let release = frames(params.release).max(1);
        Self {
            attack: frames(params.attack),
            decay: frames(params.decay).max(1),
            sustain: params.sustain,
            release,
            remaining: release,
            release_level: 0.0,
        }
    }

    fn finished(&self, age: u64) -> bool {
        self.sustain == 0.0 && age >= self.attack + self.decay
    }

    fn held(&self, age: u64) -> f64 {
        if age < self.attack {
            return age as f64 / self.attack as f64;
        }
        let decay = (age - self.attack) as f64 / self.decay as f64;
        self.sustain + (1.0 - self.sustain) * (1.0 - decay).max(0.0).powi(2)
    }

    fn released(&mut self) -> f64 {
        let value = self.release_level * (self.remaining as f64 / self.release as f64).powi(2);
        self.remaining -= 1;
        value
    }
}
