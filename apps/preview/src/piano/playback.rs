//! The piano shows live keys and a playhead only for a placed clip.
use crate::app::preview::Preview;
use oxitone_core::wire::{PatternClipSpec, PatternSpec};

pub(super) fn highlights(
    this: &Preview,
    pattern: &PatternSpec,
    clip: &PatternClipSpec,
    (start, end): (f64, f64),
    local_length: f64,
) -> ([bool; 128], Option<f64>) {
    let project = this.project.as_ref().unwrap();
    let channel_ids = project
        .snapshot
        .tracks
        .iter()
        .find(|t| t.id == clip.track_id)
        .map(|t| t.channel_ids.as_slice())
        .unwrap_or(&[]);
    let part_channels: Vec<_> = project
        .snapshot
        .patterns
        .iter()
        .find(|p| p.id == clip.pattern_id)
        .and_then(|p| p.parts.as_ref())
        .into_iter()
        .flatten()
        .filter(|part| part.pattern_id == pattern.id)
        .map(|part| part.channel_id.clone())
        .collect();
    let channel_ids = if part_channels.is_empty() {
        channel_ids
    } else {
        &part_channels
    };
    let mut sounding = [false; 128];
    for pitch in 0..128 {
        let actual = pitch as i32 + clip.transpose.unwrap_or(0);
        sounding[pitch] = (0..128).contains(&actual)
            && channel_ids.iter().any(|id| {
                this.analysis
                    .get(id)
                    .is_some_and(|a| a.sounding(actual as u8))
            });
    }
    let global = project.beat(this.position_frame());
    let phase = (global >= start && global < end && clip.enabled != Some(false)).then(|| {
        (project.global_to_local(&clip.track_id, global) - clip.start_beat.to_f64()
            + clip.source_offset_beats.map_or(0., |b| b.to_f64()))
        .rem_euclid(local_length)
    });
    (sounding, phase)
}
