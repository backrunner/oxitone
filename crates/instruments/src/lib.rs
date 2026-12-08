//! oxitone-instruments — built-in instruments as statically linked Plugin ABI
//! v1 plugins (`.agents/docs/02-domain-spec.md` §内置音源, `08-plugin-abi.md`):
//! WavetableSynth, Sampler, Multisampler, and Slicer share the exact
//! [`Plugin`]/[`PluginInstance`] contract with third-party dylib plugins —
//! there is no private built-in path.
//!
//! ## Host integration: sample and config injection
//!
//! ABI v1 `Plugin::create` only carries [`HostContext`] (sample rate and max
//! block size); it cannot see sample assets or an `InstrumentRef`'s initial
//! parameters, `resources`, or structured `state`. Built-ins therefore expose
//! an additional control-thread entry point, [`create_builtin_instance`],
//! which the graph compiler calls when it compiles a channel whose
//! `pluginId` is one of the built-ins:
//!
//! - initial `parameters` are validated against the descriptor (unknown,
//!   out-of-range, or non-finite values are `InvalidProject`),
//! - sample references (`Sampler`'s `resources["sample"]`, `Slicer`'s
//!   `state.sampleId`) resolve through the host-provided [`SampleProvider`]
//!   (missing assets are `AssetUnavailable`),
//! - the Slicer's structured state is parsed and resolved — including
//!   `onset-v1` detection — into an immutable frame-interval slice table
//!   before `prepare`, so `process` only reads preallocated state.
//!
//! Third-party plugins keep using plain `Plugin::create` plus parameter
//! events. The registry wiring (`PluginRegistry::with_builtins`) lives in
//! `oxitone-graph` and consumes [`builtin_plugins`].

#[cfg(feature = "instruments-full")]
pub mod additive;
mod block;
pub mod drumkit;
pub mod multisampler;
#[cfg(feature = "instruments-full")]
pub mod noise;
mod params;
mod sample_voice;
pub mod sampler;
#[cfg(feature = "instruments-full")]
pub mod slicer;
pub mod wavetable;

use std::collections::BTreeMap;
use std::sync::Arc;

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::Beat;
use oxitone_graph::abi::{HostContext, Plugin, PluginInstance};
use oxitone_samples::PreparedSample;

#[cfg(feature = "instruments-full")]
pub use additive::AdditiveSynthPlugin;
pub use drumkit::DrumkitPlugin;
#[cfg(feature = "instruments-full")]
pub use noise::NoiseSynthPlugin;
pub use sampler::SamplerPlugin;
#[cfg(feature = "instruments-full")]
pub use slicer::SlicerPlugin;
pub use wavetable::WavetableSynthPlugin;

/// `pluginId` of the built-in WavetableSynth.
pub const WAVETABLE_PLUGIN_ID: &str = "oxitone.wavetable";
/// `pluginId` of the built-in AdditiveSynth.
pub const ADDITIVE_PLUGIN_ID: &str = "oxitone.additive";
/// `pluginId` of the built-in NoiseGenerator.
pub const NOISE_PLUGIN_ID: &str = "oxitone.noise";
/// `pluginId` of the built-in Sampler.
pub const SAMPLER_PLUGIN_ID: &str = "oxitone.sampler";
/// `pluginId` of the built-in Drumkit (`oxitone.drumkit`).
pub const DRUMKIT_PLUGIN_ID: &str = oxitone_graph::drumkit::PLUGIN_ID;
/// `pluginId` of the built-in Slicer (mirrors `oxitone_graph::SLICER_PLUGIN_ID`).
pub const SLICER_PLUGIN_ID: &str = oxitone_graph::SLICER_PLUGIN_ID;

/// Fast deterministic branchless `sin(2π * phase)` for normalized `phase` in `[0, 1)`.
/// Uses quarter-wave folding and a 9th-order minimax odd polynomial (max error < 2e-7).
#[inline(always)]
pub fn fast_sin_unit(phase: f64) -> f32 {
    let q = (phase * 4.0) as f32;
    let u = q.min(2.0 - q).max(q - 4.0);
    let u2 = u * u;
    let poly = 1.570_796_3
        + u2 * (-0.645_963_6 + u2 * (0.079_689_68 + u2 * (-0.004_673_76 + u2 * 0.000_151_48)));
    u * poly
}

/// Built-in instrument plugin versions (ABI plugin version, not crate version).
pub const BUILTIN_PLUGIN_VERSION: &str = "1.0.0";

/// Host-provided prepared-sample lookup. Called on the control thread during
/// graph compile (`create_configured`); never reachable from `process`.
pub trait SampleProvider {
    fn prepared_sample(&self, sample_id: &str) -> Option<Arc<PreparedSample>>;

    /// Sinc quality tier used for varispeed sample playback.
    fn resample_quality(&self) -> oxitone_core::wire::ResampleQuality {
        oxitone_core::wire::ResampleQuality::Sinc256
    }
}

/// Compile-time mirror of `InstrumentRef` (04-api-contracts.md). All data is
/// borrowed from the snapshot being compiled; the configured instance copies
/// what it needs before `prepare`.
pub struct InstrumentConfig<'a> {
    pub parameters: &'a BTreeMap<String, f64>,
    pub resources: Option<&'a BTreeMap<String, String>>,
    pub state: Option<&'a serde_json::Value>,
}

impl<'a> InstrumentConfig<'a> {
    /// Config carrying only initial parameters.
    pub fn new(parameters: &'a BTreeMap<String, f64>) -> Self {
        Self {
            parameters,
            resources: None,
            state: None,
        }
    }
}

/// All enabled built-in instrument plugins, ready for `PluginRegistry::register`.
pub fn builtin_plugins() -> Vec<Arc<dyn Plugin>> {
    #[allow(unused_mut)]
    let mut plugins: Vec<Arc<dyn Plugin>> = vec![
        Arc::new(WavetableSynthPlugin),
        Arc::new(SamplerPlugin),
        Arc::new(multisampler::MultisamplerPlugin),
        Arc::new(DrumkitPlugin),
    ];
    #[cfg(feature = "instruments-full")]
    plugins.extend([
        Arc::new(AdditiveSynthPlugin) as Arc<dyn Plugin>,
        Arc::new(NoiseSynthPlugin),
        Arc::new(SlicerPlugin),
    ]);
    plugins
}

/// Create a configured built-in instance from an `InstrumentRef`-shaped
/// config. This is the graph compiler's integration point for built-ins;
/// `beat_to_frame` converts `{ beat }` slice markers through the compiler's
/// baked tempo table (required only when a Slicer state uses beat markers).
pub fn create_builtin_instance(
    plugin_id: &str,
    host: &HostContext,
    config: &InstrumentConfig<'_>,
    samples: &dyn SampleProvider,
    #[cfg_attr(not(feature = "instruments-full"), allow(unused_variables))] beat_to_frame: Option<
        &dyn Fn(Beat) -> Option<u64>,
    >,
) -> Result<Box<dyn PluginInstance>, OxitoneError> {
    match plugin_id {
        oxitone_graph::multisampler::PLUGIN_ID => Ok(Box::new(
            multisampler::MultisamplerPlugin.create_configured(host, config, samples)?,
        )),
        oxitone_graph::drumkit::PLUGIN_ID => Ok(Box::new(
            DrumkitPlugin.create_configured(host, config, samples)?,
        )),
        WAVETABLE_PLUGIN_ID => Ok(Box::new(
            WavetableSynthPlugin.create_configured(host, config)?,
        )),
        #[cfg(feature = "instruments-full")]
        ADDITIVE_PLUGIN_ID => Ok(Box::new(
            AdditiveSynthPlugin.create_configured(host, config)?,
        )),
        #[cfg(feature = "instruments-full")]
        NOISE_PLUGIN_ID => Ok(Box::new(NoiseSynthPlugin.create_configured(host, config)?)),
        SAMPLER_PLUGIN_ID => Ok(Box::new(
            SamplerPlugin.create_configured(host, config, samples)?,
        )),
        #[cfg(feature = "instruments-full")]
        SLICER_PLUGIN_ID => Ok(Box::new(SlicerPlugin.create_configured(
            host,
            config,
            samples,
            beat_to_frame,
        )?)),
        other => Err(OxitoneError::new(
            codes::INVALID_PROJECT,
            format!("{other:?} is not a built-in instrument plugin"),
        )),
    }
}

#[cfg(test)]
#[path = "../tests/unit/testutil.rs"]
pub(crate) mod testutil;
