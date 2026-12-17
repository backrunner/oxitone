//! Automation lane & Playlist AutomationClip mapping (curves, Bezier tension, Tempo overlap guard).

use std::collections::{BTreeMap, BTreeSet};

use oxitone_core::wire::{
    AutomationClipSpec, AutomationCombine, AutomationLaneSpec, AutomationPlayback, AutomationPoint,
    AutomationSourceSpec, AutomationTarget, Curve, CurveKind, MixerChannelSpec,
};
use oxitone_core::{Beat, OxitoneError};

use crate::diagnostics::DiagnosticCollector;
use crate::ir::{ImportedAutomationTarget, ImportedCurveMode, ImportedProject};

/// Mapped automation lanes and playlist clips.
#[derive(Debug, Default)]
pub struct MappedAutomation {
    pub lanes: Vec<AutomationLaneSpec>,
    pub clips: Vec<AutomationClipSpec>,
    pub lane_names: BTreeMap<String, String>,
}

/// Convert IR automation lanes & playlist placements into Oxitone Playlist automation specs.
#[allow(clippy::too_many_arguments)]
pub fn map_automation(
    project: &ImportedProject,
    project_id: &str,
    channel_ids: &BTreeMap<usize, String>,
    bus_ids: &BTreeMap<usize, String>,
    mixer_buses: &[MixerChannelSpec],
    track_ids: &BTreeMap<usize, String>,
    diagnostics: &mut DiagnosticCollector,
) -> Result<MappedAutomation, OxitoneError> {
    let mut result = MappedAutomation::default();
    let mut lane_by_src_ch: BTreeMap<usize, (String, bool)> = BTreeMap::new();
    let mut target_counts: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut next_lane = 1usize;
    let active_sends: BTreeSet<(String, String)> = mixer_buses
        .iter()
        .flat_map(|bus| {
            bus.sends
                .iter()
                .filter(|s| s.sidechain != Some(true))
                .map(|s| (bus.id.clone(), s.destination_id.clone()))
        })
        .collect();

    for ir_lane in &project.automation_lanes {
        let Some(target) = resolve_target(
            &ir_lane.target,
            project_id,
            channel_ids,
            bus_ids,
            &active_sends,
        ) else {
            diagnostics.warn(
                "IMPORT_AUTOMATION_TARGET_UNMAPPED",
                format!(
                    "automation clip {:?} targets unsupported or unresolved parameter {:?}; skipped",
                    ir_lane.name, ir_lane.target
                ),
                Some(format!("channels[{}]", ir_lane.source_channel_index)),
            );
            continue;
        };
        let is_tempo = target.entity_id == project_id && target.parameter_id == "tempo";
        let target_key = (target.entity_id.clone(), target.parameter_id.clone());
        let count = target_counts.entry(target_key).or_insert(0);
        *count += 1;
        if is_tempo && *count > 1 {
            diagnostics.warn(
                "IMPORT_TEMPO_LANE_DUPLICATE",
                format!(
                    "multiple tempo automation lanes found; skipping duplicate {:?}",
                    ir_lane.name
                ),
                Some(format!("channels[{}]", ir_lane.source_channel_index)),
            );
            continue;
        }

        let source = build_curve_source(&ir_lane.points);
        let lane_id = format!("{}{next_lane:04}", oxitone_core::id::prefixes::AUTOMATION);
        next_lane += 1;

        result
            .lane_names
            .insert(lane_id.clone(), ir_lane.name.clone());
        result.lanes.push(AutomationLaneSpec {
            priority: None,
            playback: Some(AutomationPlayback::Playlist),
            id: lane_id.clone(),
            target,
            source,
            combine: None,
            loop_spec: None,
            last_beat: None,
        });
        lane_by_src_ch.insert(ir_lane.source_channel_index, (lane_id, is_tempo));
    }

    // If multiple non-tempo lanes target the same parameter, set explicit `combine: Replace`
    // with distinct priorities so Oxitone graph validation accepts them cleanly.
    let mut seen_per_target: BTreeMap<(String, String), u32> = BTreeMap::new();
    for lane in &mut result.lanes {
        let key = (
            lane.target.entity_id.clone(),
            lane.target.parameter_id.clone(),
        );
        let total = target_counts.get(&key).copied().unwrap_or(1);
        if total > 1 {
            let prio = seen_per_target.entry(key).or_insert(0);
            lane.priority = Some(*prio);
            lane.combine = Some(AutomationCombine::Replace);
            *prio += 1;
        }
    }

    let mut next_clip = 1usize;
    let mut tempo_clips: Vec<AutomationClipSpec> = Vec::new();
    for ir_track in &project.tracks {
        let Some(track_id) = track_ids.get(&ir_track.source_index) else {
            continue;
        };
        for ir_clip in &ir_track.automation_clips {
            let Some((lane_id, is_tempo)) = lane_by_src_ch.get(&ir_clip.automation_channel_index)
            else {
                continue;
            };
            let clip_id = format!("acl_{next_clip:04}");
            next_clip += 1;
            let spec = AutomationClipSpec {
                id: clip_id,
                lane_id: lane_id.clone(),
                track_id: track_id.clone(),
                start_beat: ir_clip.start_beat,
                duration_beats: Some(if ir_clip.duration_beats.numerator() == 0 {
                    Beat::new(4, 1)?
                } else {
                    ir_clip.duration_beats
                }),
                source_offset_beats: ir_clip.source_offset_beats.filter(|o| o.numerator() > 0),
                enabled: if ir_clip.enabled { None } else { Some(false) },
            };
            if *is_tempo {
                tempo_clips.push(spec);
            } else {
                result.clips.push(spec);
            }
        }
    }

    // Enforce Oxitone's non-overlapping Playlist tempo clip rule (trim earlier clip before next).
    tempo_clips.sort_by(|a, b| a.start_beat.to_f64().total_cmp(&b.start_beat.to_f64()));
    let mut clean_tempo: Vec<AutomationClipSpec> = Vec::with_capacity(tempo_clips.len());
    for clip in tempo_clips {
        if clip.enabled != Some(false) {
            if let Some(prev) = clean_tempo
                .iter_mut()
                .rev()
                .find(|c| c.enabled != Some(false))
            {
                let prev_dur = prev.duration_beats.unwrap_or(Beat::ZERO);
                let prev_end = prev.start_beat.checked_add(prev_dur)?;
                if prev_end.to_f64() > clip.start_beat.to_f64() {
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
        }
        clean_tempo.push(clip);
    }
    result.clips.extend(clean_tempo);

    // Drop any playlist lane that has zero placed clips so we don't emit unused empty lanes.
    let used_lanes: std::collections::HashSet<String> =
        result.clips.iter().map(|c| c.lane_id.clone()).collect();
    result.lanes.retain(|lane| used_lanes.contains(&lane.id));

    Ok(result)
}

fn resolve_target(
    target: &ImportedAutomationTarget,
    project_id: &str,
    channel_ids: &BTreeMap<usize, String>,
    bus_ids: &BTreeMap<usize, String>,
    active_sends: &BTreeSet<(String, String)>,
) -> Option<AutomationTarget> {
    let (entity_id, parameter_id) = match target {
        ImportedAutomationTarget::ProjectTempo => (project_id.to_string(), "tempo".to_string()),
        ImportedAutomationTarget::ChannelLevel(idx) => {
            (channel_ids.get(idx)?.clone(), "level".to_string())
        }
        ImportedAutomationTarget::ChannelPan(idx) => {
            (channel_ids.get(idx)?.clone(), "pan".to_string())
        }
        ImportedAutomationTarget::ChannelMute(idx) => {
            (channel_ids.get(idx)?.clone(), "mute".to_string())
        }
        ImportedAutomationTarget::MixerLevel(idx) => {
            (bus_ids.get(idx)?.clone(), "level".to_string())
        }
        ImportedAutomationTarget::MixerBalance(idx) => {
            (bus_ids.get(idx)?.clone(), "balance".to_string())
        }
        ImportedAutomationTarget::MixerMute(idx) => (bus_ids.get(idx)?.clone(), "mute".to_string()),
        ImportedAutomationTarget::MixerSend {
            source_bus,
            target_bus,
        } => {
            if *source_bus == 0 {
                return None;
            }
            let src = bus_ids.get(source_bus)?.clone();
            if *target_bus == 0 {
                (src, "masterSendRatio".to_string())
            } else {
                let dst = bus_ids.get(target_bus)?;
                if !active_sends.contains(&(src.clone(), dst.clone())) {
                    return None;
                }
                (src, format!("send.{dst}.ratio"))
            }
        }
        ImportedAutomationTarget::Unresolved(_) => return None,
    };
    Some(AutomationTarget {
        entity_id,
        parameter_id,
        scope: None,
    })
}

fn build_curve_source(points: &[crate::ir::ImportedAutomationPoint]) -> AutomationSourceSpec {
    if points.is_empty() {
        return AutomationSourceSpec::Constant { value: 0.5 };
    }
    let mut dedup: Vec<AutomationPoint> = Vec::with_capacity(points.len());
    for pt in points {
        let curve = Some(match pt.mode {
            ImportedCurveMode::Step => Curve::Step {},
            ImportedCurveMode::Linear => Curve::Linear {},
            ImportedCurveMode::Smooth => Curve::Smooth {},
            ImportedCurveMode::Tension(t) => tension_to_bezier(t),
        });
        let value = pt.value.clamp(0.0, 1.0);
        if let Some(last) = dedup.last_mut() {
            let cmp = pt.beat.to_f64().total_cmp(&last.beat.to_f64());
            if cmp.is_eq() {
                last.value = value;
                last.curve = curve;
                continue;
            }
            if cmp.is_lt() {
                continue;
            }
        }
        dedup.push(AutomationPoint {
            beat: pt.beat,
            value,
            curve,
        });
    }
    if dedup.len() == 1 {
        return AutomationSourceSpec::Constant {
            value: dedup[0].value,
        };
    }
    AutomationSourceSpec::Curve {
        interpolation: CurveKind::Linear,
        points: dedup,
    }
}

/// Convert an FL single-curve tension (`-1.0..=1.0`) into a monotonic cubic Bezier segment.
fn tension_to_bezier(tension: f64) -> Curve {
    let t = tension.clamp(-0.95, 0.95);
    // Positive FL tension bows downward (slow start, steep finish); negative bows upward.
    let cx1 = (0.33 + 0.30 * t).clamp(0.02, 0.98);
    let cy1 = (0.33 - 0.30 * t).clamp(0.02, 0.98);
    let cx2 = (0.67 + 0.30 * t).clamp(0.02, 0.98);
    let cy2 = (0.67 - 0.30 * t).clamp(0.02, 0.98);
    Curve::Bezier {
        out: [cx1, cy1],
        r#in: [cx2, cy2],
    }
}
