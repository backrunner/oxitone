//! Built-in NoiseGenerator (`oxitone.noise`), a stereo multi-color noise
//! synthesizer (white, pink, brown, blue, violet, crackle) with density control,
//! stereo width, multi-mode filter with key tracking and envelope, LFO, and ADSR.

mod color;
mod control;
mod instance;
mod motion;
mod params;
mod prng;
mod voice;

#[cfg(test)]
#[path = "../../tests/unit/noise/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/unit/noise/motion.rs"]
mod motion_tests;

use std::sync::OnceLock;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::ParameterSpec;
use oxitone_graph::abi::{CreateContext, HostContext, Plugin, PluginInstance};
use oxitone_graph::descriptor::PluginDescriptor;

pub use color::color_tilt_db;
pub use instance::NoiseSynthInstance;
pub use motion::Sweep;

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

    fn try_create_v3(
        &self,
        ctx: &CreateContext<'_>,
    ) -> Result<Box<dyn PluginInstance>, OxitoneError> {
        if !ctx.resources.is_empty() {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "oxitone.noise does not declare resources",
            ));
        }
        if ctx.state.is_some() {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "oxitone.noise declares no state schema but received state",
            ));
        }
        let values = crate::params::initial_values(parameter_specs(), ctx.parameters)?;
        Ok(Box::new(NoiseSynthInstance::new(
            ctx.host.sample_rate,
            ctx.host.max_block_size as usize,
            values,
        )))
    }
}
