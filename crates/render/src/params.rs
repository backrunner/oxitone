//! Host `setParameter` events (04-api-contracts.md §Wire messages:
//! `{type:'setParameter', entityId, parameterId, value, atFrame?}`). The
//! control thread validates and resolves the target at enqueue time and the
//! event queue is drained at control rate in `RenderGraph::process_block`
//! (`frame <= block start`), so offline renders driven through the graph see
//! the change; on the realtime path the event travels through the worker
//! command queue and takes effect at the ring horizon. Values are physical
//! (the plugin ABI's convention for parameter events), range-checked against
//! the target `ParameterSpec`. Channel `swing` stays automation-only:
//! dispatch reads the immutable plan value, so a runtime override could not
//! take effect and is rejected instead of silently dropped.

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::ParameterSpec;
use oxitone_graph::builtin_params::{
    find_parameter, parse_send_ratio_parameter, send_ratio_parameter, BuiltinEntityKind,
};
use oxitone_graph::topology::MASTER_MIXER_CHANNEL_ID;

use crate::bindings::RtTarget;
use crate::graph::RenderGraph;
use crate::param_index::ParamGraphView;
pub use crate::param_index::ParamTargetIndex;

/// One host parameter change (physical value; `at_frame` = absolute
/// transport frame, `None` applies at the next processed block).
#[derive(Debug, Clone, PartialEq)]
pub struct ParameterEventInput {
    pub entity_id: String,
    pub parameter_id: String,
    pub value: f64,
    pub at_frame: Option<u64>,
}

/// Resolved and validated queue entry (no ID lookups on the drain path).
pub struct QueuedParameterEvent {
    pub frame: u64,
    pub target: RtTarget,
    pub value: f64,
    /// When set, the render thread drops the event if a newer graph generation is active.
    pub generation: Option<u64>,
}

fn target_invalid(message: impl Into<String>) -> OxitoneError {
    OxitoneError::new(codes::AUTOMATION_TARGET_INVALID, message)
}

fn resolve_channel(
    view: &dyn ParamGraphView,
    channel: usize,
    parameter_id: &str,
) -> Result<(RtTarget, ParameterSpec), OxitoneError> {
    if let Some(spec) = find_parameter(BuiltinEntityKind::Channel, parameter_id) {
        let target = match parameter_id {
            "level" => RtTarget::ChannelLevel(channel),
            "pan" => RtTarget::ChannelPan(channel),
            "mute" => RtTarget::ChannelMute(channel),
            other => {
                return Err(target_invalid(format!(
                    "channel parameter {other:?} is not settable at runtime; use an automation lane"
                )))
            }
        };
        return Ok((target, spec));
    }
    let index = view
        .instrument_param_ids(channel)
        .iter()
        .position(|id| id == parameter_id)
        .ok_or_else(|| {
            target_invalid(format!(
                "channel {:?} instrument declares no parameter {parameter_id:?}",
                view.channel_id(channel)
            ))
        })?;
    let spec = &view.instrument_specs(channel)[index];
    if spec.automation == Some(false) {
        return Err(target_invalid(format!(
            "instrument parameter {parameter_id:?} is not available for runtime changes"
        )));
    }
    Ok((RtTarget::InstrumentParam { channel, index }, spec.clone()))
}

fn resolve_mixer(
    view: &dyn ParamGraphView,
    entity_id: &str,
    bus_index: usize,
    parameter_id: &str,
) -> Result<(RtTarget, ParameterSpec), OxitoneError> {
    if let Some(destination) = parse_send_ratio_parameter(parameter_id) {
        let Some((bus, send)) = view.mixer_send_index(entity_id, destination) else {
            return Err(target_invalid(format!(
                "no send from {entity_id:?} to {destination:?}"
            )));
        };
        return Ok((
            RtTarget::MixerSendRatio { bus, send },
            send_ratio_parameter(destination),
        ));
    }
    if let Some(spec) = find_parameter(BuiltinEntityKind::MixerChannel, parameter_id) {
        let target = match parameter_id {
            "level" => RtTarget::MixerLevel(bus_index),
            "balance" => RtTarget::MixerBalance(bus_index),
            "mute" => RtTarget::MixerMute(bus_index),
            "masterSendRatio" => {
                if entity_id == MASTER_MIXER_CHANNEL_ID {
                    return Err(target_invalid(
                        "masterSendRatio does not apply to the Master bus",
                    ));
                }
                RtTarget::MixerMasterSendRatio(bus_index)
            }
            other => {
                return Err(target_invalid(format!(
                    "mixer bus has no parameter {other:?}"
                )))
            }
        };
        return Ok((target, spec));
    }
    Err(target_invalid(format!(
        "mixer bus has no parameter {parameter_id:?}"
    )))
}

fn resolve_clip(
    clip: usize,
    parameter_id: &str,
) -> Result<(RtTarget, ParameterSpec), OxitoneError> {
    let spec = find_parameter(BuiltinEntityKind::SampleClip, parameter_id)
        .ok_or_else(|| target_invalid(format!("sample clip has no parameter {parameter_id:?}")))?;
    let target = match parameter_id {
        "level" => RtTarget::ClipLevel(clip),
        "tone" => RtTarget::ClipTone(clip),
        "gain" => RtTarget::ClipGain(clip),
        "pan" => RtTarget::ClipPan(clip),
        "rate" => RtTarget::ClipRate(clip),
        other => {
            return Err(target_invalid(format!(
                "sample clip has no parameter {other:?}"
            )))
        }
    };
    Ok((target, spec))
}

fn resolve_target(
    view: &dyn ParamGraphView,
    entity_id: &str,
    parameter_id: &str,
) -> Result<(RtTarget, ParameterSpec), OxitoneError> {
    if parameter_id.starts_with("insert.") {
        return view.effect_targets().resolve(entity_id, parameter_id);
    }
    if let Some(channel) = view.channel_index(entity_id) {
        return resolve_channel(view, channel, parameter_id);
    }
    if let Some(bus_index) = view.mixer_bus_index(entity_id) {
        return resolve_mixer(view, entity_id, bus_index, parameter_id);
    }
    if let Some(clip) = view.clip_index(entity_id) {
        return resolve_clip(clip, parameter_id);
    }
    Err(target_invalid(format!(
        "unknown parameter target entity {entity_id:?}"
    )))
}

/// Resolve and validate a host parameter event against any graph view
/// (the graph itself on the offline path, the session's
/// [`ParamTargetIndex`] on the realtime path). `default_frame` applies
/// when the event carries no `at_frame` (the session passes the current
/// transport cursor).
pub fn resolve_parameter_event(
    view: &ParamTargetIndex,
    event: &ParameterEventInput,
    default_frame: u64,
) -> Result<QueuedParameterEvent, OxitoneError> {
    let (target, spec) = resolve_target(view, &event.entity_id, &event.parameter_id)?;
    validate_parameter_value(&event.parameter_id, &spec, event.value)?;
    Ok(QueuedParameterEvent {
        frame: event.at_frame.unwrap_or(default_frame),
        target,
        value: event.value,
        generation: None,
    })
}

fn validate_parameter_value(
    parameter_id: &str,
    spec: &ParameterSpec,
    value: f64,
) -> Result<(), OxitoneError> {
    if !value.is_finite() {
        return Err(OxitoneError::new(
            codes::AUTOMATION_RANGE,
            format!("parameter {parameter_id:?} value must be finite, got {value}"),
        ));
    }
    if value < spec.min || value > spec.max {
        return Err(OxitoneError::new(
            codes::AUTOMATION_RANGE,
            format!(
                "parameter {parameter_id:?} value {value} is outside {}..={}",
                spec.min, spec.max
            ),
        ));
    }
    Ok(())
}

impl RenderGraph {
    /// Validate and enqueue a host parameter event. Resolution failures are
    /// `AutomationTargetInvalid`; non-finite or out-of-`ParameterSpec`-range
    /// values are `AutomationRange`.
    pub fn enqueue_parameter(&mut self, event: &ParameterEventInput) -> Result<(), OxitoneError> {
        let (target, spec) = resolve_target(self, &event.entity_id, &event.parameter_id)?;
        validate_parameter_value(&event.parameter_id, &spec, event.value)?;
        let frame = event.at_frame.unwrap_or(self.transport.cursor);
        self.insert_queued_parameter(QueuedParameterEvent {
            frame,
            target,
            value: event.value,
            generation: None,
        });
        Ok(())
    }

    /// Insert a pre-resolved event (realtime worker path: resolution
    /// happened on the control thread against the session's
    /// [`ParamTargetIndex`]). `frame` is used as-is.
    pub fn insert_queued_parameter(&mut self, event: QueuedParameterEvent) {
        let position = self
            .param_queue
            .iter()
            .position(|queued| queued.frame > event.frame)
            .unwrap_or(self.param_queue.len());
        self.param_queue.insert(position, event);
    }

    /// Number of queued, not-yet-applied host parameter events.
    pub fn pending_parameter_events(&self) -> usize {
        self.param_queue.len()
    }
}
