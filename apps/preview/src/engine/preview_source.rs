//! Control-thread source fingerprint and validation for UI-only refreshes.
use oxitone_core::{
    error::codes,
    wire::{
        AllowPlugins, EffectRef, ParameterScope, ProjectSnapshot, RegisterOxpOptions,
        RegisterPluginOptions,
    },
    OxitoneError,
};
use oxitone_graph::PluginRegistry;
use oxitone_render::preview::{InsertTapSlot, PreviewTelemetry};
use serde_json::{json, Value};

pub fn audio_key(
    snapshot: &ProjectSnapshot,
    base: &str,
    plugins: &[RegisterPluginOptions],
    oxp_plugins: &[RegisterOxpOptions],
    vst3_plugins: &[Value],
    policy: Option<AllowPlugins>,
    load_builtins: Option<bool>,
) -> Result<[u8; 32], OxitoneError> {
    use sha2::{Digest, Sha256};
    let registrations: Vec<_> = plugins
        .iter()
        .map(|p| json!({"path":p.library_path, "manifest":p.manifest, "hash":p.expected_hash}))
        .collect();
    let mut source = json!({
        "snapshot": snapshot,
        "base": base,
        "plugins": registrations,
        "oxpPlugins": oxp_plugins,
        "vst3Plugins": vst3_plugins,
        "policy": policy,
        "loadBuiltins": load_builtins,
    });
    source["snapshot"]["revision"] = json!("0");
    if let Some(channels) = source["snapshot"]["channels"].as_array_mut() {
        for channel in channels {
            normalize_visualizer_effects(channel.get_mut("effectChain"));
        }
    }
    if let Some(buses) = source["snapshot"]["mixerChannels"].as_array_mut() {
        for bus in buses {
            normalize_visualizer_effects(bus.get_mut("inserts"));
        }
    }
    let bytes =
        serde_json::to_vec(&source).map_err(|e| crate::engine::wire::invalid(&e.to_string()))?;
    Ok(Sha256::digest(bytes).into())
}

fn normalize_visualizer_effects(list: Option<&mut Value>) {
    let Some(effects) = list.and_then(Value::as_array_mut) else {
        return;
    };
    for effect in effects {
        let is_visualizer = effect
            .get("pluginId")
            .and_then(Value::as_str)
            .is_some_and(oxitone_mixer::is_visualizer_plugin);
        if is_visualizer {
            if let Some(map) = effect.as_object_mut() {
                map.insert("parameters".into(), json!({}));
                map.remove("mix");
                map.remove("bypass");
            }
        }
    }
}

/// Validate a snapshot before accepting a UI-only refresh so invalid
/// visualizer edits are rejected cleanly without compiling a graph.
pub fn validate_ui_refresh(
    snapshot: &ProjectSnapshot,
    registry: &PluginRegistry,
) -> Result<(), OxitoneError> {
    oxitone_graph::validate::validate_structure(snapshot)?;
    if !registry.has_configured_factories() {
        oxitone_graph::validate(snapshot, registry)?;
        return Ok(());
    }
    for (i, channel) in snapshot.channels.iter().enumerate() {
        for (slot, effect) in channel.effect_chain.iter().enumerate() {
            validate_visualizer_effect(
                registry,
                &format!("$.channels[{i}].effectChain[{slot}]"),
                effect,
            )?;
        }
    }
    for (i, bus) in snapshot.mixer_channels.iter().enumerate() {
        for (slot, effect) in bus.inserts.iter().enumerate() {
            validate_visualizer_effect(
                registry,
                &format!("$.mixerChannels[{i}].inserts[{slot}]"),
                effect,
            )?;
        }
    }
    Ok(())
}

fn validate_visualizer_effect(
    registry: &PluginRegistry,
    path: &str,
    effect: &EffectRef,
) -> Result<(), OxitoneError> {
    let is_ui_only = oxitone_mixer::is_visualizer_plugin(&effect.plugin_id)
        || registry
            .lookup_descriptor(&effect.plugin_id, &effect.plugin_version)
            .is_some_and(|d| d.capabilities.ui_only_params);
    if !is_ui_only {
        return Ok(());
    }
    let descriptor = registry
        .lookup_descriptor(&effect.plugin_id, &effect.plugin_version)
        .ok_or_else(|| {
            OxitoneError::with_path(
                codes::INVALID_PROJECT,
                format!(
                    "unknown plugin {:?}@{}",
                    effect.plugin_id, effect.plugin_version
                ),
                path,
            )
        })?;
    if effect.state.is_some() {
        return Err(OxitoneError::with_path(
            codes::INVALID_PROJECT,
            "effect declares no state schema and cannot carry state",
            format!("{path}.state"),
        ));
    }
    for (id, value) in &effect.parameters {
        let param_path = format!("{path}.parameters.{id}");
        let spec = descriptor
            .parameters
            .iter()
            .find(|spec| &spec.id == id)
            .ok_or_else(|| {
                OxitoneError::with_path(
                    codes::INVALID_PROJECT,
                    format!(
                        "parameter {id:?} is not declared by plugin {:?}",
                        descriptor.plugin_id
                    ),
                    &param_path,
                )
            })?;
        if !value.is_finite() || *value < spec.min || *value > spec.max {
            return Err(OxitoneError::with_path(
                codes::INVALID_PROJECT,
                format!(
                    "parameter {id:?} must be finite within {}..={}, got {value}",
                    spec.min, spec.max
                ),
                param_path,
            ));
        }
    }
    Ok(())
}

/// Update live tap bypass overrides after a UI-only refresh so visualizer
/// bypass toggles take effect immediately without restarting the audio graph.
pub fn sync_visualizer_taps(snapshot: &ProjectSnapshot, telemetry: &PreviewTelemetry) {
    for node in &telemetry.inserts {
        let found: Option<(&str, usize, &EffectRef)> = match &node.slot {
            InsertTapSlot::Channel { channel_id, slot } => snapshot
                .channels
                .iter()
                .find(|c| &c.id == channel_id)
                .and_then(|c| c.effect_chain.get(*slot))
                .map(|effect| (channel_id.as_str(), *slot, effect)),
            InsertTapSlot::Bus { bus_id, slot } => snapshot
                .mixer_channels
                .iter()
                .find(|b| &b.id == bus_id)
                .and_then(|b| b.inserts.get(*slot))
                .map(|effect| (bus_id.as_str(), *slot, effect)),
        };
        let Some((owner_id, slot, effect)) = found else {
            continue;
        };
        let legacy_path = format!("insert.{slot}.bypass");
        let automated = snapshot.automation.iter().any(|lane| {
            let t = &lane.target;
            let typed = effect.instance_id.as_deref().is_some_and(|id| {
                t.entity_id == id
                    && t.parameter_id == "bypass"
                    && t.scope == Some(ParameterScope::EffectHost)
            });
            let legacy =
                t.scope.is_none() && t.entity_id == owner_id && t.parameter_id == legacy_path;
            typed || legacy
        });
        if automated {
            node.tap.set_bypass_override(None);
        } else {
            node.tap
                .set_bypass_override(Some(effect.bypass.unwrap_or(false)));
        }
    }
}
