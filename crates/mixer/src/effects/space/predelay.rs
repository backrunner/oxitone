//! Two stationary stereo taps avoid a pitch dive or dropped waveform
//! when the reverb predelay changes. Finish a fade before retargeting.
pub(super) struct Predelay {
    ring: Vec<[f32; 2]>,
    pos: usize,
    from: usize,
    to: usize,
    step: usize,
    length: usize,
    first: bool,
}

impl Predelay {
    pub fn new(rate: f64) -> Self {
        Self {
            ring: vec![[0.; 2]; (rate * 0.1).ceil() as usize + 1],
            pos: 0,
            from: 0,
            to: 0,
            step: 0,
            length: (rate * 0.012).round().max(1.) as usize,
            first: true,
        }
    }

    fn tap(&self, frames: usize) -> [f32; 2] {
        let read = if self.pos >= frames {
            self.pos - frames
        } else {
            self.pos + self.ring.len() - frames
        };
        self.ring[read]
    }

    pub fn next(&mut self, x: [f32; 2], frames: usize) -> [f32; 2] {
        self.ring[self.pos] = x;
        if self.first {
            self.from = frames;
            self.to = frames;
            self.first = false;
        } else if self.from == self.to && frames != self.to {
            self.to = frames;
            self.step = 0;
        }
        let mut y = self.tap(self.from);
        if self.from != self.to {
            let b = self.tap(self.to);
            self.step += 1;
            let t = self.step as f64 / self.length as f64;
            let mix = t * t * (3. - 2. * t);
            for ch in 0..2 {
                y[ch] = oxitone_dsp::gain_pan::mix_dry_wet(y[ch], b[ch], mix);
            }
            if self.step == self.length {
                self.from = self.to;
            }
        }
        self.pos += 1;
        if self.pos == self.ring.len() {
            self.pos = 0;
        }
        y
    }

    pub fn longest_tap(&self) -> usize {
        self.from.max(self.to)
    }

    pub fn reset(&mut self) {
        self.ring.fill([0.; 2]);
        self.pos = 0;
        self.first = true;
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/effects/space/predelay.rs"]
mod tests;
