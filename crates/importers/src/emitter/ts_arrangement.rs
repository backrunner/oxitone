//! Emits `src/arrangement.ts` (Playlist Tracks, PatternClip placements, and SampleClip placements).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use oxitone_core::wire::{PatternClipSpec, SampleClipSpec, TempoSync};
use oxitone_core::Beat;

use super::identifiers::{ts_string, IdentifierScope};
use crate::ir::timing::{format_beat_ts, format_f64_ts};
use crate::mapper::MappedProject;

/// Generated `src/arrangement.ts` source + track variable names (needed by `automation.ts`).
pub struct ArrangementEmitPlan {
    pub source: String,
    pub track_vars: BTreeMap<String, String>,
}

pub fn render_arrangement_ts(
    mapped: &MappedProject,
    channel_vars: &BTreeMap<String, String>,
    sample_vars: &BTreeMap<String, String>,
    pattern_vars: &BTreeMap<String, String>,
) -> ArrangementEmitPlan {
    let mut scope = IdentifierScope::new();
    let mut track_vars = BTreeMap::new();
    for track in &mapped.snapshot.tracks {
        let label = track.name.as_deref().unwrap_or("track");
        track_vars.insert(track.id.clone(), scope.alloc(label, "track"));
    }

    let pat_clips_by_id: BTreeMap<&str, &PatternClipSpec> = mapped
        .snapshot
        .pattern_clips
        .iter()
        .map(|c| (c.id.as_str(), c))
        .collect();
    let smp_clips_by_id: BTreeMap<&str, &SampleClipSpec> = mapped
        .snapshot
        .sample_clips
        .iter()
        .map(|c| (c.id.as_str(), c))
        .collect();

    let (ts_num, ts_den) = mapped
        .snapshot
        .time_signature_map
        .first()
        .map_or((4, 4), |s| (s.numerator, s.denominator));
    let beats_per_bar = (u64::from(ts_num) * 4) / u64::from(ts_den);

    let mut out = String::new();
    out.push_str("import type { Project, Track } from \"oxitone\";\n");
    out.push_str("import type { ProjectChannels, ProjectSamples } from \"./channels.js\";\n");
    out.push_str("import type { ProjectPatterns } from \"./patterns/index.js\";\n\n");

    out.push_str("export interface ProjectTracks {\n");
    for track in &mapped.snapshot.tracks {
        let _ = writeln!(out, "  {}: Track;", track_vars[&track.id]);
    }
    out.push_str("}\n\n");
    out.push_str(
        "export function arrangeProject(\n  project: Project,\n  channels: ProjectChannels,\n  samples: ProjectSamples,\n  patterns: ProjectPatterns,\n): ProjectTracks {\n",
    );
    if mapped.snapshot.tracks.is_empty() {
        out.push_str("  void project;\n");
    }
    if !mapped
        .snapshot
        .tracks
        .iter()
        .any(|t| !t.channel_ids.is_empty())
    {
        out.push_str("  void channels;\n");
    }
    if mapped.snapshot.sample_clips.is_empty() {
        out.push_str("  void samples;\n");
    }
    if mapped.snapshot.pattern_clips.is_empty() {
        out.push_str("  void patterns;\n");
    }

    for track in &mapped.snapshot.tracks {
        let var = &track_vars[&track.id];
        let name_arg = track.name.as_deref().map(ts_string).unwrap_or_default();
        let _ = writeln!(out, "  const {var} = project.addTrack({name_arg});");
        if track.mute == Some(true) {
            let _ = writeln!(out, "  {var}.mute = true;");
        }
        for ch_id in &track.channel_ids {
            if let Some(ch_var) = channel_vars.get(ch_id) {
                let _ = writeln!(out, "  {var}.use(channels.{ch_var});");
            }
        }
        for (idx, clip_id) in track.pattern_clip_ids.iter().enumerate() {
            let Some(clip) = pat_clips_by_id.get(clip_id.as_str()).copied() else {
                continue;
            };
            let Some(pat_var) = pattern_vars.get(&clip.pattern_id) else {
                continue;
            };
            let pos = format_bar_beat_ts(clip.start_beat, beats_per_bar);
            let needs_var = clip.duration_beats.is_some()
                || clip.source_offset_beats.is_some()
                || clip.enabled == Some(false);
            if needs_var {
                let cvar = format!("{var}Clip{}", idx + 1);
                let _ = writeln!(
                    out,
                    "  const {cvar} = {var}.pattern(patterns.{pat_var}).at({pos});"
                );
                if let Some(dur) = clip.duration_beats {
                    let _ = writeln!(out, "  {cvar}.durationBeats = {};", format_beat_ts(dur));
                }
                if let Some(off) = clip.source_offset_beats {
                    let _ = writeln!(out, "  {cvar}.sourceOffsetBeats = {};", format_beat_ts(off));
                }
                if clip.enabled == Some(false) {
                    let _ = writeln!(out, "  {cvar}.enabled(false);");
                }
            } else {
                let _ = writeln!(out, "  {var}.pattern(patterns.{pat_var}).at({pos});");
            }
        }
        for (idx, clip_id) in track.sample_clip_ids.iter().enumerate() {
            let Some(clip) = smp_clips_by_id.get(clip_id.as_str()).copied() else {
                continue;
            };
            let Some(smp_var) = sample_vars.get(&clip.sample_id) else {
                continue;
            };
            let pos = format_bar_beat_ts(clip.start_beat, beats_per_bar);
            let mut opts = Vec::new();
            if let Some(dur) = clip.duration_beats {
                opts.push(format!("durationBeats: {}", format_beat_ts(dur)));
            }
            if let Some(gain) = clip.gain {
                if (gain - 1.0).abs() > 1e-6 {
                    opts.push(format!("gain: {}", format_f64_ts(gain)));
                }
            }
            if let Some(pan) = clip.pan {
                if pan.abs() > 1e-6 {
                    opts.push(format!("pan: {}", format_f64_ts(pan)));
                }
            }
            if let Some(sync) = clip.tempo_sync {
                if sync != TempoSync::Off {
                    let s = match sync {
                        TempoSync::Stretch => "stretch",
                        TempoSync::Repitch => "repitch",
                        TempoSync::Off => "off",
                    };
                    opts.push(format!("tempoSync: {}", ts_string(s)));
                }
            }
            if clip.enabled == Some(false) {
                opts.push("enabled: false".to_string());
            }
            let opts_arg = if opts.is_empty() {
                String::new()
            } else {
                format!(", {{ {} }}", opts.join(", "))
            };
            if let Some(off) = clip.source_offset_beats {
                let svar = format!("{var}Audio{}", idx + 1);
                let _ = writeln!(
                    out,
                    "  const {svar} = {var}.sample(samples.{smp_var}).at({pos}{opts_arg});"
                );
                let _ = writeln!(out, "  {svar}.sourceOffsetBeats = {};", format_beat_ts(off));
            } else {
                let _ = writeln!(
                    out,
                    "  {var}.sample(samples.{smp_var}).at({pos}{opts_arg});"
                );
            }
        }
    }

    out.push_str("\n  return {\n");
    for track in &mapped.snapshot.tracks {
        let _ = writeln!(out, "    {},", track_vars[&track.id]);
    }
    out.push_str("  };\n}\n");

    ArrangementEmitPlan {
        source: out,
        track_vars,
    }
}

/// Convert an absolute `Beat` into `{ bar, beat }` guaranteed to satisfy `0 <= beat < beats_per_bar`.
fn format_bar_beat_ts(beat: Beat, beats_per_bar: u64) -> String {
    let bpb = i128::from(beats_per_bar.max(1));
    let num = i128::from(beat.numerator());
    let den = i128::from(beat.denominator());
    let bar_offset = num / (den * bpb);
    let rem_num = num - bar_offset * den * bpb;
    let bar = 1 + bar_offset;
    if rem_num == 0 {
        format!("{{ bar: {bar} }}")
    } else {
        let rem = Beat::new(rem_num as i64, beat.denominator()).unwrap_or(Beat::ZERO);
        format!("{{ bar: {bar}, beat: {} }}", format_beat_ts(rem))
    }
}
