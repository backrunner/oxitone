use oxitone_samples::PreparedSample;

use super::instance::SamplerInstance;
use super::params as p;
use crate::sample_voice::{VoiceStart, MAX_RATE, MIN_RATE};

impl SamplerInstance {
    pub(super) fn adsr_params(&self) -> (f64, f64, f32, f64) {
        (
            self.values[p::AMP_ATTACK],
            self.values[p::AMP_DECAY],
            self.values[p::AMP_SUSTAIN] as f32,
            self.values[p::AMP_RELEASE],
        )
    }

    fn start_frame(&self, sample: &PreparedSample) -> u64 {
        let frame = (self.values[p::START_SECONDS] * self.sample_rate).round() as u64;
        frame.min(sample.frames().saturating_sub(1))
    }

    pub(super) fn note_on(&mut self, pitch: u8, velocity: f32) {
        let (sample, root, region_gain, region_index) = if let Some(bank) = &self.bank {
            let Some(index) = bank.select(pitch, velocity) else {
                return;
            };
            let region = &bank.regions[index];
            (
                region.sample.as_ref(),
                region.root - self.values[crate::multisampler::TRANSPOSE],
                region.gain,
                index,
            )
        } else {
            let Some(sample) = self.sample.as_deref() else {
                return;
            };
            (sample, self.values[p::ROOT_KEY], 1., 0)
        };
        let semitones = f64::from(pitch) - root;
        let rate = 2f64.powf(semitones / 12.0).clamp(MIN_RATE, MAX_RATE);
        let sensitivity = self.values[p::VELOCITY_SENSITIVITY];
        let gain = (region_gain * ((1.0 - sensitivity) + sensitivity * f64::from(velocity))) as f32;
        let base = self.start_frame(sample);
        let stream_len = sample.frames() - base;
        let loop_region = if self.values[p::LOOP_MODE] as usize == p::LOOP_FORWARD {
            sample.loop_points.and_then(|lp| {
                let (s, e) = (lp.start_frame, lp.end_frame.min(sample.frames()));
                (s >= base && s < e).then_some((s - base, e - base))
            })
        } else {
            debug_assert_eq!(self.values[p::LOOP_MODE] as usize, p::LOOP_OFF);
            None
        };
        let slot = self.pool.allocate(gain);
        self.voice_regions[slot] = region_index;
        let adsr = self.adsr_params();
        self.pool.voice_mut(slot).start(VoiceStart {
            note: pitch,
            rate,
            base,
            stream_len,
            loop_region,
            reverse: false,
            gain,
            pan: 0.0,
            adsr,
        });
    }

    pub(super) fn note_off(&mut self, pitch: u8) {
        for i in 0..self.pool.len() {
            if self.pool.voice(i).active && self.pool.voice(i).note == pitch {
                self.pool.voice_mut(i).amp.note_off();
            }
        }
    }
}
