//! Even/odd blend for the 4x oversampled exciter. The transfer curve is
//! P(x) = x (27 + x²) / (27 + 9 x²), clamped at ±3. The even branch
//! uses P(x + 1/2) - P(1/2). Factor out x before evaluating that difference
//! so a low-level sample is never rounded away by the DC offset.

/// Static exciter transfer before DC removal, with an odd fraction in 0..=1.
#[inline]
pub fn shape(x: f64, odd: f64) -> f32 {
    let u = x.clamp(-3., 3.);
    let symmetric = u * (27. + u * u) / (27. + 9. * u * u);
    let v = x.clamp(-3.5, 2.5);
    let z = v + 0.5;
    let biased = v * (13. * z * z - 48. * z + 327.) / (13. * (27. + 9. * z * z));
    (biased * (1. - odd) + symmetric * odd) as f32
}

#[cfg(test)]
#[path = "../../../../tests/unit/effects/color/exciter/shape.rs"]
mod tests;
