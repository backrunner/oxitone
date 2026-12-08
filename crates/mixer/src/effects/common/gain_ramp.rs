//! Lookahead gain shaping shared by the limiter and the maximizer.
//!
//! A limiter knows the gain a peak needs one lookahead before that peak reaches the output.
//! Applying it at once is a step in the gain, and a step multiplies every frequency in the
//! programme by a click. `GainRamp` spreads the change over the lookahead instead: two moving
//! averages in series turn each step into an S-shaped ramp that arrives exactly when the peak does.
//!
//! The averages run on integers, so the running sums never drift and the result never rounds
//! above the true mean. Storage is allocated only at prepare.

/// Fixed-point one: gains are stored as `gain * 2^30`, rounded down.
const ONE: u64 = 1 << 30;

struct MovingAverage {
    values: Vec<u32>,
    position: usize,
    sum: u64,
}

impl MovingAverage {
    fn new(length: usize) -> Self {
        let length = length.max(1);
        Self {
            values: vec![ONE as u32; length],
            position: 0,
            sum: ONE * length as u64,
        }
    }
    #[inline]
    fn next(&mut self, value: u32) -> u32 {
        self.sum = self.sum + value as u64 - self.values[self.position] as u64;
        self.values[self.position] = value;
        self.position = if self.position + 1 == self.values.len() {
            0
        } else {
            self.position + 1
        };
        (self.sum / self.values.len() as u64) as u32
    }
    fn reset(&mut self) {
        self.values.fill(ONE as u32);
        self.position = 0;
        self.sum = ONE * self.values.len() as u64;
    }
}

/// Smooths a gain curve over `lookahead` samples without ever exceeding it at the delayed output.
///
/// Feed it the gain required by a peak window that covers the newest `lookahead + 1` samples, and
/// apply the result to the signal delayed by `lookahead` samples. The two averages together span
/// `lookahead + 1` inputs, each of which is already low enough for the sample leaving the delay.
pub(crate) struct GainRamp {
    first: MovingAverage,
    second: MovingAverage,
}

impl GainRamp {
    pub fn new(lookahead: usize) -> Self {
        let first = lookahead / 2 + 1;
        Self {
            first: MovingAverage::new(first),
            second: MovingAverage::new(lookahead + 2 - first),
        }
    }
    /// `gain` is clamped to 0..=1.
    #[inline]
    pub fn next(&mut self, gain: f32) -> f32 {
        let fixed = if gain >= 1.0 {
            ONE as u32
        } else if gain > 0.0 {
            (gain as f64 * ONE as f64) as u32
        } else {
            0
        };
        let smoothed = self.second.next(self.first.next(fixed));
        (smoothed as f64 / ONE as f64) as f32
    }
    pub fn reset(&mut self) {
        self.first.reset();
        self.second.reset();
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/effects/common/gain_ramp.rs"]
mod tests;
