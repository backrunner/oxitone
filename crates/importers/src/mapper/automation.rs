//! Automation lane & Playlist AutomationClip mapping.

use std::collections::{BTreeMap, BTreeSet};

use oxitone_core::wire::{
    AutomationClipSpec, AutomationCombine, AutomationLaneSpec, AutomationPlayback,
    AutomationTarget, MixerChannelSpec,
};
use oxitone_core::{Beat, OxitoneError};

use super::automation_curve::{curve_source, output_points, source_from_points};
use super::lane_scale::LaneScale;
use super::tempo_automation::{merge_tempo_lanes, trim_overlaps};
use crate::diagnostics::DiagnosticCollector;
use crate::ir::{ImportedAutomationClip, ImportedAutomationTarget, ImportedProject};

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
    let mut lane_by_src_ch: BTreeMap<usize, String> = BTreeMap::new();
    let tempo = merge_tempo_lanes(project, diagnostics)?;
    let mut tempo_lane_id: Option<String> = None;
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
        let (name, source) = if ir_lane.target == ImportedAutomationTarget::ProjectTempo {
            let Some(tempo) = tempo
                .as_ref()
                .filter(|lane| lane.offsets.contains_key(&ir_lane.source_channel_index))
            else {
                continue;
            };
            if let Some(id) = &tempo_lane_id {
                lane_by_src_ch.insert(ir_lane.source_channel_index, id.clone());
                continue;
            }
            (tempo.name.clone(), tempo.source.clone())
        } else {
            let curve = output_points(ir_lane)?;
            let source = match ir_lane.fader {
                Some(law) => {
                    let max_gain = max_gain(&ir_lane.target);
                    if curve.iter().any(|point| law.gain(point.value) > max_gain) {
                        diagnostics.warn(
                            "IMPORT_SEND_CLAMPED",
                            format!(
                                "automation clip {:?} turns a send above 0 dB; Oxitone sends stop there",
                                ir_lane.name
                            ),
                            Some(format!("channels[{}]", ir_lane.source_channel_index)),
                        );
                    }
                    let mut points = Vec::new();
                    LaneScale::Level { law, max_gain }.push_curve(
                        &curve,
                        Beat::ZERO,
                        &mut points,
                    )?;
                    source_from_points(points)
                }
                None => curve_source(&curve),
            };
            (ir_lane.name.clone(), source)
        };
        *target_counts
            .entry((target.entity_id.clone(), target.parameter_id.clone()))
            .or_insert(0) += 1;
        let lane_id = format!("{}{next_lane:04}", oxitone_core::id::prefixes::AUTOMATION);
        next_lane += 1;
        if ir_lane.target == ImportedAutomationTarget::ProjectTempo {
            tempo_lane_id = Some(lane_id.clone());
        }

        result.lane_names.insert(lane_id.clone(), name);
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
        lane_by_src_ch.insert(ir_lane.source_channel_index, lane_id);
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
    let mut tempo_clips: Vec<(AutomationClipSpec, bool)> = Vec::new();
    for ir_track in &project.tracks {
        let Some(track_id) = track_ids.get(&ir_track.source_index) else {
            continue;
        };
        for ir_clip in &ir_track.automation_clips {
            let Some(lane_id) = lane_by_src_ch.get(&ir_clip.automation_channel_index) else {
                continue;
            };
            let clip_id = format!("acl_{next_clip:04}");
            next_clip += 1;
            let tempo_offset = tempo
                .as_ref()
                .and_then(|lane| lane.offsets.get(&ir_clip.automation_channel_index));
            let source_offset = ir_clip
                .source_offset_beats
                .unwrap_or(Beat::ZERO)
                .checked_add(tempo_offset.copied().unwrap_or(Beat::ZERO))?;
            let spec = AutomationClipSpec {
                id: clip_id,
                lane_id: lane_id.clone(),
                track_id: track_id.clone(),
                start_beat: ir_clip.start_beat,
                duration_beats: Some(clip_duration(ir_clip)?),
                source_offset_beats: Some(source_offset).filter(|o| o.numerator() > 0),
                enabled: if ir_clip.enabled { None } else { Some(false) },
            };
            if tempo_offset.is_some() {
                tempo_clips.push((spec, ir_clip.enabled && !ir_track.mute));
            } else {
                result.clips.push(spec);
            }
        }
    }

    result
        .clips
        .extend(trim_overlaps(tempo_clips, diagnostics)?);

    // Drop any playlist lane that has zero placed clips so we don't emit unused empty lanes.
    let used_lanes: std::collections::HashSet<String> =
        result.clips.iter().map(|c| c.lane_id.clone()).collect();
    result.lanes.retain(|lane| used_lanes.contains(&lane.id));

    Ok(result)
}

/// Linear gain at lane value 1: `level` lanes reach 2, sends stop at unity.
fn max_gain(target: &ImportedAutomationTarget) -> f64 {
    match target {
        ImportedAutomationTarget::MixerSend { .. } => 1.0,
        _ => 2.0,
    }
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

/// Placed length; a source clip without one gets four beats.
pub(super) fn clip_duration(clip: &ImportedAutomationClip) -> Result<Beat, OxitoneError> {
    if clip.duration_beats.numerator() == 0 {
        Beat::new(4, 1)
    } else {
        Ok(clip.duration_beats)
    }
}
