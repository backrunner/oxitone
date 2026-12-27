//! Exact conversion of timeline positions between integral sample clocks.

/// Convert an absolute frame or a length, rounding to nearest with ties up.
/// Returns `None` on an invalid clock or a result outside the frame domain.
/// Callers decide whether a nonempty segment needs a minimum of one frame.
pub fn rescale_frame(frame: u64, from: u32, to: u32) -> Option<u64> {
    if from == 0 || to == 0 {
        return None;
    }
    let den = u128::from(from);
    ((u128::from(frame) * u128::from(to) + den / 2) / den)
        .try_into()
        .ok()
}

#[cfg(test)]
#[path = "../tests/unit/frame.rs"]
mod tests;
