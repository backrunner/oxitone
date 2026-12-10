//! Native key/velocity-mapped sample bank on the unified Plugin ABI 1.0 contract.

use std::sync::{Arc, OnceLock};

use oxitone_core::wire::{ParameterMapping, ParameterSpec, ParameterUnit, ResampleQuality};
use oxitone_core::{codes, OxitoneError};
use oxitone_graph::abi::{
    ConfigValidationContext, CreateContext, HostContext, Plugin, PluginInstance, PreparedResource,
};
use oxitone_graph::descriptor::PluginDescriptor;
use oxitone_samples::PreparedSample;

use crate::multisampler_state as state;
use crate::sampler::SamplerInstance;

// All remaining indices deliberately match Sampler; slot zero is transpose, not rootKey.
pub(crate) const TRANSPOSE: usize = crate::sampler::params::ROOT_KEY;
pub(crate) struct Region {
    pub sample: Arc<PreparedSample>,
    pub root: f64,
    pub gain: f64,
}
pub(crate) struct Bank {
    pub regions: Vec<Region>,
    pub lookup: Vec<u16>,
}
impl Bank {
    pub fn select(&self, key: u8, velocity: f32) -> Option<usize> {
        let v = (velocity.clamp(0., 1.) * 127.).round().clamp(1., 127.) as usize;
        let index = *self.lookup.get(key as usize * 128 + v)?;
        (index != u16::MAX).then_some(index as usize)
    }
}

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

pub fn descriptor() -> &'static PluginDescriptor {
    oxitone_graph::cached_descriptor(&DESCRIPTOR, || {
        let mut d = crate::sampler::descriptor().clone();
        d.plugin_id = state::PLUGIN_ID.into();
        d.state_schema = Some(state::SCHEMA_ID);
        d.resources.clear();
        d.capabilities.supports_state = true;
        d.capabilities.supports_resources = true;
        d.capabilities.dynamic_resources = true;
        d.capabilities.initial_params_in_create = true;
        let transpose = &mut d.parameters[TRANSPOSE];
        transpose.id = "transpose".into();
        transpose.label = "Transpose".into();
        transpose.unit = ParameterUnit::Semitones;
        transpose.min = -48.;
        transpose.max = 48.;
        transpose.default = 0.;
        transpose.mapping = Some(ParameterMapping::Bipolar);
        d
    })
}

pub fn parameter_specs() -> &'static [ParameterSpec] {
    &descriptor().parameters
}

pub struct MultisamplerPlugin;

#[cfg(test)]
#[path = "../tests/unit/multisampler.rs"]
mod tests;

impl Plugin for MultisamplerPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        descriptor()
    }

    fn validate_config(&self, ctx: &ConfigValidationContext<'_>) -> Result<(), OxitoneError> {
        let raw_state = ctx.state.ok_or_else(|| {
            OxitoneError::with_path(
                codes::INVALID_PROJECT,
                format!("{} requires region state", state::PLUGIN_ID),
                ctx.path,
            )
        })?;
        let (parsed, _) = state::parse(raw_state, ctx.resources, ctx.path)?;
        let resources = ctx.resources.expect("validated resources");
        for region in &parsed.regions {
            let id = &resources[&region.resource];
            if (ctx.sample_frames)(id).is_none() {
                return Err(OxitoneError::with_path(
                    codes::INVALID_PROJECT,
                    format!("unknown multisampler sample {id:?}"),
                    ctx.path,
                ));
            }
        }
        Ok(())
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(SamplerInstance::with_bank(
            ResampleQuality::Sinc256,
            host.sample_rate,
            host.max_block_size as usize,
            parameter_specs().iter().map(|p| p.default).collect(),
            Bank {
                regions: vec![],
                lookup: vec![u16::MAX; 128 * 128],
            },
        ))
    }

    fn try_create_v3(
        &self,
        ctx: &CreateContext<'_>,
    ) -> Result<Box<dyn PluginInstance>, OxitoneError> {
        let values = crate::params::initial_values(parameter_specs(), ctx.parameters)?;
        let raw_state = ctx.state.ok_or_else(|| {
            OxitoneError::new(codes::INVALID_PROJECT, "multisampler requires region state")
        })?;
        let key_map: std::collections::BTreeMap<String, String> = ctx
            .resources
            .keys()
            .map(|k| (k.clone(), k.clone()))
            .collect();
        let (parsed, lookup) = state::parse(raw_state, Some(&key_map), "$.state")?;
        let mut regions = Vec::with_capacity(parsed.regions.len());
        for region in parsed.regions {
            let Some(PreparedResource::SamplePcm(sample)) = ctx.resources.get(&region.resource)
            else {
                return Err(OxitoneError::new(
                    codes::ASSET_UNAVAILABLE,
                    format!("multisampler sample {:?} is not prepared", region.resource),
                ));
            };
            regions.push(Region {
                sample: sample.clone(),
                root: region.root_key as f64 - region.tune_cents / 100.,
                gain: region.gain,
            });
        }
        Ok(Box::new(SamplerInstance::with_bank(
            ctx.resample_quality,
            ctx.host.sample_rate,
            ctx.host.max_block_size as usize,
            values,
            Bank { regions, lookup },
        )))
    }
}
