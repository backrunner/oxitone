//! A voice's pitch in MIDI semitones on its way to the note it plays.

#[derive(Clone, Copy)]
pub(crate) struct Glide {
    pitch: f64,
    target: f64,
    /// Semitones per sample; zero when not gliding.
    step: f64,
}

impl Glide {
    pub const fn new(pitch: f64) -> Self {
        Self {
            pitch,
            target: pitch,
            step: 0.,
        }
    }

    /// Head for `note` over `samples`, or jump there when that is zero. Returns whether it jumped.
    pub fn move_to(&mut self, note: u8, samples: f64) -> bool {
        let target = f64::from(note);
        if samples > 0. {
            self.step = (target - self.pitch) / samples.max(1.);
            self.target = target;
            return false;
        }
        *self = Self::new(target);
        true
    }

    pub fn pitch(&self) -> f64 {
        self.pitch
    }

    pub fn pitch_after(&self, samples: f64) -> f64 {
        if self.step == 0. || self.pitch == self.target {
            return self.pitch;
        }
        let next = self.pitch + self.step * samples;
        let overshot = (self.step > 0.) == (next > self.target);
        if overshot {
            self.target
        } else {
            next
        }
    }

    pub fn advance(&mut self, samples: usize) {
        self.pitch = self.pitch_after(samples as f64);
    }
}

#[cfg(test)]
#[path = "../tests/unit/glide.rs"]
mod tests;
