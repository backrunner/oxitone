//! First-party Sampler (`oxitone.sampler`), implemented on the unified Plugin ABI 1.0
//! contract (`resources["sample"]` sample slot).

mod instance;
pub(crate) mod params;
mod trigger;

#[cfg(test)]
#[path = "../../tests/unit/sampler/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/unit/sampler/edge_cases.rs"]
mod edge_cases;

use std::sync::OnceLock;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::ParameterSpec;
use oxitone_graph::abi::{CreateContext, HostContext, Plugin, PluginInstance, PreparedResource};
use oxitone_graph::descriptor::PluginDescriptor;

pub use instance::SamplerInstance;

/// Resource key in `InstrumentRef.resources` carrying the sample id.
pub const SAMPLE_RESOURCE_KEY: &str = "sample";

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

pub fn descriptor() -> &'static PluginDescriptor {
    oxitone_graph::cached_descriptor(&DESCRIPTOR, params::descriptor)
}

pub fn parameter_specs() -> &'static [ParameterSpec] {
    &descriptor().parameters
}

pub struct SamplerPlugin;

impl Plugin for SamplerPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        descriptor()
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        let values: Vec<f64> = parameter_specs().iter().map(|s| s.default).collect();
        Box::new(SamplerInstance::new(
            host.sample_rate,
            host.max_block_size as usize,
            values,
            None,
        ))
    }

    fn try_create_v3(
        &self,
        ctx: &CreateContext<'_>,
    ) -> Result<Box<dyn PluginInstance>, OxitoneError> {
        if ctx.state.is_some() {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "oxitone.sampler declares no state schema but received state",
            ));
        }
        let values = crate::params::initial_values(parameter_specs(), ctx.parameters)?;
        if ctx.resources.is_empty() {
            return Err(OxitoneError::with_path(
                codes::INVALID_PROJECT,
                "oxitone.sampler requires resources.sample (a sample id)",
                "$.resources",
            ));
        }
        for key in ctx.resources.keys() {
            if key != SAMPLE_RESOURCE_KEY {
                return Err(OxitoneError::with_path(
                    codes::INVALID_PROJECT,
                    format!("oxitone.sampler does not declare resource {key:?}"),
                    format!("$.resources.{key}"),
                ));
            }
        }
        let Some(PreparedResource::SamplePcm(sample)) = ctx.resources.get(SAMPLE_RESOURCE_KEY)
        else {
            return Err(OxitoneError::with_path(
                codes::ASSET_UNAVAILABLE,
                "sample resource is unavailable or not PCM",
                format!("$.resources.{SAMPLE_RESOURCE_KEY}"),
            ));
        };
        Ok(Box::new(SamplerInstance::with_quality(
            ctx.resample_quality,
            ctx.host.sample_rate,
            ctx.host.max_block_size as usize,
            values,
            Some(sample.clone()),
        )))
    }
}
