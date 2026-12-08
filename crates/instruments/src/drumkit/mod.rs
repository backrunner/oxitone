//! Built-in sampled drum machine (`oxitone.drumkit`), a statically linked
//! Plugin ABI v1 instrument supporting one-shot/gate trigger, mutual choke
//! groups, per-pad pan/tuning, role-grouped shaping, and tone tilt EQ.

mod bank;
mod instance;
pub mod params;
#[cfg(test)]
#[path = "../../tests/unit/drumkit/tests.rs"]
mod tests;

use std::sync::OnceLock;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::ParameterSpec;
use oxitone_graph::abi::{HostContext, Plugin, PluginInstance};
use oxitone_graph::descriptor::PluginDescriptor;

use crate::{InstrumentConfig, SampleProvider};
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

impl DrumkitPlugin {
    pub fn create_configured(
        &self,
        host: &HostContext,
        config: &InstrumentConfig<'_>,
        samples: &dyn SampleProvider,
    ) -> Result<DrumkitInstance, OxitoneError> {
        let values = crate::params::initial_values(parameter_specs(), config.parameters)?;
        let state = config.state.ok_or_else(|| {
            OxitoneError::new(codes::INVALID_PROJECT, "drumkit requires region state")
        })?;
        let (state, lookup) = oxitone_graph::drumkit::parse(state, config.resources, "$.state")?;
        let mut regions = Vec::with_capacity(state.regions.len());
        for region in state.regions {
            let id = &config.resources.unwrap()[&region.resource];
            let sample = samples.prepared_sample(id).ok_or_else(|| {
                OxitoneError::new(
                    codes::ASSET_UNAVAILABLE,
                    format!("drumkit sample {id:?} is not prepared"),
                )
            })?;
            regions.push(DrumRegion {
                sample,
                root: f64::from(region.root_key),
                role: region.role,
                gain: region.gain,
                pan: region.pan,
                tune_semitones: region.tune_semitones,
                choke_group: region.choke_group,
            });
        }
        Ok(DrumkitInstance::new(
            samples.resample_quality(),
            host.sample_rate,
            host.max_block_size as usize,
            values,
            DrumBank { regions, lookup },
        ))
    }
}

impl Plugin for DrumkitPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        descriptor()
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(DrumkitInstance::new(
            oxitone_core::wire::ResampleQuality::Sinc256,
            host.sample_rate,
            host.max_block_size as usize,
            parameter_specs().iter().map(|p| p.default).collect(),
            DrumBank {
                regions: vec![],
                lookup: vec![u16::MAX; 128 * 128],
            },
        ))
    }
}
