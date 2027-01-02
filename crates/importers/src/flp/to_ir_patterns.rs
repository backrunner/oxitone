//! Patterns from [`RawFlpProject`], with Layer channels expanded onto their children.

use std::collections::BTreeSet;

use oxitone_core::{Beat, OxitoneError};

use super::event_ids::{CHAN_TYPE_AUDIO_CLIP, CHAN_TYPE_AUTOMATION, CHAN_TYPE_LAYER};
use super::notes::decode_step_dots;
use super::raw::RawFlpProject;
use crate::diagnostics::DiagnosticCollector;
use crate::ir::timing::ticks_to_beat;
use crate::ir::*;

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
    let mut visited = BTreeSet::new();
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
