//! First-party sampled drum machine (`oxitone.drumkit`) on the unified
//! Plugin ABI 1.0 contract.

mod bank;
mod instance;
pub mod params;
pub mod state;
#[cfg(test)]
#[path = "../../tests/unit/drumkit/tests.rs"]
mod tests;

use std::collections::BTreeMap;
use std::sync::OnceLock;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::{ParameterSpec, ResampleQuality};
use oxitone_graph::abi::{
    ConfigValidationContext, CreateContext, HostContext, Plugin, PluginInstance, PreparedResource,
};
use oxitone_graph::descriptor::PluginDescriptor;

use bank::{DrumBank, DrumRegion};
pub use instance::DrumkitInstance;

pub(crate) const MAX_VOICES: usize = 32;

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

pub fn descriptor() -> &'static PluginDescriptor {
    oxitone_graph::cached_descriptor(&DESCRIPTOR, params::descriptor)
}

pub fn parameter_specs() -> &'static [ParameterSpec] {
    &descriptor().parameters
}

pub struct DrumkitPlugin;

impl Plugin for DrumkitPlugin {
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
                    format!("unknown drumkit sample {id:?}"),
                    ctx.path,
                ));
            }
        }
        Ok(())
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(DrumkitInstance::new(
            ResampleQuality::Sinc256,
            host.sample_rate,
            host.max_block_size as usize,
            parameter_specs().iter().map(|p| p.default).collect(),
            DrumBank {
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
            OxitoneError::new(codes::INVALID_PROJECT, "drumkit requires region state")
        })?;
        let key_map: BTreeMap<String, String> = ctx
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
                    format!("drumkit sample {:?} is not prepared", region.resource),
                ));
            };
            regions.push(DrumRegion {
                sample: sample.clone(),
                root: f64::from(region.root_key),
                role: region.role,
                gain: region.gain,
                pan: region.pan,
                tune_semitones: region.tune_semitones,
                choke_group: region.choke_group,
            });
        }
        Ok(Box::new(DrumkitInstance::new(
            ctx.resample_quality,
            ctx.host.sample_rate,
            ctx.host.max_block_size as usize,
            values,
            DrumBank { regions, lookup },
        )))
    }
}
