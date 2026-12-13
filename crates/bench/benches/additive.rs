//! 8-voice × 64-partial additive synthesis at 48 kHz / stereo / 128 frames.
use criterion::{criterion_group, criterion_main, Criterion};
use oxitone_core::wire::ResampleQuality;
use oxitone_graph::{
    CreateContext, HostContext, NoteEvent, NoteEventKind, Plugin, PluginResources, ProcessContext,
};
use oxitone_instruments::additive::AdditiveSynthPlugin;
use std::collections::BTreeMap;
use std::hint::black_box;

fn benchmark(c: &mut Criterion) {
    let host = HostContext {
        sample_rate: 48_000.0,
        max_block_size: 128,
    };
    let values = BTreeMap::from([
        ("partials".into(), 64.0),
        ("rolloff".into(), 0.7),
        ("formant.center".into(), 1400.0),
        ("formant.depth".into(), 0.6),
        ("shimmer".into(), 0.35),
        ("harmonicDecay".into(), 0.4),
        ("spread".into(), 0.5),
        ("amp.attack".into(), 0.005),
        ("amp.sustain".into(), 0.8),
    ]);
    let resources = PluginResources::new();
    let mut synth = AdditiveSynthPlugin
        .try_create_v3(&CreateContext {
            host: &host,
            resample_quality: ResampleQuality::Sinc256,
            parameters: &values,
            state: None,
            resources: &resources,
            callbacks: None,
        })
        .unwrap();
    let events: Vec<_> = (0..8)
        .map(|i| NoteEvent {
            frame_offset: 0,
            kind: NoteEventKind::NoteOn,
            pitch: 48 + i * 3,
            velocity: 0.8,
            event_token: i as u64 + 1,
        })
        .collect();
    let (mut left, mut right) = ([0.0f32; 128], [0.0f32; 128]);
    let mut group = c.benchmark_group("instruments/additive_8_voices_64_partials");
    for reset_each_block in [true, false] {
        let mut block = 0usize;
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
                        synth.reset();
                    }
                    synth.process(&mut ProcessContext {
                        frames: 128,
                        sample_rate: 48_000.0,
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
