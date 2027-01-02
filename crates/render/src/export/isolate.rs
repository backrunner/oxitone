//! Play one track of a project on its own, keeping the rest of the performance intact.

use oxitone_core::wire::{ProjectSnapshot, TempoSegment};

/// Silence every other track. Only their pattern and audio clips stop: automation clips placed on
/// other tracks keep shaping the chosen one exactly as they do in the mix. Absolute positions and
/// the original clock are preserved.
pub(crate) fn isolate_track(
    snapshot: &ProjectSnapshot,
    tempo_table: &[TempoSegment],
    track_id: &str,
    respect_solo: bool,
) -> ProjectSnapshot {
    let mut isolated = snapshot.clone();
    freeze_tempo(&mut isolated, tempo_table.to_vec());
    let solo_active = respect_solo
        && snapshot
            .tracks
            .iter()
            .any(|t| t.enabled != Some(false) && t.solo == Some(true));
    for track in &mut isolated.tracks {
        // Tracks silenced by a solo elsewhere contribute no automation to the mix either.
        if track.id != track_id && !track.audible(solo_active) {
            track.mute = Some(true);
        }
        track.solo = None;
    }
    for clip in &mut isolated.pattern_clips {
        if clip.track_id != track_id {
            clip.enabled = Some(false);
        }
    }
    for clip in &mut isolated.sample_clips {
        if clip.track_id != track_id {
            clip.enabled = Some(false);
        }
    }
    isolated
}

/// Preserve the original performance clock when changing which clips feed the graph.
pub(crate) fn freeze_tempo(isolated: &mut ProjectSnapshot, tempo_table: Vec<TempoSegment>) {
    let removed_tempo_ids: Vec<String> = isolated
        .automation
        .iter()
        .filter(|l| l.target.entity_id == isolated.id && l.target.parameter_id == "tempo")
        .map(|l| l.id.clone())
        .collect();
    isolated.tempo_map = tempo_table;
    isolated
        .automation
        .retain(|lane| lane.target.entity_id != isolated.id || lane.target.parameter_id != "tempo");
    if let Some(clips) = &mut isolated.automation_clips {
        clips.retain(|c| !removed_tempo_ids.contains(&c.lane_id));
    }
}
