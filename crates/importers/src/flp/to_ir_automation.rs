//! Automation lane and starting tempo normalization from [`RawFlpProject`].

use std::collections::BTreeSet;

use oxitone_core::{Beat, OxitoneError};

use super::automation::{map_curve_mode, resolve_link_target};
use super::mixer::{FL_FADER, MIXER_FADER_TOP};
use super::raw::RawFlpProject;
use crate::diagnostics::DiagnosticCollector;
use crate::ir::*;

/// Full scale of an automation clip's MIN and MAX knobs.
const AUTOMATION_RANGE_SCALE: u32 = 12_800;
/// Range of the FL tempo control; automation moves through it linearly.
const TEMPO_CONTROL_MIN_BPM: f64 = 10.0;
const TEMPO_CONTROL_MAX_BPM: f64 = 522.0;

pub(crate) fn build_automation_lanes(
    raw: &RawFlpProject,
    diagnostics: &mut DiagnosticCollector,
) -> Result<Vec<ImportedAutomationLane>, OxitoneError> {
    let mut lanes = Vec::new();
    for (&ch_idx, data) in &raw.automation_clips {
        let name = raw
            .channels
            .get(&ch_idx)
            .map(|c| c.resolved_name())
            .unwrap_or_else(|| format!("Automation {}", ch_idx + 1));
        let target = raw
            .automation_links
            .iter()
            .find(|l| l.channel_index == ch_idx)
            .map(resolve_link_target)
            .unwrap_or_else(|| {
                ImportedAutomationTarget::Unresolved(format!("channel[{ch_idx}] (unlinked)"))
            });
        let (min_value, max_value) = output_range(raw, ch_idx, &target);
        let fader = matches!(
            target,
            ImportedAutomationTarget::ChannelLevel(_)
                | ImportedAutomationTarget::MixerLevel(_)
                | ImportedAutomationTarget::MixerSend { .. }
        )
        .then_some(FL_FADER);
        let mut points = Vec::with_capacity(data.points.len());
        let mut approx_count = 0usize;
        for (idx, pt) in data.points.iter().enumerate() {
            // FL keeps a segment's shape on the point that ends it, the IR on the one that starts it.
            let (mode, approx) = data
                .points
                .get(idx + 1)
                .map_or((ImportedCurveMode::Linear, false), |end| {
                    map_curve_mode(end.mode, end.tension)
                });
            if approx {
                approx_count += 1;
            }
            points.push(ImportedAutomationPoint {
                beat: Beat::from_f64(pt.beat_offset.max(0.0))?,
                value: pt.value.clamp(0.0, 1.0),
                mode,
            });
        }
        if approx_count > 0 {
            diagnostics.info(
                "FLP_AUTOMATION_APPROXIMATED",
                format!(
                    "automation clip {name:?} contained {approx_count} specialized FL curve segment(s) approximated cleanly"
                ),
                Some(format!("channels[{ch_idx}]")),
            );
        }
        lanes.push(ImportedAutomationLane {
            source_channel_index: ch_idx,
            name,
            target,
            points,
            min_value,
            max_value,
            fader,
        });
    }
    Ok(lanes)
}

/// Values a clip outputs at point values 0 and 1 (see [`ImportedAutomationLane`]).
fn output_range(
    raw: &RawFlpProject,
    channel_index: usize,
    target: &ImportedAutomationTarget,
) -> (f64, f64) {
    let (min, max) = raw
        .channels
        .get(&channel_index)
        .and_then(|channel| channel.automation_range)
        .unwrap_or((0, AUTOMATION_RANGE_SCALE));
    let scale = |knob: u32| {
        let fraction =
            f64::from(knob.min(AUTOMATION_RANGE_SCALE)) / f64::from(AUTOMATION_RANGE_SCALE);
        match target {
            ImportedAutomationTarget::ProjectTempo => {
                TEMPO_CONTROL_MIN_BPM + (TEMPO_CONTROL_MAX_BPM - TEMPO_CONTROL_MIN_BPM) * fraction
            }
            ImportedAutomationTarget::MixerLevel(_)
            | ImportedAutomationTarget::MixerSend { .. } => MIXER_FADER_TOP * fraction,
            _ => fraction,
        }
    };
    (scale(min), scale(max))
}

/// Whether a clip that plays puts `lane` in the song.
fn is_placed(lane: &ImportedAutomationLane, tracks: &[ImportedTrack]) -> bool {
    tracks
        .iter()
        .filter(|track| !track.mute)
        .flat_map(|track| &track.automation_clips)
        .any(|clip| clip.enabled && clip.automation_channel_index == lane.source_channel_index)
}

/// `(source, destination)` inserts of the sends that clips in the song drive.
pub(crate) fn automated_sends(
    lanes: &[ImportedAutomationLane],
    tracks: &[ImportedTrack],
) -> BTreeSet<(usize, usize)> {
    lanes
        .iter()
        .filter(|lane| is_placed(lane, tracks))
        .filter_map(|lane| match lane.target {
            ImportedAutomationTarget::MixerSend {
                source_bus,
                target_bus,
            } => Some((source_bus, target_bus)),
            _ => None,
        })
        .collect()
}

/// Tempo at the start of the song. The saved tempo is wherever playback left the knob once clips
/// drive it, so those songs start at the value FL resets the control to.
pub(crate) fn starting_bpm(
    raw: &RawFlpProject,
    lanes: &[ImportedAutomationLane],
    tracks: &[ImportedTrack],
) -> f64 {
    let automated = lanes
        .iter()
        .filter(|lane| lane.target == ImportedAutomationTarget::ProjectTempo)
        .any(|lane| is_placed(lane, tracks));
    raw.initial_bpm.filter(|_| automated).unwrap_or(raw.bpm)
}
