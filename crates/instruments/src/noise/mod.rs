//! Built-in NoiseGenerator (`oxitone.noise`), a stereo multi-color noise
//! synthesizer (white, pink, brown, blue, violet, crackle) with density control,
//! stereo width, multi-mode filter with key tracking and envelope, LFO, and ADSR.

mod color;
mod control;
mod instance;
mod params;
mod voice;

#[cfg(test)]
#[path = "../../tests/unit/noise/tests.rs"]
mod tests;

use std::sync::OnceLock;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::ParameterSpec;
use oxitone_graph::abi::{HostContext, Plugin, PluginInstance};
use oxitone_graph::descriptor::PluginDescriptor;

use crate::InstrumentConfig;

pub use color::color_tilt_db;
pub use instance::NoiseSynthInstance;

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

/// Process-lifetime descriptor shared by all instances.
pub fn descriptor() -> &'static PluginDescriptor {
    oxitone_graph::cached_descriptor(&DESCRIPTOR, params::descriptor)
}

/// Parameter specs in descriptor order.
pub fn parameter_specs() -> &'static [ParameterSpec] {
    &descriptor().parameters
}

pub struct NoiseSynthPlugin;

impl NoiseSynthPlugin {
    /// Control-thread configured creation: validates initial parameters
    /// against the descriptor. NoiseSynth takes no resources or state.
    pub fn create_configured(
        &self,
        host: &HostContext,
        config: &InstrumentConfig<'_>,
    ) -> Result<NoiseSynthInstance, OxitoneError> {
        if config.resources.is_some_and(|r| !r.is_empty()) {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "oxitone.noise does not declare resources",
            ));
        }
        if config.state.is_some() {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "oxitone.noise declares no state schema but received state",
            ));
        }
        let values = crate::params::initial_values(parameter_specs(), config.parameters)?;
        Ok(NoiseSynthInstance::new(
            host.sample_rate,
            host.max_block_size as usize,
            values,
        ))
    }
}

impl Plugin for NoiseSynthPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        descriptor()
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        let values: Vec<f64> = parameter_specs().iter().map(|s| s.default).collect();
        Box::new(NoiseSynthInstance::new(
            host.sample_rate,
            host.max_block_size as usize,
            values,
        ))
    }
}
