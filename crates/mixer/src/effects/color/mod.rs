#[cfg(feature = "effects-full")]
pub mod bass_enhancer;
#[cfg(feature = "effects-full")]
pub mod bitcrush;
#[cfg(feature = "effects-full")]
pub mod clipper;
#[cfg(feature = "effects-full")]
pub mod compactor;
#[cfg(feature = "effects-full")]
pub mod distortion;
#[cfg(feature = "effects-full")]
pub mod exciter;
pub mod saturator;
#[cfg(feature = "effects-full")]
pub mod tape;
#[cfg(feature = "effects-full")]
pub mod warmth;

/// Evaluate tanh(x + bias) - tanh(bias) from the two tanh values.
/// Factoring out tanh(x) preserves the slope near silence. All callers
/// bound the bias to [-1, 1], so the denominator stays away from zero.
#[cfg(feature = "effects-full")]
#[inline]
fn centered_tanh(signal: f64, offset: f64) -> f64 {
    signal * (1. - offset * offset) / (1. + signal * offset)
}

fn validate_gain_config(
    ctx: &oxitone_graph::CreateContext<'_>,
) -> Result<(), oxitone_core::OxitoneError> {
    use oxitone_core::OxitoneError;
    if !ctx.resources.is_empty() {
        return Err(OxitoneError::new(
            "PluginCapabilityUnsupported",
            "plugin does not accept host-prepared resources",
        ));
    }
    if ctx.state.is_some() {
        return Err(OxitoneError::new(
            "PluginConfigInvalid",
            "plugin does not accept structured configuration",
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/unit/effects/color/initial_gain.rs"]
mod initial_gain;
