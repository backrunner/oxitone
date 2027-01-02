//! Tempo lane baking (03-audio-runtime-spec.md §Tempo automation 烘焙).
//!
//! A tempo lane replaces the static tempo map: normalized output `[0, 1]`
//! log-maps to `20..=999` BPM and bakes into a piecewise-`linear` [`TempoSegment`]
//! table on a fixed 1/64-beat grid plus exact source/clip discontinuity boundaries.

use oxitone_core::beat::Beat;
use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::{
    AutomationClipSpec, AutomationLaneSpec, AutomationSourceSpec, TempoCurve, TempoSegment,
};

use super::tempo_playlist::TempoCurveSource;

/// Fixed bake grid: 1/64 beat (exact in binary floating point).
pub const TEMPO_BAKE_GRID_BEAT: f64 = 1.0 / 64.0;
/// Maximum number of baked tempo segments (`TempoMapComplexity`).
pub const TEMPO_BAKE_MAX_SEGMENTS: usize = 65_536;

/// Left-limit probe offset for discontinuity boundaries (~1/65536 beat).
const DISCONTINUITY_EPSILON_BEAT: f64 = TEMPO_BAKE_GRID_BEAT / 1024.0;

/// Tempo lane range: lane values 0 and 1.
pub const MIN_BPM: f64 = 20.0;
pub const MAX_BPM: f64 = 999.0;

/// Log-map a clamped lane output in `[0, 1]` to `20..=999` BPM.
pub fn normalized_to_bpm(value: f64) -> f64 {
    MIN_BPM * (MAX_BPM / MIN_BPM).powf(value.clamp(0.0, 1.0))
}

/// Inverse log-mapping from BPM (`20..=999`) to `[0, 1]`.
pub fn bpm_to_normalized(bpm: f64) -> f64 {
    if !bpm.is_finite() {
        return 0.0;
    }
    let clamped = bpm.clamp(MIN_BPM, MAX_BPM);
    ((clamped / MIN_BPM).ln() / (MAX_BPM / MIN_BPM).ln()).clamp(0.0, 1.0)
}

/// Tempo lane sources must be transport-invariant (02-domain-spec.md):
/// `chance` and any restart semantics are rejected so `bpm(t)` is a pure
/// function of the Project beat.
pub fn ensure_transport_invariant(spec: &AutomationSourceSpec) -> Result<(), OxitoneError> {
    match spec {
        AutomationSourceSpec::Chance(_) => Err(OxitoneError::with_path(
            codes::AUTOMATION_TEMPO_RESTRICTION,
            "tempo lane sources must be transport-invariant; chance is not allowed",
            "$.source",
        )),
        AutomationSourceSpec::Map { input, .. } | AutomationSourceSpec::Unary { input, .. } => {
            ensure_transport_invariant(input)
        }
        AutomationSourceSpec::Binary { left, right, .. }
        | AutomationSourceSpec::ReplaceRange {
            base: left,
            replacement: right,
            ..
        } => ensure_transport_invariant(left).and_then(|()| ensure_transport_invariant(right)),
        _ => Ok(()),
    }
}

/// Find the single tempo lane bound to `project_id` (`parameterId == "tempo"`).
pub fn find_tempo_lane<'a>(
    lanes: &'a [AutomationLaneSpec],
    project_id: &str,
) -> Result<Option<&'a AutomationLaneSpec>, OxitoneError> {
    let mut tempo_lanes = lanes
        .iter()
        .filter(|lane| lane.target.entity_id == project_id && lane.target.parameter_id == "tempo");
    let first = tempo_lanes.next();
    if first.is_some() && tempo_lanes.next().is_some() {
        return Err(OxitoneError::with_path(
            codes::TEMPO_AUTOMATION_CONFLICT,
            "at most one tempo automation lane is allowed per project",
            "$.automation",
        ));
    }
    Ok(first)
}

/// Bake a global transport-invariant tempo source into a piecewise-linear BPM table.
pub fn bake_tempo_lane(
    source: &AutomationSourceSpec,
    project_seed: u64,
    length_beats: f64,
    tail_seconds: f64,
) -> Result<Vec<TempoSegment>, OxitoneError> {
    let curve = TempoCurveSource::from_global(None, source, project_seed)?;
    bake_curve_source(&curve, length_beats, tail_seconds)
}

/// Bake a global [`AutomationLaneSpec`] (with optional lane loop / `lastBeat`).
pub fn bake_tempo_lane_spec(
    lane: &AutomationLaneSpec,
    project_seed: u64,
    length_beats: f64,
    tail_seconds: f64,
) -> Result<Vec<TempoSegment>, OxitoneError> {
    let curve = TempoCurveSource::from_global(Some(lane), &lane.source, project_seed)?;
    bake_curve_source(&curve, length_beats, tail_seconds)
}

/// Bake a Playlist tempo lane with FL Studio hold semantics.
pub fn bake_playlist_tempo_lane(
    base_map: &[TempoSegment],
    lane: &AutomationLaneSpec,
    active_clips: &[&AutomationClipSpec],
    sample_rate: u32,
    project_seed: u64,
    length_beats: f64,
    tail_seconds: f64,
) -> Result<Vec<TempoSegment>, OxitoneError> {
    let curve =
        TempoCurveSource::from_playlist(base_map, lane, active_clips, sample_rate, project_seed)?;
    bake_curve_source(&curve, length_beats, tail_seconds)
}

pub(super) fn bake_curve_source(
    source: &TempoCurveSource,
    length_beats: f64,
    tail_seconds: f64,
) -> Result<Vec<TempoSegment>, OxitoneError> {
    if !length_beats.is_finite() || length_beats < 0.0 {
        return Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            format!("bake length must be finite and >= 0, got {length_beats}"),
        ));
    }
    if !tail_seconds.is_finite() || tail_seconds < 0.0 {
        return Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            format!("bake tail must be finite and >= 0, got {tail_seconds}"),
        ));
    }

    let end_bpm = source.bpm_at(length_beats);
    let end_beat = length_beats + end_bpm * tail_seconds / 60.0;

    let mut boundaries: Vec<f64> = Vec::new();
    let grid_slots = (end_beat / TEMPO_BAKE_GRID_BEAT).ceil() as u64;
    if grid_slots >= TEMPO_BAKE_MAX_SEGMENTS as u64 {
        return Err(OxitoneError::with_path(
            codes::TEMPO_MAP_COMPLEXITY,
            "tempo bake exceeds the segment budget",
            "$.automation",
        ));
    }
    for slot in 0..=grid_slots {
        boundaries.push(slot as f64 * TEMPO_BAKE_GRID_BEAT);
    }

    const JUMP_THRESHOLD: f64 = 1e-3;
    // The table ends on the grid line at or after `end_beat`. Edge queries are half-open, so
    // look one cell further: a jump on that line must not become a ramp into it.
    let last_beat = grid_slots as f64 * TEMPO_BAKE_GRID_BEAT;
    let mut discontinuities = source.boundaries(last_beat + TEMPO_BAKE_GRID_BEAT)?;
    discontinuities.retain(|&beat| beat <= last_beat);
    let mut probes: Vec<f64> = Vec::new();
    for &d in &discontinuities {
        boundaries.push(d);
        let probe = d - DISCONTINUITY_EPSILON_BEAT;
        if probe > 0.0
            && (bpm_to_normalized(source.bpm_at(d)) - bpm_to_normalized(source.bpm_at(probe))).abs()
                > JUMP_THRESHOLD
        {
            boundaries.push(probe);
            probes.push(probe);
        }
    }
    oxitone_core::sort::stable_sort_by(&mut boundaries, f64::total_cmp);
    boundaries.dedup();

    if boundaries.len() > TEMPO_BAKE_MAX_SEGMENTS {
        return Err(OxitoneError::with_path(
            codes::TEMPO_MAP_COMPLEXITY,
            format!(
                "tempo bake produced {} segments, exceeding the {} segment budget",
                boundaries.len(),
                TEMPO_BAKE_MAX_SEGMENTS
            ),
            "$.automation",
        ));
    }

    let mut segments = Vec::with_capacity(boundaries.len());
    let mut previous: Option<Beat> = None;
    let probes: std::collections::BTreeSet<u64> = probes.iter().map(|p| p.to_bits()).collect();
    for (index, boundary) in boundaries.iter().enumerate() {
        let start_beat = Beat::from_f64(*boundary)?;
        if previous == Some(start_beat) {
            // Two edges that differ only by f64 rounding: the tempo after both of them applies.
            segments.pop();
        }
        previous = Some(start_beat);
        segments.push(TempoSegment {
            start_beat,
            bpm: source.bpm_at(*boundary),
            curve: if index + 1 < boundaries.len() {
                if probes.contains(&boundary.to_bits()) {
                    Some(TempoCurve::Step)
                } else {
                    Some(TempoCurve::Linear)
                }
            } else {
                None
            },
        });
    }
    if segments.is_empty() {
        return Err(OxitoneError::new(
            codes::TEMPO_MAP_COMPLEXITY,
            "tempo bake produced no segments",
        ));
    }
    Ok(segments)
}
