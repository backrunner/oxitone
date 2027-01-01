//! Built-in WavetableSynth (`oxitone.wavetable`), a statically linked Plugin
//! ABI v1 instrument (02-domain-spec.md §内置 WavetableSynth).

mod audio;
mod banks;
mod instance;
mod modulation;
mod params;
mod performance;
mod state;
mod voice;

pub use banks::{cycle_value, BANK_LABELS};
pub use modulation::{lfo_value, preview_drawn_lfo};
/// Maximum wavetable bank enum index (`0 = pair`, `1..=BANKS`).
pub const BANK_MAX: f64 = banks::BANKS as f64;

/// Source-only preview: one prepared, bandlimited cycle, without creating a voice.
/// Control/UI thread only; allocates the returned drawing samples.
pub fn preview_cycle(
    bank: usize,
    wave: usize,
    target: usize,
    position: f32,
    phase: f64,
    warp_mode: usize,
    warp: f32,
) -> Vec<f32> {
    let tables = WavetableSynthInstance::build_tables(48_000.);
    let (a, b, blend) = if bank == 0 {
        (wave.min(5), target.min(5), position.clamp(0., 1.))
    } else {
        banks::pair(bank.min(banks::BANKS), position)
    };
    let mut reader = oxitone_dsp::oscillator::WavetableReader::new();
    reader.prepare(&tables[a], 50.);
    reader.set_phase(phase);
    (0..=256)
        .map(|_| {
            reader.next_warped(
                &tables[a],
                &tables[b],
                blend,
                48_000. / 256.,
                warp_mode.min(3),
                warp,
                0.,
            )
        })
        .collect()
}

/// Same Sub waveform tables as DSP, displayed at a fixed reference frequency.
pub fn preview_sub_cycle(wave: usize) -> Vec<f32> {
    let tables = WavetableSynthInstance::build_tables(48_000.);
    let table = &tables[banks::sub_table(wave)];
    let mut reader = oxitone_dsp::oscillator::WavetableReader::new();
    reader.prepare(table, 50.);
    (0..=256)
        .map(|_| reader.next(table, 48_000. / 256.))
        .collect()
}

#[cfg(test)]
#[path = "../../tests/unit/wavetable/accuracy.rs"]
mod accuracy_tests;
#[cfg(test)]
#[path = "../../tests/unit/wavetable/advanced.rs"]
mod advanced_tests;
#[cfg(test)]
#[path = "../../tests/unit/wavetable/banks.rs"]
mod bank_tests;
#[cfg(test)]
#[path = "../../tests/unit/wavetable/layers.rs"]
mod layer_tests;
#[cfg(test)]
#[path = "../../tests/unit/wavetable/motion.rs"]
mod motion_tests;
#[cfg(test)]
#[path = "../../tests/unit/wavetable/performance.rs"]
mod performance_tests;
#[cfg(test)]
#[path = "../../tests/unit/wavetable/tests.rs"]
mod tests;
#[cfg(test)]
#[path = "../../tests/unit/wavetable/tuning.rs"]
mod tuning_tests;
#[cfg(test)]
#[path = "../../tests/unit/wavetable/voice.rs"]
mod voice_tests;

use std::sync::OnceLock;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::ParameterSpec;
use oxitone_graph::abi::{CreateContext, HostContext, Plugin, PluginInstance};
use oxitone_graph::descriptor::PluginDescriptor;

pub use instance::WavetableSynthInstance;

static DESCRIPTOR: OnceLock<PluginDescriptor> = OnceLock::new();

/// Process-lifetime descriptor shared by all instances.
pub fn descriptor() -> &'static PluginDescriptor {
    oxitone_graph::cached_descriptor(&DESCRIPTOR, params::descriptor)
}

/// Parameter specs in descriptor order (borrowed from the static descriptor).
pub fn parameter_specs() -> &'static [ParameterSpec] {
    &descriptor().parameters
}

pub struct WavetableSynthPlugin;

impl Plugin for WavetableSynthPlugin {
    // Rust graph routing has a channel-message staging hook. The exported
    // ABI 1 descriptor must not advertise that hook to standalone C hosts.
    fn midi_input(&self) -> bool {
        true
    }

    fn validate_config(
        &self,
        ctx: &oxitone_graph::ConfigValidationContext<'_>,
    ) -> Result<(), OxitoneError> {
        state::Config::parse(ctx.state, ctx.path, ctx.parameters).map(|_| ())
    }

    fn descriptor(&self) -> &'static PluginDescriptor {
        descriptor()
    }

    fn create(&self, host: &HostContext) -> Box<dyn PluginInstance> {
        let values: Vec<f64> = parameter_specs().iter().map(|s| s.default).collect();
        Box::new(WavetableSynthInstance::new(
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
                "oxitone.wavetable does not declare resources",
            ));
        }
        let config = state::Config::parse(ctx.state, "$.state", ctx.parameters)?;
        let values = crate::params::initial_values(parameter_specs(), ctx.parameters)?;
        Ok(Box::new(WavetableSynthInstance::configured(
            ctx.host.sample_rate,
            ctx.host.max_block_size as usize,
            values,
            config,
        )))
    }
}
