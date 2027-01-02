//! Shared effective tempo table for audio and MIDI; no asset decoding.
use std::collections::BTreeMap;

use oxitone_core::wire::{
    AutomationClipSpec, AutomationPlayback, ProjectSnapshot, SampleRef, TempoSegment,
};
use oxitone_core::{
    error::{codes, OxitoneError},
    Beat,
};
use oxitone_transport::tempo::{CompiledTempoMap, TempoMap};
use oxitone_transport::{
    bake_playlist_tempo_lane, bake_tempo_lane_spec, beat_horizon_for_seconds, find_tempo_lane,
    TempoCurveSource, TrackClock,
};

use super::{
    clip_length::resolve_duration, content_clock::SourceClock, value::pattern_content_end,
};

pub(super) fn active_playlist_tempo_clips<'a>(
    snapshot: &'a ProjectSnapshot,
    lane_id: &str,
) -> Vec<&'a AutomationClipSpec> {
    snapshot
        .automation_clips
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .filter(|clip| {
            clip.lane_id == lane_id
                && clip.enabled != Some(false)
                && snapshot
                    .tracks
                    .iter()
                    .any(|t| t.id == clip.track_id && t.audible(false))
        })
        .collect()
}

fn estimate_end_with_source(
    snapshot: &ProjectSnapshot,
    base: &CompiledTempoMap,
    source: &TempoCurveSource,
) -> Result<f64, OxitoneError> {
    let sample_refs: BTreeMap<&str, &SampleRef> = snapshot
        .samples
        .iter()
        .map(|s| (s.id.as_str(), s))
        .collect();
    let patterns: BTreeMap<&str, Beat> = snapshot
        .patterns
        .iter()
        .map(|p| (p.id.as_str(), p.length_beats))
        .collect();
    let track_tempo_of = |id: &str| {
        snapshot
            .tracks
            .iter()
            .find(|t| t.id == id)
            .map(|t| (t.enabled != Some(false), t.tempo))
            .unwrap_or((false, None))
    };
    let mut end = 0.0f64;

    for clip in &snapshot.pattern_clips {
        let (enabled, local_bpm) = track_tempo_of(&clip.track_id);
        if clip.enabled == Some(false) || !enabled {
            continue;
        }
        let pattern_len = patterns
            .get(clip.pattern_id.as_str())
            .copied()
            .unwrap_or(Beat::ZERO);
        let clip_end = match (clip.duration_beats, clip.loop_count, clip.last_beat) {
            (Some(d), None, None) => clip.start_beat.checked_add(d)?,
            (None, Some(n), None) => clip
                .start_beat
                .checked_add(pattern_len.checked_mul(Beat::new(i64::from(n), 1)?)?)?,
            (None, None, Some(last)) => last,
            _ => clip.start_beat.checked_add(pattern_len)?,
        };
        let b_end = if let Some(bpm) = local_bpm {
            let seconds = clip_end.to_f64() * 60.0 / bpm;
            beat_horizon_for_seconds(0.0, seconds, |b| source.bpm_at(b))?
        } else {
            clip_end.to_f64()
        };
        end = end.max(b_end);
    }

    for clip in &snapshot.sample_clips {
        let (enabled, local_bpm) = track_tempo_of(&clip.track_id);
        if clip.enabled == Some(false) || !enabled {
            continue;
        }
        let sample = sample_refs.get(clip.sample_id.as_str()).ok_or_else(|| {
            OxitoneError::with_path(
                codes::INVALID_PROJECT,
                format!("unknown sample id {:?}", clip.sample_id),
                format!("$.sampleClips[{}].sampleId", clip.id),
            )
        })?;
        let start = clip.start_beat.to_f64();
        end = end.max(if let Some(bpm) = local_bpm {
            // A Track tempo resolves clip lengths without consulting the project clock.
            let clock = TrackClock::new(base, Some(bpm))?;
            let local_end = start + resolve_duration(clip, sample, &clock)?;
            beat_horizon_for_seconds(0.0, local_end * 60.0 / bpm, |b| source.bpm_at(b))?
        } else {
            start + resolve_duration(clip, sample, &SourceClock(source))?
        });
    }

    for clip in snapshot.automation_clips.as_deref().unwrap_or(&[]) {
        if clip.enabled != Some(false) && track_tempo_of(&clip.track_id).0 {
            end = end.max(clip.start_beat.to_f64() + clip.duration_beats.unwrap().to_f64());
        }
    }
    for lane in &snapshot.automation {
        if lane.playback == Some(AutomationPlayback::Playlist) {
            continue;
        }
        if let Some(last) = lane.last_beat {
            end = end.max(last.to_f64());
        }
    }
    for marker in &snapshot.markers {
        end = end.max(marker.start_beat.to_f64());
    }
    Ok(end)
}

fn estimate_end(snapshot: &ProjectSnapshot, tempo: &CompiledTempoMap) -> Result<f64, OxitoneError> {
    let sample_refs: BTreeMap<&str, &SampleRef> = snapshot
        .samples
        .iter()
        .map(|s| (s.id.as_str(), s))
        .collect();
    let track_enabled = |id: &str| {
        snapshot
            .tracks
            .iter()
            .any(|t| t.id == id && t.enabled != Some(false))
    };
    let mut end = pattern_content_end(snapshot, tempo)?;
    for clip in &snapshot.sample_clips {
        if clip.enabled == Some(false) || !track_enabled(&clip.track_id) {
            continue;
        }
        let sample = sample_refs.get(clip.sample_id.as_str()).ok_or_else(|| {
            OxitoneError::with_path(
                codes::INVALID_PROJECT,
                format!("unknown sample id {:?}", clip.sample_id),
                format!("$.sampleClips[{}].sampleId", clip.id),
            )
        })?;
        let bpm = snapshot
            .tracks
            .iter()
            .find(|t| t.id == clip.track_id)
            .and_then(|t| t.tempo);
        let clock = TrackClock::new(tempo, bpm)?;
        let duration = resolve_duration(clip, sample, &clock)?;
        end = end.max(
            clock
                .project_beat(clip.start_beat.checked_add(Beat::from_f64(duration)?)?)
                .to_f64(),
        );
    }
    for clip in snapshot.automation_clips.as_deref().unwrap_or(&[]) {
        if clip.enabled != Some(false) && track_enabled(&clip.track_id) {
            end = end.max(clip.start_beat.to_f64() + clip.duration_beats.unwrap().to_f64());
        }
    }
    for lane in &snapshot.automation {
        if lane.playback == Some(AutomationPlayback::Playlist) {
            continue;
        }
        if let Some(last) = lane.last_beat {
            end = end.max(last.to_f64());
        }
    }
    for marker in &snapshot.markers {
        end = end.max(marker.start_beat.to_f64());
    }
    Ok(end)
}

pub fn effective_tempo_table(
    snapshot: &ProjectSnapshot,
    sample_rate: u32,
    seed: u64,
    tail_seconds: f64,
) -> Result<Vec<TempoSegment>, OxitoneError> {
    let base = TempoMap::compile(&snapshot.tempo_map, sample_rate)?;
    let Some(lane) = find_tempo_lane(&snapshot.automation, &snapshot.id)? else {
        return Ok(snapshot.tempo_map.clone());
    };
    if lane.playback == Some(AutomationPlayback::Playlist) {
        let active = active_playlist_tempo_clips(snapshot, &lane.id);
        let source =
            TempoCurveSource::from_playlist(&snapshot.tempo_map, lane, &active, sample_rate, seed)?;
        if active.is_empty() {
            return Ok(snapshot.tempo_map.clone());
        }
        let horizon = estimate_end_with_source(snapshot, &base, &source)?;
        return bake_playlist_tempo_lane(
            &snapshot.tempo_map,
            lane,
            &active,
            sample_rate,
            seed,
            horizon,
            tail_seconds,
        );
    }
    let source = TempoCurveSource::from_global(Some(lane), &lane.source, seed)?;
    let horizon = estimate_end_with_source(snapshot, &base, &source)?;
    bake_tempo_lane_spec(lane, seed, horizon, tail_seconds)
}

/// The last beat reached by enabled clips, automation and markers.
pub fn content_end(
    snapshot: &ProjectSnapshot,
    tempo: &CompiledTempoMap,
) -> Result<Beat, OxitoneError> {
    Beat::from_f64(estimate_end(snapshot, tempo)?)
}
