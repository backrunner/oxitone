//! Pattern mapping: single-channel leaf `Pattern` vs multi-channel Composite `Pattern.parts`.

use std::collections::BTreeMap;

use oxitone_core::wire::{NoteSpec, PatternPartSpec, PatternSpec};
use oxitone_core::{Beat, OxitoneError};

use super::channels::PlayableChannel;
use crate::diagnostics::DiagnosticCollector;
use crate::ir::ImportedProject;

/// Mapped patterns plus lookup metadata for Playlist clips and TS emitter.
#[derive(Debug)]
pub struct MappedPatterns {
    pub patterns: Vec<PatternSpec>,
    /// Source pattern index -> root Oxitone `pattern_id` (leaf or composite).
    pub root_ids: BTreeMap<usize, String>,
    /// If a root pattern is a single-channel leaf, records its bound Oxitone `channel_id`.
    pub leaf_channel_ids: BTreeMap<String, String>,
}

/// Convert all `ImportedPattern` entries into Oxitone leaf and composite `PatternSpec`s.
pub(super) fn map_patterns(
    project: &ImportedProject,
    channels: &BTreeMap<usize, PlayableChannel>,
    diagnostics: &mut DiagnosticCollector,
) -> Result<MappedPatterns, OxitoneError> {
    let mut patterns = Vec::new();
    let mut root_ids = BTreeMap::new();
    let mut leaf_channel_ids = BTreeMap::new();

    for pat in &project.patterns {
        let mut grouped: BTreeMap<String, Vec<NoteSpec>> = BTreeMap::new();
        let mut folded = 0usize;
        for note in &pat.notes {
            let Some(channel) = channels.get(&note.channel_index) else {
                diagnostics.warn(
                    "IMPORT_NOTE_ORPHAN_CHANNEL",
                    format!(
                        "pattern {} has note targeting non-playable channel {}; skipped",
                        pat.source_index, note.channel_index
                    ),
                    Some(format!("patterns[{}]", pat.source_index)),
                );
                continue;
            };
            let sounding = i16::from(note.pitch) + channel.transpose;
            let pitch = fold_to_midi(sounding);
            folded += usize::from(i16::from(pitch) != sounding);
            grouped
                .entry(channel.id.clone())
                .or_default()
                .push(NoteSpec {
                    id: None,
                    pitch,
                    start: note.start,
                    duration: note.duration,
                    velocity: note.velocity.clamp(0.0, 1.0),
                    off_velocity: note.off_velocity.map(|v| v.clamp(0.0, 1.0)),
                    chance: None,
                    voice: None,
                    tags: None,
                    origin_key: None,
                });
        }

        if folded > 0 {
            diagnostics.warn(
                "IMPORT_NOTE_RANGE_FOLDED",
                format!(
                    "pattern {} has {folded} note(s) outside the MIDI range; moved by octaves",
                    pat.source_index
                ),
                Some(format!("patterns[{}]", pat.source_index)),
            );
        }

        for notes in grouped.values_mut() {
            notes.sort_by(|a, b| {
                a.start
                    .to_f64()
                    .total_cmp(&b.start.to_f64())
                    .then_with(|| a.pitch.cmp(&b.pitch))
            });
        }

        let root_id = format!("pat_{:04}", pat.source_index);
        let root_name = pat
            .name
            .clone()
            .unwrap_or_else(|| format!("Pattern {}", pat.source_index));

        if grouped.is_empty() {
            patterns.push(PatternSpec {
                id: root_id.clone(),
                name: Some(root_name),
                length_beats: ensure_positive_beat(pat.length_beats)?,
                notes: Vec::new(),
                parts: None,
            });
            root_ids.insert(pat.source_index, root_id);
        } else if grouped.len() == 1 {
            let (ch_id, notes) = grouped.into_iter().next().expect("len == 1");
            let len = pattern_length_for(&notes, pat.length_beats)?;
            patterns.push(PatternSpec {
                id: root_id.clone(),
                name: Some(root_name),
                length_beats: len,
                notes,
                parts: None,
            });
            leaf_channel_ids.insert(root_id.clone(), ch_id);
            root_ids.insert(pat.source_index, root_id);
        } else {
            let mut parts = Vec::with_capacity(grouped.len());
            let mut root_len = ensure_positive_beat(pat.length_beats)?;
            let mut leaf_specs = Vec::with_capacity(grouped.len());
            for (part_idx, (ch_id, notes)) in grouped.into_iter().enumerate() {
                if parts.len() >= 256 {
                    diagnostics.warn(
                        "IMPORT_PATTERN_PART_LIMIT",
                        format!(
                            "pattern {} exceeded Oxitone 256-part composite limit; remaining channels truncated",
                            pat.source_index
                        ),
                        Some(format!("patterns[{}]", pat.source_index)),
                    );
                    break;
                }
                let leaf_len = pattern_length_for(&notes, pat.length_beats)?;
                if leaf_len.to_f64() > root_len.to_f64() {
                    root_len = leaf_len;
                }
                let leaf_id = format!("pat_{:04}_p{:03}", pat.source_index, part_idx + 1);
                leaf_specs.push(PatternSpec {
                    id: leaf_id.clone(),
                    name: Some(format!("{root_name} ({ch_id})")),
                    length_beats: leaf_len,
                    notes,
                    parts: None,
                });
                parts.push(PatternPartSpec {
                    channel_id: ch_id,
                    pattern_id: leaf_id,
                });
            }
            patterns.extend(leaf_specs);
            patterns.push(PatternSpec {
                id: root_id.clone(),
                name: Some(root_name),
                length_beats: root_len,
                notes: Vec::new(),
                parts: Some(parts),
            });
            root_ids.insert(pat.source_index, root_id);
        }
    }

    Ok(MappedPatterns {
        patterns,
        root_ids,
        leaf_channel_ids,
    })
}

/// `pitch`, moved by octaves into `0..=127` if it is outside.
fn fold_to_midi(pitch: i16) -> u8 {
    const TOP_OCTAVE: i16 = 116;
    match pitch {
        0..=127 => pitch as u8,
        ..0 => pitch.rem_euclid(12) as u8,
        _ => (TOP_OCTAVE + (pitch - TOP_OCTAVE) % 12) as u8,
    }
}

fn ensure_positive_beat(beat: Beat) -> Result<Beat, OxitoneError> {
    if beat.numerator() == 0 {
        Beat::new(1, 1)
    } else {
        Ok(beat)
    }
}

fn pattern_length_for(notes: &[NoteSpec], declared: Beat) -> Result<Beat, OxitoneError> {
    let mut best = ensure_positive_beat(declared)?;
    for note in notes {
        // Oxitone requires every note start < pattern length; keep root >= max(start + duration).
        let end = note.start.checked_add(note.duration)?;
        if end.to_f64() > best.to_f64() {
            best = end;
        }
    }
    Ok(best)
}
