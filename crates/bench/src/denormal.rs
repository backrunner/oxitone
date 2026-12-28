//! Deterministic decay for exercising the normal and subnormal ranges of
//! float32 PCM. Construct tiny values by bits before entering the timed loop.

/// The first half decays from unity to the smallest positive normal.
/// The remaining samples are all nonzero subnormals, down to bit pattern 1.
pub fn denormal_tail(len: usize) -> Vec<f32> {
    let tiny = len / 2;
    let normal = len - tiny;
    let mut out = Vec::with_capacity(len);
    for i in 0..normal {
        let fraction = i as f64 / (normal - 1).max(1) as f64;
        out.push((-126. * fraction).exp2() as f32);
    }
    for i in 1..=tiny {
        // The subnormal significand ranges from 2^23 - 1 down to 1.
        // Converting tiny f64 amplitudes directly to f32 may flush them to
        // zero on the very threads this corpus is meant to exercise.
        let bits = (23. * (1. - i as f64 / tiny as f64)).exp2().round() as u32;
        out.push(f32::from_bits(bits.min(f32::MIN_POSITIVE.to_bits() - 1)));
    }
    out
}

#[cfg(test)]
#[path = "../tests/unit/denormal.rs"]
mod tests;
