//! oxitone-instruments — first-party instruments implemented on the unified
//! Plugin ABI 1.0 (`oxitone_graph::Plugin` / `OxiPluginEntryV1`) contract.
//! Every instrument validates its own configuration (`validate_config`),
//! creates configured instances via `try_create_v3`, and can be packaged as a
//! standalone `.oxp` plugin with zero host backdoors.

#[cfg(feature = "instruments-full")]
pub mod additive;
mod block;
mod control_ramp;
pub mod drumkit;
mod glide;
pub mod multisampler;
#[cfg(feature = "instruments-full")]
pub mod noise;
mod params;
mod sample_voice;
pub mod sampler;
#[cfg(feature = "instruments-full")]
pub mod slicer;
mod synth_gain;
mod voice_filter;
pub mod wavetable;

use std::sync::Arc;

use oxitone_graph::abi::Plugin;
use oxitone_graph::StateSchemaId;

#[cfg(feature = "instruments-full")]
pub use additive::AdditiveSynthPlugin;
pub use drumkit::DrumkitPlugin;
pub use multisampler::state as multisampler_state;
#[cfg(feature = "instruments-full")]
pub use noise::NoiseSynthPlugin;
pub use sampler::SamplerPlugin;
#[cfg(feature = "instruments-full")]
pub use slicer::SlicerPlugin;
pub use wavetable::WavetableSynthPlugin;

pub const WAVETABLE_PLUGIN_ID: &str = "oxitone.wavetable";
pub const ADDITIVE_PLUGIN_ID: &str = "oxitone.additive";
pub const NOISE_PLUGIN_ID: &str = "oxitone.noise";
pub const SAMPLER_PLUGIN_ID: &str = "oxitone.sampler";
pub const MULTISAMPLER_PLUGIN_ID: &str = multisampler_state::PLUGIN_ID;
pub const DRUMKIT_PLUGIN_ID: &str = drumkit::state::PLUGIN_ID;
pub const SLICER_PLUGIN_ID: &str = "oxitone.slicer";
pub const SLICER_STATE_SCHEMA_ID: StateSchemaId = StateSchemaId::new("oxitone.slicer.slices@1");

/// Fast deterministic branchless `sin(2π * phase)` for normalized `phase` in `[0, 1)`.
#[inline(always)]
pub fn fast_sin_unit(phase: f64) -> f32 {
    let q = (phase * 4.0) as f32;
    let u = q.min(2.0 - q).max(q - 4.0);
    let u2 = u * u;
    #[expect(
        clippy::approx_constant,
        reason = "The polynomial's linear coefficient is one f32 ULP below FRAC_PI_2"
    )]
    let poly = 1.570_796_3
        + u2 * (-0.645_963_6 + u2 * (0.079_689_68 + u2 * (-0.004_673_76 + u2 * 0.000_151_48)));
    u * poly
}

/// First-party instrument plugin version (ABI plugin version, not crate version).
pub const BUILTIN_PLUGIN_VERSION: &str = "1.0.0";

/// All enabled first-party instrument plugins, ready for `PluginRegistry::register`.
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

/// Look up a single first-party instrument plugin by `pluginId` (used by OXP packaging).
pub fn plugin_by_id(plugin_id: &str) -> Option<Arc<dyn Plugin>> {
    builtin_plugins()
        .into_iter()
        .find(|p| p.descriptor().plugin_id == plugin_id)
}

#[cfg(test)]
#[path = "../tests/unit/testutil.rs"]
pub(crate) mod testutil;

#[cfg(all(test, feature = "instruments-full"))]
#[path = "../tests/unit/synth_continuity.rs"]
mod synth_continuity;
