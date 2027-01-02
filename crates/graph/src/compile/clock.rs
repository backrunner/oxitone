//! Shared effective tempo table for audio and MIDI; no asset decoding.
use std::collections::BTreeMap;

use oxitone_core::wire::{
    AutomationClipSpec, AutomationPlayback, ProjectSnapshot, SampleRef, TempoSegment, TempoSync,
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

use super::{clips, value::pattern_content_end};

fn active_playlist_tempo_clips<'a>(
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
        let trimmed_frames = sample
            .edits
            .as_ref()
            .and_then(|e| e.end_frame)
            .unwrap_or(sample.frames)
            .saturating_sub(
                sample
                    .edits
                    .as_ref()
                    .and_then(|e| e.start_frame)
                    .unwrap_or(0),
            );
        if let Some(bpm) = local_bpm {
            let duration = if let Some(d) = clip.duration_beats {
                d.to_f64()
            } else {
                let content_beats = sample.musical_length_beats.map_or_else(
                    || (trimmed_frames as f64 / f64::from(sample.sample_rate.max(1))) * bpm / 60.0,
                    |m| m.to_f64(),
                );
                let rate = if clip.tempo_sync.unwrap_or(TempoSync::Off) == TempoSync::Off {
                    clip.rate.unwrap_or(1.0).max(1e-9)
                } else {
                    1.0
                };
                if let Some(ls) = &clip.loop_spec {
                    let loop_start = ls.start_beat.unwrap_or(Beat::ZERO).to_f64();
                    let loop_len = ls.length_beats.to_f64();
                    let tail = (content_beats - (loop_start + loop_len)).max(0.0);
                    if let Some(count) = ls.count {
                        (loop_start + loop_len * f64::from(count) + tail) / rate
                    } else if let Some(last) = ls.last_beat {
                        (last.to_f64() - clip.start_beat.to_f64()).max(0.0) + tail / rate
                    } else {
                        content_beats / rate
                    }
                } else {
                    content_beats / rate
                }
            };
            let local_end = clip.start_beat.to_f64() + duration;
            let seconds = local_end * 60.0 / bpm;
            end = end.max(beat_horizon_for_seconds(0.0, seconds, |b| {
                source.bpm_at(b)
            })?);
        } else {
            let start = clip.start_beat.to_f64();
            let tempo_sync = clip.tempo_sync.unwrap_or(TempoSync::Off);
            let rate = if tempo_sync == TempoSync::Off {
                clip.rate.unwrap_or(1.0).max(1e-9)
            } else {
                1.0
            };
            let clip_end = if let Some(d) = clip.duration_beats {
                start + d.to_f64()
            } else {
                let content_end = if let Some(m) = sample.musical_length_beats {
                    start + m.to_f64() / rate
                } else {
                    let sec = trimmed_frames as f64 / (f64::from(sample.sample_rate.max(1)) * rate);
                    beat_horizon_for_seconds(start, sec, |b| source.bpm_at(b))?
                };
                let content_beats = content_end - start;
                if let Some(ls) = &clip.loop_spec {
                    let loop_start = ls.start_beat.unwrap_or(Beat::ZERO).to_f64();
                    let loop_len = ls.length_beats.to_f64();
                    if let Some(count) = ls.count {
                        let tail = (content_beats - (loop_start + loop_len) / rate).max(0.0);
                        start + (loop_start + loop_len * f64::from(count)) / rate + tail
                    } else if let Some(last) = ls.last_beat {
                        let tail = (content_beats - (loop_start + loop_len) / rate).max(0.0);
                        last.to_f64().max(start) + tail
                    } else {
                        content_end
                    }
                } else {
                    content_end
                }
            };
            end = end.max(clip_end);
        }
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
        let duration = clips::resolve_duration(clip, sample, clock);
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
    TempoMap::compile(&snapshot.tempo_map, sample_rate)?;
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
        let horizon = estimate_end_with_source(snapshot, &source)?;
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
    let horizon = estimate_end_with_source(snapshot, &source)?;
    bake_tempo_lane_spec(lane, seed, horizon, tail_seconds)
}

/// Authoring query through the same clock as audio/MIDI, with no asset I/O.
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
    let mut tempo = TempoMap::compile(&snapshot.tempo_map, snapshot.sample_rate)?;
    if let Some(lane) = find_tempo_lane(&snapshot.automation, &snapshot.id)? {
        if lane.playback == Some(AutomationPlayback::Playlist) {
            let active = active_playlist_tempo_clips(snapshot, &lane.id);
            let source = TempoCurveSource::from_playlist(
                &snapshot.tempo_map,
                lane,
                &active,
                snapshot.sample_rate,
                snapshot.seed,
            )?;
            if !active.is_empty() {
                let horizon =
                    beat_horizon_for_seconds(start.to_f64(), seconds, |b| source.bpm_at(b))?;
                let table = bake_playlist_tempo_lane(
                    &snapshot.tempo_map,
                    lane,
                    &active,
                    snapshot.sample_rate,
                    snapshot.seed,
                    horizon,
                    0.0,
                )?;
                tempo = TempoMap::compile(&table, snapshot.sample_rate)?;
            }
        } else {
            let source = TempoCurveSource::from_global(Some(lane), &lane.source, snapshot.seed)?;
            let horizon = beat_horizon_for_seconds(start.to_f64(), seconds, |b| source.bpm_at(b))?;
            let table = bake_tempo_lane_spec(lane, snapshot.seed, horizon, 0.0)?;
            tempo = TempoMap::compile(&table, snapshot.sample_rate)?;
        }
    }
    let end = tempo.seconds_to_beat(tempo.beat_to_seconds(start) + seconds);
    if seconds > 0.0 && end.to_f64() <= start.to_f64() {
        return Err(OxitoneError::with_path(
            codes::INVALID_PROJECT,
            "timing query exceeds the representable beat range",
            "durationSeconds",
        ));
    }
    end.checked_sub(start)
}

/// The last beat reached by enabled clips, automation and markers.
pub fn content_end(
    snapshot: &ProjectSnapshot,
    tempo: &CompiledTempoMap,
) -> Result<Beat, OxitoneError> {
    Beat::from_f64(estimate_end(snapshot, tempo)?)
}
