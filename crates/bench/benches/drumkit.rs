//! 16 pads (with choke groups and per-pad pan) / 16 simultaneous voices.
use criterion::{criterion_group, criterion_main, Criterion};
use oxitone_core::wire::{ResampleQuality, SampleFormat};
use oxitone_graph::{
    CreateContext, HostContext, NoteEvent, NoteEventKind, Plugin, PluginResources,
    PreparedResource, ProcessContext,
};
use oxitone_instruments::drumkit::DrumkitPlugin;
use oxitone_samples::{ChannelLayoutAction, PreparedSample, SampleMetadata};
use std::hint::black_box;
use std::{collections::BTreeMap, sync::Arc};

fn benchmark(c: &mut Criterion) {
    let signal = (0..48000)
        .map(|i| (std::f64::consts::TAU * 180.0 * i as f64 / 48000.0).sin() as f32 * 0.08)
        .collect();
    let sample = Arc::new(PreparedSample {
        channels: vec![signal],
        sample_rate: 48000,
        loop_points: None,
        musical_length_beats: None,
        metadata: SampleMetadata {
            sha256: "00".repeat(32),
            format: SampleFormat::Wav,
            source_sample_rate: 48000,
            source_channels: 1,
            source_bit_depth: Some(32),
            channel_layout_action: ChannelLayoutAction::Kept,
            decoder: None,
        },
    });
    let roles = ["kick", "snare", "hat", "tom", "cymbal", "perc"];
    let regions: Vec<_> = (0..16)
        .map(|i| {
            let key = 36 + i;
            serde_json::json!({
                "resource": "a",
                "rootKey": key,
                "keyRange": [key, key],
                "velocityRange": [1, 127],
                "role": roles[i as usize % roles.len()],
                "gain": 0.9,
                "pan": ((i as f64 / 15.0) - 0.5) * 0.8,
                "chokeGroup": if i == 6 || i == 10 { 1 } else { 0 }
            })
        })
        .collect();
    let state = serde_json::json!({ "version": 1, "regions": regions });
    let mut resources = PluginResources::new();
    resources.insert("a".into(), PreparedResource::SamplePcm(sample));
    let parameters = BTreeMap::from([("tone".into(), 0.2), ("decay".into(), 0.7)]);
    let host = HostContext {
        sample_rate: 48000.0,
        max_block_size: 128,
    };
    let mut instance = DrumkitPlugin
        .try_create_v3(&CreateContext {
            host: &host,
            resample_quality: ResampleQuality::Sinc256,
            parameters: &parameters,
            state: Some(&state),
            resources: &resources,
            callbacks: None,
        })
        .unwrap();
    let events: Vec<_> = (0..16)
        .map(|i| NoteEvent {
            frame_offset: 0,
            kind: NoteEventKind::NoteOn,
            pitch: 36 + i,
            velocity: 0.85,
            event_token: i as u64 + 1,
        })
        .collect();
    let (mut left, mut right) = ([0.0f32; 128], [0.0f32; 128]);
    let mut group = c.benchmark_group("instruments/drumkit_16_pads_16_voices");
    for reset_each_block in [true, false] {
        let mut block = 0;
        group.bench_function(
            if reset_each_block {
                "reset_first_128"
            } else {
                "sounding_128"
            },
            |b| {
                b.iter(|| {
                    let trigger = reset_each_block || block % 120 == 0;
                    if trigger {
                        instance.reset();
                    }
                    instance.process(&mut ProcessContext {
                        frames: 128,
                        sample_rate: 48000.0,
                        inputs: &[],
                        outputs: &mut [&mut left, &mut right],
                        note_events: if trigger { &events } else { &[] },
                        parameter_events: &[],
                        sidechain: None,
                        transport: None,
                    });
                    black_box((&left, &right));
                    block += 1;
                })
            },
        );
    }
    assert!(left.iter().any(|v| v.abs() > 0.001));
    group.finish();
}

criterion_group!(benches, benchmark);
criterion_main!(benches);
