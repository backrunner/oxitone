//! 8-voice filtered pink/white stereo noise synthesis at 48 kHz / stereo / 128 frames.
use criterion::{criterion_group, criterion_main, Criterion};
use oxitone_core::wire::ResampleQuality;
use oxitone_graph::{
    CreateContext, HostContext, NoteEvent, NoteEventKind, Plugin, PluginResources, ProcessContext,
};
use oxitone_instruments::noise::NoiseSynthPlugin;
use std::collections::BTreeMap;
use std::hint::black_box;

fn benchmark(c: &mut Criterion) {
    run(c, "instruments/noise_8_voices_filtered", &[]);
    run(
        c,
        "instruments/noise_8_voices_motion",
        &[
            ("filter.lowCutHz", 150.),
            ("sweep.enabled", 1.),
            ("sweep.toHz", 380.),
            ("sweep.beats", 1.),
            ("sweep.curve", -0.4),
            ("sweep.fade", -0.7),
            ("drift.cutoff", 12.),
            ("drift.level", 0.3),
            ("drift.pan", 0.25),
        ],
    );
}

fn run(c: &mut Criterion, name: &str, extra: &[(&str, f64)]) {
    let host = HostContext {
        sample_rate: 48_000.0,
        max_block_size: 128,
    };
    let mut values = BTreeMap::from([
        ("color".into(), 1.0),
        ("density".into(), 0.9),
        ("width".into(), 1.0),
        ("filter.type".into(), 0.0),
        ("filter.cutoff".into(), 4800.0),
        ("filter.resonance".into(), 0.35),
        ("amp.attack".into(), 0.005),
        ("amp.sustain".into(), 0.9),
        ("lfo.cutoff".into(), 12.0),
    ]);
    values.extend(extra.iter().map(|&(k, v)| (k.to_owned(), v)));
    let resources = PluginResources::new();
    let mut synth = NoiseSynthPlugin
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
            velocity: 0.85,
            event_token: i as u64 + 1,
        })
        .collect();
    let (mut left, mut right) = ([0.0f32; 128], [0.0f32; 128]);
    let mut group = c.benchmark_group(name);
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
