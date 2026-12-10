//! Slicer polymorphic `Plugin::validate_config` tests migrated from `oxitone-graph`.

use std::collections::BTreeMap;
use std::sync::Arc;

use oxitone_core::codes;
use oxitone_core::wire::{
    ChannelSpec, InstrumentRef, MixerChannelSpec, ProjectSnapshot, SampleFormat, SampleRef,
    TempoSegment, TimeSignatureSegment, TrackSpec,
};
use oxitone_core::Beat;
use oxitone_graph::{validate, PluginRegistry};
use oxitone_instruments::SlicerPlugin;
use serde_json::{json, Value};

fn slicer_snapshot(state: Value) -> (ProjectSnapshot, PluginRegistry) {
    let mut registry = PluginRegistry::new();
    registry.register(Arc::new(SlicerPlugin)).unwrap();
    let beat0 = Beat::new(0, 1).unwrap();
    let snapshot = ProjectSnapshot {
        protocol_version: "1.0".into(),
        revision: 1,
        id: "prj_0001".into(),
        name: None,
        sample_rate: 48_000,
        block_size: 128,
        seed: 1,
        tempo_map: vec![TempoSegment {
            start_beat: beat0,
            bpm: 120.0,
            curve: None,
        }],
        time_signature_map: vec![TimeSignatureSegment {
            start_bar: 1,
            numerator: 4,
            denominator: 4,
        }],
        markers: vec![],
        tracks: vec![TrackSpec {
            id: "trk_0001".into(),
            name: None,
            channel_ids: vec!["chn_0001".into()],
            tempo: None,
            pattern_clip_ids: vec![],
            sample_clip_ids: vec![],
            enabled: None,
            mute: None,
            solo: None,
            midi_channel: None,
        }],
        patterns: vec![],
        pattern_clips: vec![],
        sample_clips: vec![],
        samples: vec![SampleRef {
            id: "smp_0001".into(),
            asset_uri: "assets/a.wav".into(),
            sha256: "ab".repeat(32),
            format: SampleFormat::Wav,
            sample_rate: 48_000,
            channels: 2,
            frames: 192_000,
            edits: None,
            musical_length_beats: None,
            provenance: None,
        }],
        channels: vec![ChannelSpec {
            id: "chn_0001".into(),
            name: None,
            instrument: InstrumentRef {
                instance_id: None,
                plugin_id: "oxitone.slicer".into(),
                plugin_version: "1.0.0".into(),
                parameters: BTreeMap::new(),
                resources: None,
                state: Some(state),
            },
            effect_chain: vec![],
            level: 1.0,
            pan: 0.0,
            swing: None,
            mixer_channel_id: "mix_0001".into(),
            output_routes: None,
            midi_routes: None,
            mute: None,
            solo: None,
        }],
        mixer_channels: vec![MixerChannelSpec {
            insert_routes: None,
            id: "mix_0001".into(),
            name: None,
            level: 1.0,
            balance: 0.0,
            master_send_ratio: None,
            inserts: vec![],
            sends: vec![],
            mute: None,
            solo: None,
        }],
        automation: vec![],
        automation_clips: None,
    };
    (snapshot, registry)
}

#[test]
fn slicer_state_accepts_all_three_slice_sources_and_rejects_invalid() {
    let explicit = json!({
        "sampleId": "smp_0001",
        "playMode": "oneshot",
        "triggerNote": 60,
        "slices": [
            { "start": { "frames": "0" } },
            { "start": { "beat": { "numerator": 1, "denominator": 2 } },
              "end": { "frames": "96000" }, "level": 0.8, "pan": -0.5, "rate": 2.0, "reverse": true }
        ]
    });
    for valid in [
        explicit,
        json!({ "sampleId": "smp_0001", "playMode": "gate", "slices": { "grid": 8 } }),
        json!({ "sampleId": "smp_0001", "playMode": "oneshot",
                "slices": { "onset": { "algorithm": "oxitone.onset.v1", "sensitivity": 0.7 } } }),
    ] {
        let (s, reg) = slicer_snapshot(valid);
        validate(&s, &reg).unwrap();
    }

    for bad in [
        json!({ "sampleId": "smp_0001", "playMode": "gate",
                "slices": { "grid": 8, "onset": { "algorithm": "oxitone.onset.v1" } } }),
        json!({ "sampleId": "smp_0001", "playMode": "gate", "slices": { "grid": 0 } }),
        json!({ "sampleId": "smp_0001", "playMode": "hold", "slices": { "grid": 4 } }),
        json!({ "sampleId": "smp_0001", "playMode": "gate", "triggerNote": 128, "slices": { "grid": 4 } }),
        json!({ "sampleId": "smp_missing", "playMode": "gate", "slices": { "grid": 4 } }),
        json!({ "sampleId": "smp_0001", "playMode": "gate", "slices": [{ "start": { "frames": "999999" } }] }),
    ] {
        let (s, reg) = slicer_snapshot(bad);
        assert_eq!(validate(&s, &reg).unwrap_err().code, codes::INVALID_PROJECT);
    }
}
