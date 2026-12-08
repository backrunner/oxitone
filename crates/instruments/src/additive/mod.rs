//! Built-in AdditiveSynth (`oxitone.additive`), a 64-partial harmonic
//! additive synthesizer with stretch/inharmonicity, formant sculpt, spectral comb,
//! high-harmonic decay, and stereo partial dispersion.

mod control;
mod instance;
mod params;
pub(crate) mod spectrum;
mod voice;

#[cfg(test)]
#[path = "../../tests/unit/additive/tests.rs"]
mod tests;

use std::sync::OnceLock;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::ParameterSpec;
use oxitone_graph::abi::{HostContext, Plugin, PluginInstance};
use oxitone_graph::descriptor::PluginDescriptor;

use crate::InstrumentConfig;

pub use instance::AdditiveSynthInstance;
use spectrum::{compute_spectrum, PartialBin, SpectrumConfig, MAX_PARTIALS};

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

/// Process-lifetime descriptor shared by all instances.
pub fn descriptor() -> &'static PluginDescriptor {
    oxitone_graph::cached_descriptor(&DESCRIPTOR, params::descriptor)
}

/// Parameter specs in descriptor order.
pub fn parameter_specs() -> &'static [ParameterSpec] {
    &descriptor().parameters
}

/// Control/UI thread helper: inspect normalized harmonic bar `(freq_hz, amp)` pairs at C4.
pub fn preview_spectrum(values: &[f64], sample_rate: f64) -> Vec<(f32, f32)> {
    let count = values
        .get(params::PARTIALS)
        .copied()
        .unwrap_or(24.0)
        .clamp(1.0, MAX_PARTIALS as f64) as usize;
    let cfg = SpectrumConfig {
        partials: count,
        rolloff: values.get(params::ROLLOFF).copied().unwrap_or(1.0),
        even_odd: values.get(params::EVEN_ODD).copied().unwrap_or(0.0),
        fundamental: values.get(params::FUNDAMENTAL).copied().unwrap_or(1.0),
        stretch: values.get(params::STRETCH).copied().unwrap_or(0.0),
        formant_hz: values
            .get(params::FORMANT_CENTER)
            .copied()
            .unwrap_or(1200.0),
        formant_width: values.get(params::FORMANT_WIDTH).copied().unwrap_or(0.5),
        formant_depth: values.get(params::FORMANT_DEPTH).copied().unwrap_or(0.0),
        comb: values.get(params::COMB).copied().unwrap_or(0.0),
        shimmer: values.get(params::SHIMMER).copied().unwrap_or(0.0),
    };
    let mut bins = [PartialBin::default(); MAX_PARTIALS];
    compute_spectrum(261.625_565, sample_rate.max(8000.0), &cfg, &mut bins);
    (0..count)
        .map(|i| (bins[i].freq_hz as f32, bins[i].amp))
        .collect()
}

pub struct AdditiveSynthPlugin;

impl AdditiveSynthPlugin {
    /// Control-thread configured creation: validates initial parameters
    /// against the descriptor. AdditiveSynth takes no resources or state.
    pub fn create_configured(
        &self,
        host: &HostContext,
        config: &InstrumentConfig<'_>,
    ) -> Result<AdditiveSynthInstance, OxitoneError> {
        if config.resources.is_some_and(|r| !r.is_empty()) {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "oxitone.additive does not declare resources",
            ));
        }
        if config.state.is_some() {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "oxitone.additive declares no state schema but received state",
            ));
        }
        let values = crate::params::initial_values(parameter_specs(), config.parameters)?;
        Ok(AdditiveSynthInstance::new(
            host.sample_rate,
            host.max_block_size as usize,
            values,
        ))
    }
}

impl Plugin for AdditiveSynthPlugin {
    fn descriptor(&self) -> &'static PluginDescriptor {
        descriptor()
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        let values: Vec<f64> = parameter_specs().iter().map(|s| s.default).collect();
        Box::new(AdditiveSynthInstance::new(
            host.sample_rate,
            host.max_block_size as usize,
            values,
        ))
    }
}
