//! Beat/second integration over a tempo source that has not been baked yet. Sizes the bake.
use oxitone_core::error::{codes, OxitoneError};

use super::bake::{TEMPO_BAKE_GRID_BEAT, TEMPO_BAKE_MAX_SEGMENTS};

const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 999.0;

/// Seconds spent crossing `beats` while BPM moves linearly from `bpm0` to `bpm1`.
fn grid_seconds(beats: f64, bpm0: f64, bpm1: f64) -> f64 {
    if (bpm1 - bpm0).abs() < 1e-6 {
        60.0 * beats / bpm0
    } else {
        60.0 * beats * (bpm1 / bpm0).ln() / (bpm1 - bpm0)
    }
}

/// Seconds between two beats under `bpm_at`, on the same grid as
/// [`beat_horizon_for_seconds`].
pub fn seconds_between_beats<F>(
    start_beat: f64,
    end_beat: f64,
    bpm_at: F,
) -> Result<f64, OxitoneError>
where
    F: Fn(f64) -> f64,
{
    if !start_beat.is_finite() || !end_beat.is_finite() || start_beat < 0.0 || end_beat < start_beat
    {
        return Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            "beat span must be finite, non-negative and ordered",
        ));
    }
    let steps = ((end_beat - start_beat) / TEMPO_BAKE_GRID_BEAT).ceil();
    if steps > TEMPO_BAKE_MAX_SEGMENTS as f64 {
        return Err(OxitoneError::with_path(
            codes::TEMPO_MAP_COMPLEXITY,
            "tempo bake horizon exceeds the segment budget",
            "$.automation",
        ));
    }
    let mut seconds = 0.0;
    let mut beat = start_beat;
    let mut bpm0 = bpm_at(beat).clamp(MIN_BPM, MAX_BPM);
    for step in 1..=steps as usize {
        let next = (start_beat + step as f64 * TEMPO_BAKE_GRID_BEAT).min(end_beat);
        let bpm1 = bpm_at(next).clamp(MIN_BPM, MAX_BPM);
        seconds += grid_seconds(next - beat, bpm0, bpm1);
        beat = next;
        bpm0 = bpm1;
    }
    Ok(seconds)
}

/// Integrate `seconds` forward starting at `start_beat` under `bpm_at` on the
/// 1/64-beat bake grid without assuming worst-case 999 BPM.
pub fn beat_horizon_for_seconds<F>(
    start_beat: f64,
    seconds: f64,
    bpm_at: F,
) -> Result<f64, OxitoneError>
where
    F: Fn(f64) -> f64,
{
    if !seconds.is_finite() || seconds < 0.0 || !start_beat.is_finite() || start_beat < 0.0 {
        return Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            "horizon query inputs must be finite and >= 0",
        ));
    }
    if seconds == 0.0 {
        return Ok(start_beat);
    }
    let db = TEMPO_BAKE_GRID_BEAT;
    let mut b = start_beat;
    let mut remaining = seconds;
    let mut steps = 0usize;
    let mut bpm0 = bpm_at(b).clamp(MIN_BPM, MAX_BPM);
    while remaining > 0.0 {
        let b_next = b + db;
        let bpm1 = bpm_at(b_next).clamp(MIN_BPM, MAX_BPM);
        let dt = grid_seconds(db, bpm0, bpm1);
        if dt >= remaining {
            return Ok(b + db * (remaining / dt));
        }
        remaining -= dt;
        b = b_next;
        bpm0 = bpm1;
        steps += 1;
        if steps > TEMPO_BAKE_MAX_SEGMENTS {
            return Err(OxitoneError::with_path(
                codes::TEMPO_MAP_COMPLEXITY,
                "tempo bake horizon exceeds the segment budget",
                "$.automation",
            ));
        }
    }
    Ok(b)
}
