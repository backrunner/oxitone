//! Playlist mapping: Tracks, PatternClips, SampleClips, AudioClip carrier binding, and fallback.

use std::collections::{BTreeMap, BTreeSet};

use oxitone_core::wire::{PatternClipSpec, SampleClipSpec, TempoSync, TrackSpec};
use oxitone_core::Beat;

use super::patterns::MappedPatterns;
use super::sample_timing::SampleTiming;
use super::samples::ImportedSampleTable;
use crate::diagnostics::DiagnosticCollector;
use crate::ir::ImportedProject;

/// Mapped playlist tracks and clips plus source track index -> Oxitone `track_id`.
#[derive(Debug)]
pub struct MappedPlaylist {
    pub tracks: Vec<TrackSpec>,
    pub pattern_clips: Vec<PatternClipSpec>,
    pub sample_clips: Vec<SampleClipSpec>,
    pub track_ids: BTreeMap<usize, String>,
    /// Start, length and pitch of each sample clip, in `sample_clips` order.
    pub sample_timings: Vec<SampleTiming>,
}

/// Convert IR playlist tracks and clips into Oxitone `TrackSpec`, `PatternClipSpec`, and `SampleClipSpec`.
pub fn map_playlist(
    project: &ImportedProject,
    patterns: &mut MappedPatterns,
    samples: &ImportedSampleTable,
    audio_clip_channel_ids: &BTreeMap<usize, String>,
    diagnostics: &mut DiagnosticCollector,
) -> MappedPlaylist {
    let mut tracks = Vec::new();
    let mut pattern_clips = Vec::new();
    let mut sample_clips = Vec::new();
    let mut sample_timings = Vec::new();
    let mut track_ids = BTreeMap::new();
    let mut next_pat_clip = 1usize;
    let mut next_smp_clip = 1usize;

    for ir_track in &project.tracks {
        let track_id = format!("trk_{:03}", ir_track.source_index + 1);
        track_ids.insert(ir_track.source_index, track_id.clone());

        let mut leaf_channels: BTreeSet<String> = BTreeSet::new();
        for clip in &ir_track.pattern_clips {
            if let Some(pat_id) = patterns.root_ids.get(&clip.pattern_source_index) {
                if let Some(ch_id) = patterns.leaf_channel_ids.get(pat_id) {
                    leaf_channels.insert(ch_id.clone());
                }
            }
        }
        let mut bound_channels: Vec<String> = Vec::new();
        let mut bound_set: BTreeSet<String> = BTreeSet::new();
        let sample_carrier_channels: BTreeSet<&String> = ir_track
            .sample_clips
            .iter()
            .filter_map(|c| {
                samples
                    .channel_sample_ids
                    .contains_key(&c.channel_source_index)
                    .then(|| audio_clip_channel_ids.get(&c.channel_source_index))
                    .flatten()
            })
            .collect();
        // Promote leaf patterns to 1-part composite patterns whenever multiple leaf channels share a
        // track OR when the track also binds SampleClip carrier channels distinct from the leaf.
        let needs_promotion = leaf_channels.len() > 1
            || (!leaf_channels.is_empty()
                && sample_carrier_channels
                    .iter()
                    .any(|ch| !leaf_channels.contains(*ch)));

        let mut pat_clip_ids = Vec::new();
        for clip in &ir_track.pattern_clips {
            let Some(mut pat_id) = patterns.root_ids.get(&clip.pattern_source_index).cloned()
            else {
                continue;
            };
            if needs_promotion {
                pat_id = promote_leaf_to_composite(&pat_id, patterns);
            } else if let Some(ch_id) = patterns.leaf_channel_ids.get(&pat_id) {
                if bound_set.insert(ch_id.clone()) {
                    bound_channels.push(ch_id.clone());
                }
            }
            let clip_id = format!("pcl_{next_pat_clip:04}");
            next_pat_clip += 1;
            pat_clip_ids.push(clip_id.clone());
            pattern_clips.push(PatternClipSpec {
                id: clip_id,
                pattern_id: pat_id,
                track_id: track_id.clone(),
                start_beat: clip.start_beat,
                duration_beats: clip.duration_beats.filter(|d| d.numerator() > 0),
                source_offset_beats: clip.source_offset_beats.filter(|o| o.numerator() > 0),
                loop_count: None,
                last_beat: None,
                transpose: None,
                velocity_scale: None,
                probability: None,
                source_seed: None,
                enabled: if clip.enabled { None } else { Some(false) },
            });
        }

        let mut smp_clip_ids = Vec::new();
        for clip in &ir_track.sample_clips {
            let Some(sample_id) = samples.channel_sample_ids.get(&clip.channel_source_index) else {
                diagnostics.warn(
                    "IMPORT_AUDIO_CLIP_SKIPPED",
                    format!(
                        "audio clip for channel {} skipped because its audio sample could not be loaded",
                        clip.channel_source_index
                    ),
                    Some(format!("tracks[{}]", ir_track.source_index)),
                );
                continue;
            };
            if let Some(carrier_ch_id) = audio_clip_channel_ids.get(&clip.channel_source_index) {
                if bound_set.insert(carrier_ch_id.clone()) {
                    bound_channels.push(carrier_ch_id.clone());
                }
            }
            let clip_id = format!("scl_{next_smp_clip:04}");
            next_smp_clip += 1;
            smp_clip_ids.push(clip_id.clone());
            sample_timings.push(SampleTiming {
                trim_seconds: clip.source_offset_seconds.filter(|s| *s > 0.0),
                stretch: clip.stretch,
            });
            sample_clips.push(SampleClipSpec {
                id: clip_id,
                sample_id: sample_id.clone(),
                track_id: track_id.clone(),
                start_beat: clip.start_beat,
                duration_beats: clip.duration_beats.filter(|d| d.numerator() > 0),
                source_offset_beats: None,
                gain: Some(clip.gain.clamp(0.0, 2.0)),
                pan: Some(clip.pan.clamp(-1.0, 1.0)),
                rate: None,
                loop_spec: None,
                tempo_sync: Some(TempoSync::Off),
                stretch_algorithm: None,
                enabled: if clip.enabled { None } else { Some(false) },
            });
        }

        tracks.push(TrackSpec {
            id: track_id,
            name: ir_track
                .name
                .clone()
                .or_else(|| Some(format!("Track {}", ir_track.source_index + 1))),
            channel_ids: bound_channels,
            tempo: None,
            pattern_clip_ids: pat_clip_ids,
            sample_clip_ids: smp_clip_ids,
            enabled: None,
            mute: if ir_track.mute { Some(true) } else { None },
            solo: None,
            midi_channel: None,
        });
    }

    // Pattern-mode fallback: if FL project has patterns with notes but an empty Playlist,
    // place the first non-empty pattern at beat 0 so the imported project is immediately audible.
    if pattern_clips.is_empty() && sample_clips.is_empty() {
        if let Some((&src_idx, root_id)) = patterns.root_ids.iter().find(|(_, id)| {
            patterns
                .patterns
                .iter()
                .find(|p| &p.id == *id)
                .is_some_and(|p| {
                    !p.notes.is_empty() || p.parts.as_ref().is_some_and(|ps| !ps.is_empty())
                })
        }) {
            let track_id = "trk_001".to_string();
            let clip_id = "pcl_0001".to_string();
            let channel_ids = patterns
                .leaf_channel_ids
                .get(root_id)
                .cloned()
                .into_iter()
                .collect();
            pattern_clips.push(PatternClipSpec {
                id: clip_id.clone(),
                pattern_id: root_id.clone(),
                track_id: track_id.clone(),
                start_beat: Beat::ZERO,
                duration_beats: None,
                source_offset_beats: None,
                loop_count: None,
                last_beat: None,
                transpose: None,
                velocity_scale: None,
                probability: None,
                source_seed: None,
                enabled: None,
            });
            tracks.push(TrackSpec {
                id: track_id,
                name: Some("Pattern Arrangement".to_string()),
                channel_ids,
                tempo: None,
                pattern_clip_ids: vec![clip_id],
                sample_clip_ids: Vec::new(),
                enabled: None,
                mute: None,
                solo: None,
                midi_channel: None,
            });
            diagnostics.info(
                "IMPORT_PATTERN_MODE_FALLBACK",
                format!(
                    "source playlist was empty; placed pattern {src_idx} at bar 1 beat 0 on default track"
                ),
                None,
            );
        }
    }

    MappedPlaylist {
        tracks,
        pattern_clips,
        sample_clips,
        track_ids,
        sample_timings,
    }
}

fn promote_leaf_to_composite(pat_id: &str, patterns: &mut MappedPatterns) -> String {
    let Some(ch_id) = patterns.leaf_channel_ids.remove(pat_id) else {
        return pat_id.to_string();
    };
    let Some(pos) = patterns.patterns.iter().position(|p| p.id == pat_id) else {
        return pat_id.to_string();
    };
    let leaf_id = format!("{pat_id}_leaf");
    let mut leaf = patterns.patterns[pos].clone();
    leaf.id = leaf_id.clone();
    let composite = oxitone_core::wire::PatternSpec {
        id: pat_id.to_string(),
        name: leaf.name.clone(),
        length_beats: leaf.length_beats,
        notes: Vec::new(),
        parts: Some(vec![oxitone_core::wire::PatternPartSpec {
            channel_id: ch_id,
            pattern_id: leaf_id,
        }]),
    };
    patterns.patterns[pos] = leaf;
    patterns.patterns.push(composite);
    pat_id.to_string()
}
