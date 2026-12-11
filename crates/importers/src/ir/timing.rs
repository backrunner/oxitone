//! Exact rational beat conversions and TypeScript literal formatting.

use oxitone_core::{Beat, OxitoneError};

/// Convert non-negative PPQ ticks into a reduced Oxitone [`Beat`].
pub fn ticks_to_beat(ticks: u64, ppq: u16) -> Result<Beat, OxitoneError> {
    let den = u32::from(ppq.max(1));
    let num = i64::try_from(ticks).map_err(|_| {
        oxitone_core::OxitoneError::new(
            oxitone_core::codes::INVALID_PROJECT,
            "tick position exceeds i64 range",
        )
    })?;
    Beat::new(num, den)
}

/// Format a [`Beat`] cleanly for emitted TypeScript source.
/// Integer and exact terminating decimal beats emit plain numbers (`0`, `1.5`, `0.25`);
/// repeating rationals such as triplets emit exact fractions (`1 / 3`) so `beatToWire`
/// reconstructs the exact rational without decimal truncation drift.
pub fn format_beat_ts(beat: Beat) -> String {
    let num = beat.numerator();
    let den = beat.denominator();
    if num == 0 {
        return "0".to_string();
    }
    if den == 1 {
        return num.to_string();
    }
    if is_terminating_decimal(den) {
        let value = beat.to_f64();
        let text = format!("{value}");
        if !text.contains('e') && !text.contains('E') && text.len() <= 12 {
            return text;
        }
    }
    format!("{num} / {den}")
}

/// Return true iff `den = 2^a * 5^b` (terminating base-10 decimal).
fn is_terminating_decimal(mut den: u32) -> bool {
    while den.is_multiple_of(2) {
        den /= 2;
    }
    while den.is_multiple_of(5) {
        den /= 5;
    }
    den == 1
}

/// Format a finite floating-point number cleanly for TypeScript output.
pub fn format_f64_ts(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let rounded = (value * 1_000_000.0).round() / 1_000_000.0;
    if rounded == 0.0 {
        return "0".to_string();
    }
    let text = format!("{rounded}");
    text
}
