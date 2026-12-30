//! Plugin instance factories used by `build.rs` (control thread).

use std::collections::BTreeMap;
use std::sync::Arc;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::{MixerChannelSpec, ParameterUnit};
use oxitone_graph::abi::HostContext;
use oxitone_graph::PluginRegistry;

use crate::assets::SampleStore;
use crate::channel::{BeatParam, InsertNode};
use crate::graph::MixerBeatParam;

fn invalid(message: impl Into<String>, path: impl Into<String>) -> OxitoneError {
    OxitoneError::with_path(codes::INVALID_PROJECT, message, path)
}

/// Plain initial events plus beat-unit conversions of one effect.
type SplitParams = (Vec<(usize, f64)>, Vec<BeatParam>);

/// Split an effect's initial parameters into plain initial events and
/// beat-unit conversions (`<name>Beats` → `<name>Seconds`).
pub(super) fn split_effect_params(
    param_ids: &[String],
    units: &BTreeMap<String, ParameterUnit>,
    parameters: &BTreeMap<String, f64>,
    path: &str,
) -> Result<SplitParams, OxitoneError> {
    let mut initial = Vec::new();
    let mut beat_params = Vec::new();
    for (index, id) in param_ids.iter().enumerate() {
        let value = parameters.get(id).copied();
        if units.get(id) == Some(&ParameterUnit::Beats) {
            if let Some(seconds_id) = id
                .strip_suffix("Beats")
                .map(|stem| format!("{stem}Seconds"))
                .filter(|candidate| param_ids.iter().any(|p| p == candidate))
            {
                beat_params.push(BeatParam {
                    beats: value.unwrap_or(0.0),
                    parameter_index: index,
                    seconds_index: param_ids.iter().position(|p| p == &seconds_id).unwrap(),
                    active: value.is_some() && !parameters.contains_key(&seconds_id),
                    last_sent: f64::NAN,
                });
                continue;
            }
        }
        if let Some(value) = value {
            initial.push((index, value));
        }
    }
    for id in parameters.keys() {
        if !param_ids.contains(id) {
            return Err(invalid(
                format!("unknown parameter {id:?}"),
                format!("{path}.{id}"),
            ));
        }
    }
    Ok((initial, beat_params))
}

/// Pre-seed valid `insertMacros` initial values onto an `EffectRef` before `create_insert`
/// so `OXI_INITIAL_PARAMS_IN_CREATE` effects snap smoothers on block 0 without a 5 ms ramp.
pub(super) fn seed_insert_macro_initials(
    effect: &oxitone_core::wire::EffectRef,
    slot: usize,
    raw_links: &[oxitone_graph::abi::InsertLink],
    registry: &PluginRegistry,
) -> oxitone_core::wire::EffectRef {
    let mut seeded = effect.clone();
    if let Some(desc) = registry.instance_descriptor(
        &effect.plugin_id,
        &effect.plugin_version,
        effect.instance_id.as_deref(),
    ) {
        for link in raw_links.iter().filter(|l| l.slot == slot) {
            if (0.0..=1.0).contains(&link.initial) {
                let val = link.from * (1.0 - link.initial) + link.to * link.initial;
                if desc.parameters.iter().any(|p| {
                    p.id == link.parameter
                        && p.automation != Some(false)
                        && !matches!(p.unit, ParameterUnit::Enum | ParameterUnit::Beats)
                        && (p.min..=p.max).contains(&link.from)
                        && (p.min..=p.max).contains(&link.to)
                }) {
                    seeded.parameters.insert(link.parameter.clone(), val);
                }
            }
        }
    }
    seeded
}

/// Create one channel insert from an `EffectRef`.
#[allow(clippy::too_many_arguments)]
pub(super) fn create_insert(
    midi_output: bool,
    channel_id: &str,
    index: usize,
    effect: &oxitone_core::wire::EffectRef,
    host: &HostContext,
    registry: &PluginRegistry,
    samples: &SampleStore,
    sample_rate: f64,
    max_block: u32,
    bpm0: f64,
) -> Result<InsertNode, OxitoneError> {
    let path = format!("$.channels[{channel_id}].effectChain[{index}]");
    let plugin = registry
        .lookup_instance(
            &effect.plugin_id,
            &effect.plugin_version,
            effect.instance_id.as_deref(),
        )
        .ok_or_else(|| {
            invalid(
                format!(
                    "unknown plugin {}@{}",
                    effect.plugin_id, effect.plugin_version
                ),
                path.clone(),
            )
        })?;
    let descriptor = plugin.descriptor();
    let param_ids: Arc<Vec<String>> =
        Arc::new(descriptor.parameters.iter().map(|p| p.id.clone()).collect());
    let units: BTreeMap<String, ParameterUnit> = descriptor
        .parameters
        .iter()
        .map(|p| (p.id.clone(), p.unit))
        .collect();
    let (mut initial, mut beats) =
        split_effect_params(&param_ids, &units, &effect.parameters, &path)?;
    let mut create_ref = effect.clone();
    for state in &beats {
        if let Some(beat_id) = param_ids.get(state.parameter_index) {
            create_ref.parameters.remove(beat_id);
        }
        if state.active {
            let seconds = state.beats * 60.0 / bpm0.max(1e-9);
            if let Some(sec_id) = param_ids.get(state.seconds_index) {
                create_ref.parameters.insert(sec_id.clone(), seconds);
            }
        }
    }
    let mut instance = oxitone_mixer::effects::create_effect(
        plugin.as_ref(),
        &create_ref,
        host,
        Some(samples),
        samples.resample_quality(),
    )?;
    instance.configure_input_buses(&[])?;
    instance.configure_output_buses(&[])?;
    instance.configure_midi_output(midi_output)?;
    instance.try_prepare(sample_rate, max_block)?;
    if instance.initial_parameters_applied() {
        initial.clear();
        for state in &mut beats {
            if state.active {
                state.last_sent = state.beats * 60.0 / bpm0.max(1e-9);
            }
        }
    }
    let mut mix = oxitone_dsp::gain_pan::OnePoleSmoother::new(sample_rate, 20.0);
    mix.snap(effect.mix.unwrap_or(1.0));
    let bypass = effect.bypass.unwrap_or(false);
    let bypass_target = if bypass { 0.0 } else { 1.0 };
    let bypass_ramp_samples = ((sample_rate * 0.002).round() as u32).max(1);
    let latency = instance.latency_frames() as usize;
    let mut dry_delay = oxitone_mixer::DelayLine::new(latency, max_block as usize);
    dry_delay.set_delay(latency);
    let passthrough = descriptor.capabilities.audio_passthrough;
    let audio_tap = descriptor.capabilities.audio_tap;
    Ok(InsertNode {
        plugin_id: effect.plugin_id.clone(),
        instance_id: effect.instance_id.clone(),
        passthrough,
        audio_tap,
        tap: None,
        dry_delay,
        delayed_l: vec![0.0; max_block as usize],
        delayed_r: vec![0.0; max_block as usize],
        instance,
        param_ids: param_ids.clone(),
        specs: Arc::new(descriptor.parameters.clone()),
        initial,
        mix,
        bypass,
        bypass_gain: oxitone_dsp::gain_pan::LinearSmoother::new(bypass_target),
        bypass_target,
        bypass_ramp_samples,
        first_audio: true,
        beat_params: beats,
        staged: oxitone_mixer::parameter_queue::ParameterQueue::new(&descriptor.parameters),
        transport: None,
        first_block: true,
    })
}

/// Preprocess a mixer channel spec: beat-unit insert parameters are moved
/// out of the initial table and their seconds counterparts computed at the
/// compile-time BPM; the per-block conversion state is collected.
pub(super) fn preprocess_mixer_channel(
    spec: &MixerChannelSpec,
    registry: &PluginRegistry,
    bpm: f64,
    beat_params: &mut Vec<MixerBeatParam>,
) -> Result<MixerChannelSpec, OxitoneError> {
    let mut out = spec.clone();
    for (index, effect) in out.inserts.iter_mut().enumerate() {
        let Some(descriptor) = registry.instance_descriptor(
            &effect.plugin_id,
            &effect.plugin_version,
            effect.instance_id.as_deref(),
        ) else {
            continue;
        };
        let param_ids: Vec<&str> = descriptor
            .parameters
            .iter()
            .map(|p| p.id.as_str())
            .collect();
        let units: BTreeMap<&str, ParameterUnit> = descriptor
            .parameters
            .iter()
            .map(|p| (p.id.as_str(), p.unit))
            .collect();
        let mut removals = Vec::new();
        let mut additions = Vec::new();
        for (parameter_index, id) in param_ids.iter().enumerate() {
            if units.get(id) != Some(&ParameterUnit::Beats) {
                continue;
            }
            let Some(seconds_id) = id
                .strip_suffix("Beats")
                .map(|stem| format!("{stem}Seconds"))
                .filter(|candidate| param_ids.iter().any(|p| p == candidate))
            else {
                continue;
            };
            let value = effect.parameters.get(*id).copied();
            let active = value.is_some() && !effect.parameters.contains_key(&seconds_id);
            let seconds = value.unwrap_or(0.0) * 60.0 / bpm.max(1e-9);
            if value.is_some() {
                removals.push(id.to_string());
                if active {
                    additions.push((seconds_id.clone(), seconds));
                }
            }
            beat_params.push(MixerBeatParam {
                bus: spec.id.clone(),
                bus_index: 0, // Resolved after the mixer's topological sort.
                insert: index,
                is_rate_beats: *id == "rateBeats",
                state: BeatParam {
                    beats: value.unwrap_or(0.0),
                    parameter_index,
                    active,
                    seconds_index: param_ids.iter().position(|p| *p == seconds_id).unwrap(),
                    last_sent: if active { seconds } else { f64::NAN },
                },
            });
        }
        for id in removals {
            effect.parameters.remove(&id);
        }
        for (id, value) in additions {
            effect.parameters.insert(id, value);
        }
    }
    Ok(out)
}
