//! Sample-rate one-pole for controls expressed in physical units. A float32
//! accumulator can stall several whole frames short of a long delay target.
#[derive(Clone, Copy)]
pub(crate) struct Glide {
    value: f64,
    target: f64,
    step: f64,
}

impl Glide {
    pub fn new(value: f64, rate: f64, ms: f64) -> Self {
        Self {
            value,
            target: value,
            step: 1. - (-1000. / (rate * ms)).exp(),
        }
    }

    pub fn set(&mut self, target: f64) {
        self.target = target;
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    pub fn target(&self) -> f64 {
        self.target
    }

    pub fn reset(&mut self) {
        self.value = self.target;
    }

    #[inline]
    pub fn moving(&self) -> bool {
        self.value != self.target
    }

    #[inline]
    pub fn next(&mut self) -> f64 {
        let delta = self.target - self.value;
        if delta.abs() <= 1e-9 * self.target.abs().max(1.) {
            self.value = self.target;
        } else {
            self.value += self.step * delta;
        }
        self.value
    }
}
