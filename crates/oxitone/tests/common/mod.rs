#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::PathBuf;

use oxitone::{
    wire::{
        ChannelSpec, InstrumentRef, NoteSpec, PatternClipSpec, PatternSpec, TempoSegment,
        TimeSignatureSegment, TrackSpec,
    },
    AudioBackend, Beat, Engine, EngineOptions, ProjectSnapshot, PROTOCOL_VERSION,
};

pub fn beat(n: i64, d: u32) -> Beat {
    Beat::new(n, d).unwrap()
}

pub fn base_snapshot() -> ProjectSnapshot {
    ProjectSnapshot {
        protocol_version: PROTOCOL_VERSION.to_string(),
        revision: 1,
        id: "prj_rust_host".into(),
        name: None,
        sample_rate: 48_000,
        block_size: 128,
        seed: 7,
        tempo_map: vec![TempoSegment {
            start_beat: Beat::ZERO,
            bpm: 120.0,
            curve: None,
        }],
        time_signature_map: vec![TimeSignatureSegment {
            start_bar: 1,
            numerator: 4,
            denominator: 4,
        }],
        markers: vec![],
        tracks: vec![],
        patterns: vec![],
        pattern_clips: vec![],
        sample_clips: vec![],
        samples: vec![],
        channels: vec![],
        mixer_channels: vec![],
        automation: vec![],
        automation_clips: None,
    }
}

pub fn playable_snapshot(plugin_id: &str, plugin_version: &str) -> ProjectSnapshot {
    let mut snapshot = base_snapshot();
    snapshot.tracks.push(TrackSpec {
        id: "trk_a".into(),
        name: None,
        channel_ids: vec!["chn_a".into()],
        tempo: None,
        pattern_clip_ids: vec!["pcl_a".into()],
        sample_clip_ids: vec![],
        enabled: None,
        mute: None,
        solo: None,
        midi_channel: None,
    });
    snapshot.patterns.push(PatternSpec {
        id: "pat_a".into(),
        name: None,
        length_beats: beat(4, 1),
        notes: vec![
            NoteSpec {
                id: None,
                pitch: 60,
                start: beat(0, 1),
                duration: beat(1, 1),
                velocity: 0.9,
                off_velocity: None,
                chance: None,
                voice: None,
                tags: None,
                origin_key: None,
            },
            NoteSpec {
                id: None,
                pitch: 64,
                start: beat(1, 1),
                duration: beat(1, 1),
                velocity: 0.9,
                off_velocity: None,
                chance: None,
                voice: None,
                tags: None,
                origin_key: None,
            },
        ],
        parts: None,
    });
    snapshot.pattern_clips.push(PatternClipSpec {
        id: "pcl_a".into(),
        pattern_id: "pat_a".into(),
        track_id: "trk_a".into(),
        start_beat: beat(0, 1),
        duration_beats: Some(beat(4, 1)),
        source_offset_beats: None,
        loop_count: None,
        last_beat: None,
        transpose: None,
        velocity_scale: None,
        probability: None,
        source_seed: None,
        enabled: None,
    });
    snapshot.channels.push(ChannelSpec {
        output_routes: None,
        midi_routes: None,
        id: "chn_a".into(),
        name: None,
        instrument: InstrumentRef {
            instance_id: None,
            plugin_id: plugin_id.into(),
            plugin_version: plugin_version.into(),
            parameters: BTreeMap::new(),
            resources: None,
            state: None,
        },
        effect_chain: vec![],
        level: 1.0,
        pan: 0.0,
        swing: None,
        mixer_channel_id: "mix_master".into(),
        mute: None,
        solo: None,
    });
    snapshot
}

pub fn simulated_engine() -> Engine {
    Engine::new(Some(EngineOptions {
        audio_backend: Some(AudioBackend::Simulated),
        render_ahead_blocks: Some(8),
        ..Default::default()
    }))
    .unwrap()
}

pub fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/tmp/oxitone-crate-tests")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
