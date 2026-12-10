//! Control-thread construction and bus activation for channel instruments.
//! All instruments — embedded built-ins, standalone `.oxp` packages, and
//! third-party ABI 1.0 plugins — flow through the exact same `try_create_v3` path.

use std::sync::Arc;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::Beat;
use oxitone_graph::abi::{
    CreateContext, HostCallbacks, HostContext, PluginInstance, PluginResources, PreparedResource,
};
use oxitone_graph::PluginRegistry;
use oxitone_samples::PreparedSample;

use crate::assets::SampleStore;

fn invalid(message: impl Into<String>, path: impl Into<String>) -> OxitoneError {
    OxitoneError::with_path(codes::INVALID_PROJECT, message, path)
}

struct CompileCallbacks<'a> {
    samples: &'a SampleStore,
    tempo: &'a oxitone_transport::CompiledTempoMap,
}

impl HostCallbacks for CompileCallbacks<'_> {
    fn resolve_sample(&self, sample_id: &str) -> Option<Arc<PreparedSample>> {
        self.samples.get_prepared(sample_id)
    }

    fn beat_to_frame(&self, beat: Beat) -> Option<u64> {
        Some(self.tempo.beat_to_frame(beat))
    }

    fn bpm_at_frame(&self, frame: u64) -> Option<f64> {
        Some(self.tempo.bpm_at_frame(frame))
    }

    fn tempo_range(&self) -> Option<(f64, f64)> {
        Some(self.tempo.bpm_range(0.0, f64::MAX))
    }
}

/// Instrument instance plus its parameter table, specs and initial events.
type CreatedInstrument = (
    Box<dyn PluginInstance>,
    Arc<Vec<String>>,
    Arc<Vec<oxitone_core::wire::ParameterSpec>>,
    Vec<(usize, f64)>,
);

/// Create the instrument instance for one channel plan via Plugin ABI 1.0.
pub(super) fn create_instrument(
    channel: &oxitone_graph::compile::ChannelPlan,
    host: &HostContext,
    registry: &PluginRegistry,
    samples: &SampleStore,
    tempo: &oxitone_transport::CompiledTempoMap,
    sample_rate: f64,
    max_block: u32,
) -> Result<CreatedInstrument, OxitoneError> {
    let reference = &channel.instrument;
    let plugin = registry
        .lookup_instance(
            &reference.plugin_id,
            &reference.plugin_version,
            reference.instance_id.as_deref(),
        )
        .ok_or_else(|| {
            invalid(
                format!(
                    "unknown plugin {}@{}",
                    reference.plugin_id, reference.plugin_version
                ),
                format!("$.channels[{}].instrument", channel.id),
            )
        })?;
    let descriptor = plugin.descriptor();
    let param_ids: Arc<Vec<String>> =
        Arc::new(descriptor.parameters.iter().map(|p| p.id.clone()).collect());
    let param_specs: Arc<Vec<oxitone_core::wire::ParameterSpec>> =
        Arc::new(descriptor.parameters.clone());
    let mut initial = Vec::with_capacity(reference.parameters.len());
    for (id, value) in &reference.parameters {
        let Some(index) = param_ids.iter().position(|p| p == id) else {
            return Err(invalid(
                format!("unknown parameter {id:?} on {}", reference.plugin_id),
                format!("$.channels[{}].instrument.parameters", channel.id),
            ));
        };
        initial.push((index, *value));
    }
    let mut resolved = PluginResources::new();
    if let Some(bindings) = &reference.resources {
        for (slot_id, sample_id) in bindings {
            let sample = samples.get_prepared(sample_id).ok_or_else(|| {
                OxitoneError::new(
                    codes::ASSET_UNAVAILABLE,
                    format!("missing prepared sample {sample_id:?} for slot {slot_id:?}"),
                )
            })?;
            resolved.insert(slot_id.clone(), PreparedResource::SamplePcm(sample));
        }
    }
    let callbacks = CompileCallbacks { samples, tempo };
    let create_ctx = CreateContext {
        host,
        resample_quality: samples.resample_quality(),
        parameters: &reference.parameters,
        state: reference.state.as_ref(),
        resources: &resolved,
        callbacks: Some(&callbacks),
    };
    let mut instance = plugin.try_create_v3(&create_ctx)?;
    instance.configure_output_buses(&channel.output_routes.keys().copied().collect::<Vec<_>>())?;
    instance.configure_midi_output(
        reference
            .instance_id
            .as_ref()
            .is_some_and(|id| channel.midi_routes.contains_key(id)),
    )?;
    if !channel.output_routes.is_empty() && !instance.requires_isolation() {
        return Err(OxitoneError::new(
            "PluginCapabilityUnsupported",
            "auxiliary output routing requires an isolated instrument adapter",
        ));
    }
    instance.try_prepare(sample_rate, max_block)?;
    if instance.initial_parameters_applied() {
        initial.clear();
    }
    Ok((instance, param_ids, param_specs, initial))
}
