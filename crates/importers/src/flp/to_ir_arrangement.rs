//! Pattern, arrangement, playlist clip, Layer expansion, and marker normalization from [`RawFlpProject`].

use std::collections::BTreeMap;

use oxitone_core::wire::TempoSync;
use oxitone_core::{Beat, OxitoneError};

use super::event_ids::{CHAN_TYPE_AUDIO_CLIP, CHAN_TYPE_AUTOMATION, CHAN_TYPE_LAYER};
use super::mixer::{fl_channel_pan_to_bipolar, fl_channel_volume_to_linear};
use super::notes::decode_step_dots;
use super::raw::{RawFlpArrangement, RawFlpProject};
use crate::diagnostics::DiagnosticCollector;
use crate::ir::timing::ticks_to_beat;
use crate::ir::*;
use crate::options::ArrangementSelector;

pub(crate) fn build_patterns(
    raw: &RawFlpProject,
    steps_per_beat: u8,
    default_bar_beats: Beat,
    diagnostics: &mut DiagnosticCollector,
) -> Result<Vec<ImportedPattern>, OxitoneError> {
    let step_ticks = (u32::from(raw.ppq) / u32::from(steps_per_beat)).max(1);
    let mut out = Vec::with_capacity(raw.patterns.len());
    let mut layer_expanded_notes = 0usize;

    for pat in raw.patterns.values() {
        let mut all_raw = pat.notes.clone();
        if !pat.step_dots.is_empty() {
            all_raw.extend(decode_step_dots(&pat.step_dots, raw.ppq, steps_per_beat));
        }
        let mut notes = Vec::with_capacity(all_raw.len());
        let mut max_end = default_bar_beats;
        let mut zero_dur_count = 0usize;
        for note in all_raw {
            let start = ticks_to_beat(u64::from(note.position_ticks), raw.ppq)?;
            let dur_ticks = if note.duration_ticks == 0 {
                zero_dur_count += 1;
                step_ticks
            } else {
                note.duration_ticks
            };
            let duration = ticks_to_beat(u64::from(dur_ticks), raw.ppq)?;
            let end = start.checked_add(duration)?;
            if end.to_f64() > max_end.to_f64() {
                max_end = end;
            }
            let velocity = (f64::from(note.velocity) / 128.0).clamp(0.0, 1.0);
            let off_velocity = if note.release != 64 {
                Some((f64::from(note.release) / 128.0).clamp(0.0, 1.0))
            } else {
                None
            };

            // Expand notes written on FL Layer channels onto their playable child channels.
            if let Some(ch) = raw.channels.get(&note.channel_index) {
                if ch.chan_type == CHAN_TYPE_LAYER && !ch.layer_children.is_empty() {
                    let targets = resolve_layer_targets(raw, note.channel_index);
                    if !targets.is_empty() {
                        layer_expanded_notes += 1;
                        for target_ch in targets {
                            notes.push(ImportedNote {
                                channel_index: target_ch,
                                pitch: note.key,
                                start,
                                duration,
                                velocity,
                                off_velocity,
                            });
                        }
                        continue;
                    }
                }
            }

            notes.push(ImportedNote {
                channel_index: note.channel_index,
                pitch: note.key,
                start,
                duration,
                velocity,
                off_velocity,
            });
        }
        if zero_dur_count > 0 {
            diagnostics.info(
                "FLP_STEP_NOTE_DURATION_DEFAULTED",
                format!(
                    "pattern {} had {} zero-duration step note(s); defaulted duration to 1 step",
                    pat.index, zero_dur_count
                ),
                Some(format!("patterns[{}]", pat.index)),
            );
        }
        let rounded_beats = max_end.to_f64().ceil().max(1.0) as i64;
        let length_beats = Beat::new(rounded_beats, 1)?;
        out.push(ImportedPattern {
            source_index: pat.index,
            name: pat.name.clone(),
            length_beats,
            notes,
        });
    }

    if layer_expanded_notes > 0 {
        diagnostics.info(
            "FLP_LAYER_NOTES_EXPANDED",
            format!(
                "expanded {layer_expanded_notes} note(s) from FL Layer controller channels onto their child channels"
            ),
            None,
        );
    }

    Ok(out)
}

fn resolve_layer_targets(raw: &RawFlpProject, layer_idx: usize) -> Vec<usize> {
    let mut visited = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    let mut stack = vec![layer_idx];
    while let Some(idx) = stack.pop() {
        if !visited.insert(idx) {
            continue;
        }
        let Some(ch) = raw.channels.get(&idx) else {
            continue;
        };
        if ch.chan_type == CHAN_TYPE_LAYER {
            for &child in &ch.layer_children {
                stack.push(child);
            }
        } else if !matches!(ch.chan_type, CHAN_TYPE_AUTOMATION | CHAN_TYPE_AUDIO_CLIP) {
            out.push(idx);
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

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
        let source_offset_beats = match item.start_offset_ticks {
            Some(off) if off > 0 => Some(ticks_to_beat(u64::from(off), raw.ppq)?),
            _ => None,
        };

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
                        source_offset_beats,
                        gain: fl_channel_volume_to_linear(ch.raw_volume),
                        pan: fl_channel_pan_to_bipolar(ch.raw_pan),
                        tempo_sync: TempoSync::Off,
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
