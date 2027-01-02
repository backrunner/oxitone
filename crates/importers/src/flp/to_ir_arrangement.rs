//! Arrangement, playlist clip and marker normalization from [`RawFlpProject`].

use std::collections::BTreeMap;

use oxitone_core::{Beat, OxitoneError};

use super::event_ids::CHAN_TYPE_AUTOMATION;
use super::mixer::{fl_channel_pan_to_bipolar, fl_channel_volume_to_linear};
use super::raw::{RawFlpArrangement, RawFlpProject};
use crate::diagnostics::DiagnosticCollector;
use crate::ir::timing::ticks_to_beat;
use crate::ir::*;
use crate::options::ArrangementSelector;

pub(crate) fn select_arrangement<'a>(
    raw: &'a RawFlpProject,
    selector: Option<&ArrangementSelector>,
    diagnostics: &mut DiagnosticCollector,
) -> Option<&'a RawFlpArrangement> {
    if raw.arrangements.is_empty() {
        return None;
    }
    if raw.arrangements.len() > 1 {
        diagnostics.info(
            "FLP_MULTI_ARRANGEMENT",
            format!(
                "project contains {} arrangements; importing selected arrangement only",
                raw.arrangements.len()
            ),
            None,
        );
    }
    match selector {
        Some(ArrangementSelector::Index(idx)) => raw.arrangements.get(*idx).or_else(|| {
            diagnostics.warn(
                "FLP_ARRANGEMENT_NOT_FOUND",
                format!("arrangement index {idx} not found; falling back to first arrangement"),
                None,
            );
            raw.arrangements.first()
        }),
        Some(ArrangementSelector::Name(name)) => raw
            .arrangements
            .iter()
            .find(|a| a.name.as_deref() == Some(name.as_str()))
            .or_else(|| {
                diagnostics.warn(
                    "FLP_ARRANGEMENT_NOT_FOUND",
                    format!("arrangement {name:?} not found; falling back to first arrangement"),
                    None,
                );
                raw.arrangements.first()
            }),
        None => raw.arrangements.first(),
    }
}

pub(crate) fn build_arrangement(
    arr: &RawFlpArrangement,
    raw: &RawFlpProject,
    default_bar_beats: Beat,
    diagnostics: &mut DiagnosticCollector,
) -> Result<(Vec<ImportedTrack>, Vec<ImportedMarker>), OxitoneError> {
    let mut track_map: BTreeMap<usize, ImportedTrack> = BTreeMap::new();
    for (&idx, tr) in &arr.tracks {
        track_map.insert(
            idx,
            ImportedTrack {
                source_index: idx,
                name: tr.name.clone(),
                mute: tr.mute,
                pattern_clips: Vec::new(),
                sample_clips: Vec::new(),
                automation_clips: Vec::new(),
            },
        );
    }

    for item in &arr.items {
        let track = track_map
            .entry(item.track_index)
            .or_insert_with(|| ImportedTrack {
                source_index: item.track_index,
                name: None,
                mute: false,
                pattern_clips: Vec::new(),
                sample_clips: Vec::new(),
                automation_clips: Vec::new(),
            });
        let start_beat = ticks_to_beat(u64::from(item.position_ticks), raw.ppq)?;
        let duration_beats = if item.length_ticks > 0 {
            Some(ticks_to_beat(u64::from(item.length_ticks), raw.ppq)?)
        } else {
            None
        };
        let source_offset_beats = item
            .start_offset_ticks
            .map(|ticks| ticks_to_beat(u64::from(ticks), raw.ppq))
            .transpose()?;

        let pattern_idx = if let Some(legacy_pat) = item.legacy_pattern_index {
            Some(legacy_pat)
        } else if item.pattern_base > 0 && item.item_index >= item.pattern_base {
            Some(usize::from(item.item_index - item.pattern_base))
        } else {
            None
        };

        if let Some(pat_idx) = pattern_idx {
            if raw.patterns.contains_key(&pat_idx) {
                track.pattern_clips.push(ImportedPatternClip {
                    pattern_source_index: pat_idx,
                    start_beat,
                    duration_beats,
                    source_offset_beats,
                    enabled: !item.muted,
                });
            } else {
                diagnostics.warn(
                    "FLP_CLIP_MISSING_PATTERN",
                    format!("playlist clip references missing pattern {pat_idx}"),
                    None,
                );
            }
        } else {
            let ch_idx = usize::from(item.item_index);
            if let Some(ch) = raw.channels.get(&ch_idx) {
                if ch.chan_type == CHAN_TYPE_AUTOMATION {
                    let source_offset_beats = item
                        .channel_offset
                        .map(|beats| (beats * f64::from(raw.ppq)).round() as u64)
                        .map(|ticks| ticks_to_beat(ticks, raw.ppq))
                        .transpose()?;
                    track.automation_clips.push(ImportedAutomationClip {
                        automation_channel_index: ch_idx,
                        start_beat,
                        duration_beats: duration_beats.unwrap_or(default_bar_beats),
                        source_offset_beats,
                        enabled: !item.muted,
                    });
                } else {
                    track.sample_clips.push(ImportedSampleClip {
                        channel_source_index: ch_idx,
                        start_beat,
                        duration_beats,
                        source_offset_seconds: item.channel_offset.map(|ms| ms / 1000.0),
                        stretch: ch.stretch.for_clip(item.stretch_factor, raw.ppq),
                        gain: fl_channel_volume_to_linear(ch.raw_volume),
                        pan: fl_channel_pan_to_bipolar(ch.raw_pan),
                        enabled: !item.muted,
                    });
                }
            }
        }
    }

    let mut markers = Vec::with_capacity(arr.markers.len());
    for marker in &arr.markers {
        markers.push(ImportedMarker {
            name: marker.name.clone(),
            start_beat: ticks_to_beat(u64::from(marker.position_ticks), raw.ppq)?,
        });
    }
    let tracks = track_map
        .into_values()
        .filter(|t| {
            !t.pattern_clips.is_empty()
                || !t.sample_clips.is_empty()
                || !t.automation_clips.is_empty()
        })
        .collect();
    Ok((tracks, markers))
}
