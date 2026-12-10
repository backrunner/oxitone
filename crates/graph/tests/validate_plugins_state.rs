mod common;

use std::collections::BTreeMap;
use std::sync::Arc;

use common::*;
use oxitone_core::codes;
use oxitone_core::wire::{EffectRef, ProjectSnapshot, SampleFormat, SampleRef};
use oxitone_core::OxitoneError;
use oxitone_graph::{
    validate, ConfigValidationContext, HostContext, Plugin, PluginCapabilities, PluginDescriptor,
    PluginInstance, ProcessContext, StateSchemaId,
};
use serde_json::json;

fn err(
    snapshot: &ProjectSnapshot,
    registry: &oxitone_graph::PluginRegistry,
) -> oxitone_core::OxitoneError {
    validate(snapshot, registry).unwrap_err()
}

fn effect_ref(plugin_id: &str) -> EffectRef {
    EffectRef {
        state: None,
        instance_id: None,
        plugin_id: plugin_id.to_string(),
        plugin_version: PLUGIN_VERSION.to_string(),
        parameters: Default::default(),
        resources: None,
        bypass: None,
        mix: None,
    }
}

struct StatefulMockPlugin {
    descriptor: PluginDescriptor,
}
struct EmptyInstance;
impl PluginInstance for EmptyInstance {
    fn prepare(&mut self, _sample_rate: f64, _max_block_size: u32) {}
    fn process(&mut self, _ctx: &mut ProcessContext<'_>) {}
    fn reset(&mut self) {}
    fn tail_frames(&self) -> u64 {
        0
    }
    fn latency_frames(&self) -> u64 {
        0
    }
}

impl Plugin for StatefulMockPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.descriptor
    }
    fn create(&self, _host: &HostContext) -> Box<dyn PluginInstance> {
        Box::new(EmptyInstance)
    }
    fn validate_config(&self, ctx: &ConfigValidationContext<'_>) -> Result<(), OxitoneError> {
        let state = ctx.state.ok_or_else(|| {
            OxitoneError::with_path(codes::INVALID_PROJECT, "requires state", ctx.path)
        })?;
        let sample_id = state
            .get("sampleId")
            .and_then(|v| v.as_str())
            .ok_or_else(|| {
                OxitoneError::with_path(codes::INVALID_PROJECT, "missing sampleId", ctx.path)
            })?;
        if (ctx.sample_frames)(sample_id).is_none() {
            return Err(OxitoneError::with_path(
                codes::INVALID_PROJECT,
                "unknown sample",
                format!("{}.sampleId", ctx.path),
            ));
        }
        Ok(())
    }
}

#[test]
fn unknown_plugin_and_version_mismatch() {
    let mut s = base_snapshot();
    s.channels[0].instrument.plugin_id = "oxi.unknown".to_string();
    let e = err(&s, &base_registry());
    assert_eq!(e.code, codes::INVALID_PROJECT);
    assert!(e.message.contains("unknown plugin"), "{}", e.message);
    assert_eq!(e.path.as_deref(), Some("$.channels[0].instrument"));

    let mut s = base_snapshot();
    s.channels[0].instrument.plugin_version = "2.0.0".to_string();
    let e = err(&s, &base_registry());
    assert_eq!(e.code, codes::INVALID_PROJECT);
    assert!(e.message.contains("no registered version"), "{}", e.message);
}

#[test]
fn parameter_tables_are_checked_against_descriptors() {
    let registry = base_registry();

    let mut s = base_snapshot();
    s.channels[0]
        .instrument
        .parameters
        .insert("notAParam".to_string(), 1.0);
    let e = err(&s, &registry);
    assert_eq!(e.code, codes::INVALID_PROJECT);
    assert_eq!(
        e.path.as_deref(),
        Some("$.channels[0].instrument.parameters.notAParam")
    );

    let mut s = base_snapshot();
    s.channels[0]
        .instrument
        .parameters
        .insert("gainDb".to_string(), 100.0);
    let e = err(&s, &registry);
    assert!(e.path.as_deref().unwrap().ends_with("parameters.gainDb"));

    let mut s = base_snapshot();
    s.channels[0]
        .instrument
        .parameters
        .insert("gainDb".to_string(), f64::NAN);
    assert_eq!(err(&s, &registry).code, codes::INVALID_PROJECT);

    let mut s = base_snapshot();
    s.channels[0]
        .instrument
        .parameters
        .insert("gainDb".to_string(), -12.0);
    assert!(validate(&s, &registry).is_ok());
}

#[test]
fn kinds_must_match_the_slot() {
    let registry = base_registry();

    let mut s = base_snapshot();
    s.channels[0].instrument.plugin_id = EFFECT_ID.to_string();
    let e = err(&s, &registry);
    assert!(e.message.contains("not an instrument"), "{}", e.message);

    let mut s = base_snapshot();
    s.channels[0].effect_chain.push(effect_ref(SYNTH_ID));
    let e = err(&s, &registry);
    assert!(e.message.contains("not an effect"), "{}", e.message);

    let mut s = base_snapshot();
    s.channels[0].effect_chain.push(effect_ref(EFFECT_ID));
    assert!(validate(&s, &registry).is_ok());

    let mut s = base_snapshot();
    s.mixer_channels[0].inserts.push(effect_ref("oxi.unknown"));
    let e = err(&s, &registry);
    assert_eq!(e.path.as_deref(), Some("$.mixerChannels[0].inserts[0]"));
}

#[test]
fn state_requires_a_declared_schema() {
    let mut s = base_snapshot();
    s.channels[0].instrument.state = Some(json!({ "anything": true }));
    let e = err(&s, &base_registry());
    assert_eq!(e.code, codes::INVALID_PROJECT);
    assert!(e.message.contains("no state schema"), "{}", e.message);
    assert_eq!(e.path.as_deref(), Some("$.channels[0].instrument.state"));
}

#[test]
fn effect_state_requires_a_declared_schema_on_channels_and_buses() {
    for bus in [false, true] {
        let mut s = base_snapshot();
        s.protocol_version = "1.3".into();
        let mut effect = effect_ref(EFFECT_ID);
        effect.state = Some(json!({"opaque": "must not be discarded"}));
        if bus {
            s.mixer_channels[0].inserts.push(effect);
        } else {
            s.channels[0].effect_chain.push(effect);
        }
        let error = err(&s, &base_registry());
        assert_eq!(error.code, codes::INVALID_PROJECT);
        assert!(error.path.unwrap().ends_with(".state"));
    }
}

#[test]
fn polymorphic_plugin_validate_config_and_dynamic_resources() {
    let mut registry = base_registry();
    let desc = PluginDescriptor {
        capabilities: PluginCapabilities {
            supports_state: true,
            supports_resources: true,
            dynamic_resources: true,
            ..Default::default()
        },
        state_schema: Some(StateSchemaId::new("acme.stateful@1")),
        ..instrument_descriptor(
            "acme.stateful",
            PLUGIN_VERSION,
            vec![param("level", 0.0, 2.0, 1.0)],
        )
    };
    registry
        .register(Arc::new(StatefulMockPlugin { descriptor: desc }))
        .unwrap();

    let mut s = base_snapshot();
    s.samples.push(SampleRef {
        id: "smp_0001".to_string(),
        asset_uri: "assets/a.wav".to_string(),
        sha256: "ab".repeat(32),
        format: SampleFormat::Wav,
        sample_rate: 48_000,
        channels: 2,
        frames: 192_000,
        edits: None,
        musical_length_beats: None,
        provenance: None,
    });
    s.channels[0].instrument.plugin_id = "acme.stateful".into();
    // Missing required state rejected by plugin's validate_config.
    assert_eq!(err(&s, &registry).code, codes::INVALID_PROJECT);

    // Unknown sample referenced in state rejected by plugin's validate_config.
    s.channels[0].instrument.state = Some(json!({ "sampleId": "smp_missing" }));
    assert!(err(&s, &registry)
        .path
        .as_deref()
        .unwrap()
        .ends_with(".sampleId"));

    // Valid state + dynamic resource bindings pass; unknown dynamic resource fails.
    s.channels[0].instrument.state = Some(json!({ "sampleId": "smp_0001" }));
    s.channels[0].instrument.resources =
        Some(BTreeMap::from([("pad_0".into(), "smp_0001".into())]));
    assert!(validate(&s, &registry).is_ok());

    s.channels[0].instrument.resources =
        Some(BTreeMap::from([("pad_0".into(), "smp_missing".into())]));
    assert_eq!(err(&s, &registry).code, codes::INVALID_PROJECT);
}
