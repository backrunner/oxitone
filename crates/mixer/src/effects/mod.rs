//! Phase 1 built-in effect plugins (02-domain-spec.md §Mixer 与 routing).
//! Every plugin declares `oxitone.<name>` at version `1.0.0`, stereo in/out,
//! and the full `ParameterSpec` table (unit/range/default/smoothing/rate/
//! automation). All parameters are control-rate: parameter events are applied
//! in frame order at block granularity and smoothed inside the block where the
//! spec declares smoothing. Host-side `mix`/`bypass` is stacked by the
//! compiler (04-api-contracts.md §EffectInsert) and is not part of the plugin.

pub mod color;
pub mod common;
pub mod dynamics;
pub mod filter;
pub mod modulation;
pub mod space;
pub mod utility;

#[cfg(feature = "effects-full")]
pub(crate) use common::crossover;
pub(crate) use common::{
    controls, fractional, gain_ramp, lfo_duck, oversample, peak_window, wet_shape,
};

use oxitone_core::wire::{
    ParameterMapping, ParameterRate, ParameterSmoothing, ParameterSpec, ParameterUnit,
    ResampleQuality,
};
use oxitone_graph::{ChannelLayout, Plugin, PluginCapabilities, PluginDescriptor, PluginKind};

/// All enabled built-in effects as ABI v1 plugins, ready for registration.
pub fn builtin_effect_plugins() -> Vec<Box<dyn Plugin>> {
    #[allow(unused_mut)]
    let mut plugins: Vec<Box<dyn Plugin>> = vec![
        Box::new(filter::eq::EqPlugin),
        Box::new(filter::filter::FilterPlugin),
        Box::new(space::reverb::ReverbPlugin),
        Box::new(dynamics::compressor::CompressorPlugin),
        Box::new(space::delay::DelayPlugin),
        Box::new(dynamics::gate::GatePlugin),
        Box::new(modulation::chorus::ChorusPlugin),
        Box::new(color::saturator::SaturatorPlugin),
        Box::new(utility::utility::UtilityPlugin),
        Box::new(dynamics::limiter::LimiterPlugin),
        Box::new(utility::balance::BalancePlugin),
    ];
    #[cfg(feature = "effects-full")]
    plugins.extend([
        Box::new(color::clipper::ClipperPlugin) as Box<dyn Plugin>,
        Box::new(modulation::phaser::PhaserPlugin),
        Box::new(color::distortion::DistortionPlugin),
        Box::new(utility::multiband::MultibandPlugin),
        Box::new(filter::nonlinear_filter::NonlinearFilterPlugin),
        Box::new(color::compactor::CompactorPlugin),
        Box::new(dynamics::multiband_dynamics::MultibandDynamicsPlugin),
        Box::new(filter::resonator::ResonatorPlugin),
        Box::new(modulation::frequency_shifter::FrequencyShifterPlugin),
        Box::new(modulation::pitch_shifter::PitchShifterPlugin),
        Box::new(modulation::flanger::FlangerPlugin),
        Box::new(space::convolver::ConvolverPlugin),
        Box::new(color::bitcrush::BitcrushPlugin),
        Box::new(color::tape::TapePlugin),
        Box::new(utility::spreader::SpreaderPlugin),
        Box::new(dynamics::transient_shaper::TransientShaperPlugin),
        Box::new(dynamics::maximizer::MaximizerPlugin),
        Box::new(dynamics::de_esser::DeEsserPlugin),
        Box::new(modulation::auto_pan::AutoPanPlugin),
        Box::new(color::exciter::ExciterPlugin),
        Box::new(utility::stereo_imager::StereoImagerPlugin),
        Box::new(filter::dynamic_eq::DynamicEqPlugin),
        Box::new(dynamics::multiband_transient::MultibandTransientPlugin),
        Box::new(filter::spectral_balancer::SpectralBalancerPlugin),
        Box::new(dynamics::bus_compressor::BusCompressorPlugin),
        Box::new(color::warmth::WarmthPlugin),
        Box::new(color::bass_enhancer::BassEnhancerPlugin),
        Box::new(filter::bass_contour::BassContourPlugin),
        Box::new(filter::isolator::IsolatorPlugin),
    ]);
    plugins
}

/// Control-thread creation via the unified ABI 1.0 contract, resolving any
/// declared resource bindings into immutable host-leased PCM views.
pub fn create_effect(
    plugin: &dyn Plugin,
    reference: &oxitone_core::wire::EffectRef,
    host: &oxitone_graph::HostContext,
    resources: Option<&dyn space::convolver::ImpulseProvider>,
    resample_quality: ResampleQuality,
) -> Result<Box<dyn oxitone_graph::PluginInstance>, oxitone_core::OxitoneError> {
    let mut resolved = oxitone_graph::PluginResources::new();
    if let Some(bindings) = &reference.resources {
        if !bindings.is_empty() {
            let provider = resources.ok_or_else(|| {
                oxitone_core::OxitoneError::new(
                    oxitone_core::error::codes::ASSET_UNAVAILABLE,
                    "plugin resource provider is unavailable",
                )
            })?;
            for (slot_id, sample_id) in bindings {
                resolved.insert(
                    slot_id.clone(),
                    oxitone_graph::PreparedResource::SamplePcm(
                        provider.prepared_sample(sample_id)?,
                    ),
                );
            }
        }
    }
    let ctx = oxitone_graph::CreateContext {
        host,
        resample_quality,
        parameters: &reference.parameters,
        state: reference.state.as_ref(),
        resources: &resolved,
        callbacks: None,
    };
    plugin.try_create_v3(&ctx)
}

/// Continuous control-rate parameter.
#[allow(clippy::too_many_arguments)]
pub(crate) fn param(
    id: &str,
    label: &str,
    unit: ParameterUnit,
    min: f64,
    max: f64,
    default: f64,
    smoothing: ParameterSmoothing,
    mapping: ParameterMapping,
) -> ParameterSpec {
    ParameterSpec {
        id: id.to_string(),
        label: label.to_string(),
        unit,
        min,
        max,
        default,
        smoothing,
        rate: ParameterRate::Control,
        automation: Some(true),
        mapping: Some(mapping),
    }
}

/// Step (enumerated) parameter; never smoothed.
pub(crate) fn enum_param(id: &str, label: &str, min: f64, max: f64, default: f64) -> ParameterSpec {
    ParameterSpec {
        unit: ParameterUnit::Enum,
        smoothing: ParameterSmoothing::None,
        mapping: Some(ParameterMapping::Enum),
        ..param(
            id,
            label,
            ParameterUnit::Enum,
            min,
            max,
            default,
            ParameterSmoothing::None,
            ParameterMapping::Enum,
        )
    }
}

/// Stereo effect descriptor shell shared by all built-ins.
pub(crate) fn descriptor(
    plugin_id: &'static str,
    parameters: Vec<ParameterSpec>,
    mut capabilities: PluginCapabilities,
) -> PluginDescriptor {
    capabilities.initial_params_in_create = true;
    PluginDescriptor {
        plugin_id: plugin_id.into(),
        plugin_version: "1.0.0".into(),
        kind: PluginKind::Effect,
        input_layout: ChannelLayout::Stereo,
        output_layout: ChannelLayout::Stereo,
        parameters,
        capabilities,
        resources: Vec::new(),
        state_schema: None,
        max_polyphony: None,
    }
}

pub(crate) fn reject_state(
    state: Option<&serde_json::Value>,
) -> Result<(), oxitone_core::OxitoneError> {
    if state.is_some() {
        return Err(oxitone_core::OxitoneError::new(
            "PluginConfigInvalid",
            "plugin does not accept structured configuration",
        ));
    }
    Ok(())
}

/// Shared non-generic descriptor cache for table-driven built-in effects.
#[inline(never)]
pub(crate) fn cached_table_descriptor(
    slot: &'static std::sync::OnceLock<PluginDescriptor>,
    plugin_id: &'static str,
    table: &[controls::Control],
    capabilities: PluginCapabilities,
) -> &'static PluginDescriptor {
    slot.get_or_init(|| {
        descriptor(
            plugin_id,
            table.iter().copied().map(controls::Control::spec).collect(),
            capabilities,
        )
    })
}

/// Copy the stereo input buses onto the output buses for `ctx.frames`,
/// sanitizing any non-finite samples to `0.0`.
pub(crate) fn pass_inputs(ctx: &mut oxitone_graph::ProcessContext<'_>) {
    for (input, output) in ctx.inputs.iter().zip(ctx.outputs.iter_mut()) {
        let src = &input[..ctx.frames];
        let dst = &mut output[..ctx.frames];
        if src.iter().all(|x| x.is_finite()) {
            dst.copy_from_slice(src);
        } else {
            for (d, &s) in dst.iter_mut().zip(src) {
                *d = if s.is_finite() { s } else { 0.0 };
            }
        }
    }
}

/// dB → linear amplitude.
pub(crate) fn db_to_linear(db: f64) -> f32 {
    db_to_linear_f64(db) as f32
}

pub(crate) fn db_to_linear_f64(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}
