//! Polymorphic plugin configuration/state validation (ABI 1.0).
//!
//! Only plugins whose descriptor declares a state schema or `supports_state` may
//! carry state. Plugin-specific validation is delegated exclusively to
//! [`crate::abi::Plugin::validate_config`] — no built-in plugin IDs are hardcoded
//! inside `oxitone-graph`.

use oxitone_core::error::{codes, OxitoneError};
use oxitone_core::wire::ProjectSnapshot;

use crate::abi::ConfigValidationContext;
use crate::registry::PluginRegistry;

fn invalid(path: &str, message: impl Into<String>) -> OxitoneError {
    OxitoneError::with_path(codes::INVALID_PROJECT, message, path)
}

pub(super) fn validate_states(
    snapshot: &ProjectSnapshot,
    registry: &PluginRegistry,
) -> Result<(), OxitoneError> {
    let sample_frames = |id: &str| {
        snapshot
            .samples
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.frames)
    };
    for (i, channel) in snapshot.channels.iter().enumerate() {
        let path = format!("$.channels[{i}].instrument.state");
        let plugin = registry
            .lookup_instance(
                &channel.instrument.plugin_id,
                &channel.instrument.plugin_version,
                channel.instrument.instance_id.as_deref(),
            )
            .expect("instrument references are validated before state");
        let descriptor = plugin.descriptor();
        if channel.instrument.state.is_some()
            && descriptor.state_schema.is_none()
            && !descriptor.capabilities.supports_state
        {
            return Err(invalid(
                &path,
                format!(
                    "plugin {:?} declares no state schema and cannot carry state",
                    channel.instrument.plugin_id
                ),
            ));
        }
        let ctx = ConfigValidationContext {
            path: &path,
            parameters: &channel.instrument.parameters,
            state: channel.instrument.state.as_ref(),
            resources: channel.instrument.resources.as_ref(),
            sample_frames: &sample_frames,
        };
        plugin.validate_config(&ctx)?;

        for (e, effect) in channel.effect_chain.iter().enumerate() {
            let effect_path = format!("$.channels[{i}].effectChain[{e}].state");
            let fx = registry
                .lookup_instance(
                    &effect.plugin_id,
                    &effect.plugin_version,
                    effect.instance_id.as_deref(),
                )
                .expect("validated effect");
            let fx_ctx = ConfigValidationContext {
                path: &effect_path,
                parameters: &effect.parameters,
                state: effect.state.as_ref(),
                resources: effect.resources.as_ref(),
                sample_frames: &sample_frames,
            };
            fx.validate_config(&fx_ctx)?;
        }
    }
    for (i, bus) in snapshot.mixer_channels.iter().enumerate() {
        for (e, insert) in bus.inserts.iter().enumerate() {
            let insert_path = format!("$.mixerChannels[{i}].inserts[{e}].state");
            let fx = registry
                .lookup_instance(
                    &insert.plugin_id,
                    &insert.plugin_version,
                    insert.instance_id.as_deref(),
                )
                .expect("validated insert");
            let fx_ctx = ConfigValidationContext {
                path: &insert_path,
                parameters: &insert.parameters,
                state: insert.state.as_ref(),
                resources: insert.resources.as_ref(),
                sample_frames: &sample_frames,
            };
            fx.validate_config(&fx_ctx)?;
        }
    }
    Ok(())
}
