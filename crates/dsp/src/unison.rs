//! Unison detune/spread mixing plan. `plan_unison` runs at prepare time;
//! the returned arrays are read-only in the audio callback.

/// Hard cap on unison voices per oscillator (compile-time bound).
pub const MAX_UNISON: usize = 16;

/// Per-voice frequency ratios, pan positions, and constant-power gains.
#[derive(Debug, Clone)]
pub struct UnisonPlan {
    pub count: usize,
    /// Frequency multiplier per voice, symmetric around 1.0.
    pub ratios: [f64; MAX_UNISON],
    /// Pan per voice in -1..1 (`spread` scales the excursion).
    pub pans: [f32; MAX_UNISON],
    /// Per-voice gain; `Σ gain² == 1` keeps total power constant.
    pub gains: [f32; MAX_UNISON],
}

/// Build the mix plan for `voices` unison voices spread over
/// `±detune_cents` and `±spread` pan. `voices` is clamped to 1..=MAX_UNISON.
pub fn plan_unison(voices: usize, detune_cents: f64, spread: f32) -> UnisonPlan {
    let count = voices.clamp(1, MAX_UNISON);
    let mut plan = UnisonPlan {
        count,
        ratios: [1.0; MAX_UNISON],
        pans: [0.0; MAX_UNISON],
        gains: [0.0; MAX_UNISON],
    };
    let gain = (count as f32).sqrt().recip();
    for i in 0..count {
        let pos = if count == 1 {
            0.0
        } else {
            2.0 * i as f64 / (count - 1) as f64 - 1.0
        };
        plan.ratios[i] = 2f64.powf(pos * detune_cents / 1200.0);
        plan.pans[i] = (pos as f32 * spread).clamp(-1.0, 1.0);
        plan.gains[i] = gain;
    }
    plan
}

#[cfg(test)]
#[path = "../tests/unit/unison.rs"]
mod tests;
