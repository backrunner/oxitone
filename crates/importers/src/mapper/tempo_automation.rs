//! Tempo automation: all source tempo clips share Oxitone's single tempo lane, whose 0..1 values
//! are logarithmic in BPM while imported curves are not.

use std::collections::BTreeMap;

use oxitone_core::wire::{AutomationClipSpec, AutomationPoint, AutomationSourceSpec};
use oxitone_core::{Beat, OxitoneError};
use oxitone_transport::{TEMPO_MAX_BPM, TEMPO_MIN_BPM};

use super::automation::clip_duration;
use super::automation_curve::{output_points, source_from_points};
use super::lane_scale::LaneScale;
use crate::diagnostics::DiagnosticCollector;
use crate::ir::{ImportedAutomationClip, ImportedAutomationTarget, ImportedProject};

/// The project's tempo lane and where each source channel's curve starts inside it.
pub(super) struct TempoLane {
    pub name: String,
    pub source: AutomationSourceSpec,
    pub offsets: BTreeMap<usize, Beat>,
}

/// Lay the curves of every placed tempo channel one after another in one lane.
pub(super) fn merge_tempo_lanes(
    project: &ImportedProject,
    diagnostics: &mut DiagnosticCollector,
) -> Result<Option<TempoLane>, OxitoneError> {
    let mut points: Vec<AutomationPoint> = Vec::new();
    let mut offsets = BTreeMap::new();
    let mut names = Vec::new();
    let mut base = Beat::ZERO;
    for lane in &project.automation_lanes {
        if lane.target != ImportedAutomationTarget::ProjectTempo {
            continue;
        }
        let clips = || {
            project
                .tracks
                .iter()
                .flat_map(|track| &track.automation_clips)
                .filter(|clip| clip.automation_channel_index == lane.source_channel_index)
        };
        let curve = output_points(lane)?;
        let (Some(first), Some(last), Some(_)) = (curve.first(), curve.last(), clips().next())
        else {
            continue;
        };
        if curve
            .iter()
            .any(|point| !(TEMPO_MIN_BPM..=TEMPO_MAX_BPM).contains(&point.value))
        {
            diagnostics.warn(
                "IMPORT_TEMPO_CLAMPED",
                format!(
                    "tempo automation {:?} leaves Oxitone's {TEMPO_MIN_BPM}..{TEMPO_MAX_BPM} BPM range; clamped",
                    lane.name
                ),
                Some(format!("channels[{}]", lane.source_channel_index)),
            );
        }
        if first.beat.numerator() > 0 {
            points.push(LaneScale::Tempo.held_point(base, first.value));
        }
        LaneScale::Tempo.push_curve(&curve, base, &mut points)?;

        let mut end = last.beat.to_f64();
        for clip in clips() {
            end = end.max(source_end(clip)?);
        }
        offsets.insert(lane.source_channel_index, base);
        names.push(lane.name.clone());
        // The gap keeps the next curve out of reach of a clip that outlasts this one.
        base = base.checked_add(Beat::new(end.ceil() as i64 + 1, 1)?)?;
    }
    Ok((!offsets.is_empty()).then(|| TempoLane {
        name: if names.len() == 1 {
            names.remove(0)
        } else {
            "Tempo".to_string()
        },
        source: source_from_points(points),
        offsets,
    }))
}

fn source_end(clip: &ImportedAutomationClip) -> Result<f64, OxitoneError> {
    let offset = clip.source_offset_beats.unwrap_or(Beat::ZERO);
    Ok(offset.to_f64() + clip_duration(clip)?.to_f64())
}

/// Enforce Oxitone's non-overlapping tempo clip rule: a later clip takes over from an earlier one.
/// `clips` pairs each clip with whether it is audible; silent clips neither trim nor get trimmed.
pub(super) fn trim_overlaps(
    mut clips: Vec<(AutomationClipSpec, bool)>,
    diagnostics: &mut DiagnosticCollector,
) -> Result<Vec<AutomationClipSpec>, OxitoneError> {
    clips.sort_by(|(a, _), (b, _)| a.start_beat.to_f64().total_cmp(&b.start_beat.to_f64()));
    let mut out: Vec<AutomationClipSpec> = Vec::with_capacity(clips.len());
    let mut previous: Option<usize> = None;
    for (clip, audible) in clips {
        if audible {
            if let Some(prev) = previous.map(|index| &mut out[index]) {
                let duration = prev.duration_beats.unwrap_or(Beat::ZERO);
                let end = prev.start_beat.checked_add(duration)?;
                if end.to_f64() > clip.start_beat.to_f64() {
                    if clip.start_beat.to_f64() > prev.start_beat.to_f64() {
                        prev.duration_beats = Some(clip.start_beat.checked_sub(prev.start_beat)?);
                    } else {
                        prev.enabled = Some(false);
                    }
                    diagnostics.warn(
                        "IMPORT_TEMPO_OVERLAP_TRIMMED",
                        "trimmed overlapping Playlist tempo automation clip to satisfy Oxitone TempoAutomationConflict rule",
                        Some("automation.tempo".to_string()),
                    );
                }
            }
            previous = Some(out.len());
        }
        out.push(clip);
    }
    Ok(out)
}
