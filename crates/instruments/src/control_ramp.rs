//! Straight lines between control ticks. Envelopes, LFOs and glides are evaluated every few
//! samples; holding each result until the next one would step the pitch and filter, which is
//! audible as sidebands. Each tick instead evaluates its own end and moves there.

/// Progress through the current control tick, counted in samples so that output does not
/// depend on how the host splits blocks.
#[derive(Clone, Copy)]
pub(crate) struct Tick {
    length: usize,
    remaining: usize,
    interrupted: bool,
}

impl Tick {
    pub const fn new() -> Self {
        Self {
            length: 1,
            remaining: 0,
            interrupted: false,
        }
    }

    /// A new tick must begin before the next sample.
    pub fn due(&self) -> bool {
        self.remaining == 0 || self.interrupted
    }

    /// End the tick here: a parameter changed and its target no longer applies.
    pub fn interrupt(&mut self) {
        self.interrupted = true;
    }

    pub fn begin(&mut self, length: usize) {
        *self = Self {
            length,
            remaining: length,
            interrupted: false,
        };
    }

    pub fn advance(&mut self, samples: usize) {
        self.remaining -= samples;
    }

    pub fn remaining(&self) -> usize {
        self.remaining
    }

    /// Share of the tick still to go: one at its first sample, zero once it has ended.
    pub fn left(&self) -> f64 {
        self.left_at(self.remaining as f64)
    }

    /// The same for a render loop that counts `remaining` down itself.
    #[inline(always)]
    pub fn left_at(&self, remaining: f64) -> f64 {
        remaining / self.length as f64
    }
}

/// One control moving linearly across a tick.
#[derive(Clone, Copy)]
pub(crate) struct Ramp {
    from: f64,
    to: f64,
}

impl Ramp {
    pub const fn fixed(value: f64) -> Self {
        Self {
            from: value,
            to: value,
        }
    }

    /// Value with the share `left` of the tick to go.
    #[inline(always)]
    pub fn at(self, left: f64) -> f64 {
        self.to + (self.from - self.to) * left
    }

    /// Head for `to` from wherever the ramp stands.
    pub fn aim(&mut self, left: f64, to: f64) {
        *self = Self {
            from: self.at(left),
            to,
        };
    }

    pub fn end(self) -> f64 {
        self.to
    }

    pub fn highest(self) -> f64 {
        self.from.max(self.to)
    }

    /// The ramp relative to its end, for scaling many phase increments at once.
    pub fn relative(self, tick: &Tick) -> Relative {
        Relative {
            slope: if self.from == self.to {
                0.
            } else {
                (self.from / self.to - 1.) / tick.length as f64
            },
        }
    }
}

/// A ramp as a ratio to its final value. A ramp that does not move is exactly one.
#[derive(Clone, Copy)]
pub(crate) struct Relative {
    slope: f64,
}

impl Relative {
    pub const STILL: Self = Self { slope: 0. };

    /// Ratio with `remaining` samples of the tick to go.
    #[inline(always)]
    pub fn at(self, remaining: f64) -> f64 {
        1. + self.slope * remaining
    }

    /// Sum of [`Self::at`] over the next `samples` samples.
    pub fn travel(self, remaining: usize, samples: usize) -> f64 {
        let (remaining, samples) = (remaining as f64, samples as f64);
        samples + self.slope * samples * (remaining - 0.5 * (samples - 1.))
    }
}

#[cfg(test)]
#[path = "../tests/unit/control_ramp.rs"]
mod tests;
