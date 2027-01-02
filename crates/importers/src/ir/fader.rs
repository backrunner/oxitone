//! Volume controls whose level is exponential in their position.

/// Gain is `(taper^position - 1) / (taper - 1)`: silent at position 0, unity at position 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaderLaw {
    pub taper: f64,
}

impl FaderLaw {
    pub fn gain(self, position: f64) -> f64 {
        (self.taper.powf(position) - 1.0) / (self.taper - 1.0)
    }

    /// Gain change per unit of position.
    pub fn slope(self, position: f64) -> f64 {
        self.taper.powf(position) * self.taper.ln() / (self.taper - 1.0)
    }
}
