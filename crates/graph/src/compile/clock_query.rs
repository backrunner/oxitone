//! Authoring queries through the same clock as audio and MIDI, with no asset I/O.
use oxitone_core::{
    error::{codes, OxitoneError},
    wire::{AutomationPlayback, ProjectSnapshot},
    Beat,
};
use oxitone_transport::tempo::{CompiledTempoMap, TempoMap};
use oxitone_transport::{
    bake_playlist_tempo_lane, bake_tempo_lane_spec, beat_horizon_for_seconds, find_tempo_lane,
    TempoCurveSource,
};

use super::clock::{active_playlist_tempo_clips, effective_tempo_table};

/// Elapsed time and tempo over a closed Project beat span.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoSpan {
    pub start_seconds: f64,
    pub end_seconds: f64,
    /// Effective tempo at the start of the span.
    pub start_bpm: f64,
    pub min_bpm: f64,
    pub max_bpm: f64,
}

/// The effective clock, baked only as far as `horizon` asks for.
fn effective_clock(
    snapshot: &ProjectSnapshot,
    horizon: impl Fn(&TempoCurveSource) -> Result<f64, OxitoneError>,
) -> Result<CompiledTempoMap, OxitoneError> {
    let (rate, seed) = (snapshot.sample_rate, snapshot.seed);
    let base = &snapshot.tempo_map;
    let Some(lane) = find_tempo_lane(&snapshot.automation, &snapshot.id)? else {
        return TempoMap::compile(base, rate);
    };
    let table = if lane.playback == Some(AutomationPlayback::Playlist) {
        let active = active_playlist_tempo_clips(snapshot, &lane.id);
        let source = TempoCurveSource::from_playlist(base, lane, &active, rate, seed)?;
        if active.is_empty() {
            return TempoMap::compile(base, rate);
        }
        bake_playlist_tempo_lane(base, lane, &active, rate, seed, horizon(&source)?, 0.0)?
    } else {
        let source = TempoCurveSource::from_global(Some(lane), &lane.source, seed)?;
        bake_tempo_lane_spec(lane, seed, horizon(&source)?, 0.0)?
    };
    TempoMap::compile(&table, rate)
}

/// Beats that pass in `seconds` from `start`.
pub fn resolve_beat_duration(
    snapshot: &ProjectSnapshot,
    start: Beat,
    seconds: f64,
) -> Result<Beat, OxitoneError> {
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(OxitoneError::with_path(
            codes::INVALID_PROJECT,
            "durationSeconds must be finite and non-negative",
            "durationSeconds",
        ));
    }
    let tempo = effective_clock(snapshot, |source| {
        beat_horizon_for_seconds(start.to_f64(), seconds, |b| source.bpm_at(b))
    })?;
    let end = tempo.seconds_to_beat(tempo.beat_to_seconds(start) + seconds);
    if seconds > 0.0 && end.to_f64() <= start.to_f64() {
        return Err(OxitoneError::with_path(
            codes::INVALID_PROJECT,
            "timing query exceeds the representable beat range",
            "durationSeconds",
        ));
    }
    beats_between(start, end)
}

/// A short span can round to an end just before its start.
fn beats_between(start: Beat, end: Beat) -> Result<Beat, OxitoneError> {
    if end.to_f64() <= start.to_f64() {
        return Ok(Beat::ZERO);
    }
    end.nearest_sub(start)
}

/// The Project's effective clock, baked once for many queries.
pub struct ProjectClock(CompiledTempoMap);

impl ProjectClock {
    pub fn new(snapshot: &ProjectSnapshot) -> Result<Self, OxitoneError> {
        let table = effective_tempo_table(snapshot, snapshot.sample_rate, snapshot.seed, 0.0)?;
        TempoMap::compile(&table, snapshot.sample_rate).map(Self)
    }

    /// Beats that pass in `seconds` from `start`.
    pub fn beats_for(&self, start: Beat, seconds: f64) -> Result<Beat, OxitoneError> {
        let end = self.0.beat_to_seconds(start) + non_negative(seconds)?;
        beats_between(start, self.0.seconds_to_beat(end))
    }

    /// The `sourceOffsetBeats` that skips `seconds` of native-speed content in a clip at `start`.
    /// It spans the beats before the clip, or the first beats of the Project when the skip is
    /// longer than the time before it (see `clips.rs`).
    pub fn source_offset(&self, start: Beat, seconds: f64) -> Result<Beat, OxitoneError> {
        let origin = self.0.beat_to_seconds(start) - non_negative(seconds)?;
        if origin < 0.0 {
            return Ok(self.0.seconds_to_beat(seconds));
        }
        beats_between(self.0.seconds_to_beat(origin), start)
    }

    /// Lowest and highest tempo between two beats.
    pub fn bpm_range(&self, start: f64, end: f64) -> (f64, f64) {
        self.0.bpm_range(start, end)
    }
}

fn non_negative(seconds: f64) -> Result<f64, OxitoneError> {
    if seconds.is_finite() && seconds >= 0.0 {
        return Ok(seconds);
    }
    Err(OxitoneError::with_path(
        codes::INVALID_PROJECT,
        "durations must be finite and non-negative",
        "seconds",
    ))
}

/// Elapsed seconds and tempo range between two Project beats.
pub fn resolve_tempo_span(
    snapshot: &ProjectSnapshot,
    start: Beat,
    end: Beat,
) -> Result<TempoSpan, OxitoneError> {
    let (from, to) = (start.to_f64(), end.to_f64());
    if from < 0.0 || to < from {
        return Err(OxitoneError::with_path(
            codes::INVALID_PROJECT,
            "a tempo span must start at or after beat zero and end at or after its start",
            "endBeat",
        ));
    }
    let tempo = effective_clock(snapshot, |_| Ok(to))?;
    let (min_bpm, max_bpm) = tempo.bpm_range(from, to);
    Ok(TempoSpan {
        start_seconds: tempo.beat_to_seconds(start),
        end_seconds: tempo.beat_to_seconds(end),
        start_bpm: tempo.bpm_at_beat(from),
        min_bpm,
        max_bpm,
    })
}
