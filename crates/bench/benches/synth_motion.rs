//! Native synth at 48 kHz / stereo / 128 frames. No device or mixer in this microbench.
use criterion::{criterion_group, criterion_main, Criterion};
use oxitone_core::wire::ResampleQuality;
use oxitone_graph::{
    CreateContext, HostContext, NoteEvent, NoteEventKind, Plugin, PluginResources, ProcessContext,
};
use oxitone_instruments::wavetable::WavetableSynthPlugin;
use std::collections::BTreeMap;
use std::hint::black_box;

fn benchmark(c: &mut Criterion) {
    let host = HostContext {
        sample_rate: 48000.,
        max_block_size: 128,
    };
    let mut group = c.benchmark_group("instruments/synth_motion");
    for voices in [8, 32] {
        for mode in [
            "default",
            "full",
            "electronic",
            "layers",
            "layers_2x",
            "layers_4x",
            "hybrid",
        ] {
            let mut values = BTreeMap::from([("amp.sustain".into(), 0.7)]);
            if mode != "default" {
                values.extend(
                    [
                        ("oscA.unison", 7.),
                        ("oscB.unison", 3.),
                        ("osc.mix", 0.2),
                        ("oscA.morphTo", 4.),
                        ("oscA.position", 0.3),
                        ("oscA.phaseSpread", 0.7),
                        ("oscB.morphTo", 5.),
                        ("oscB.position", 0.2),
                        ("sub.level", 0.1),
                        ("noise.level", 0.01),
                        ("lfo.rateHz", 4.7),
                        ("lfo.pitch", 0.1),
                        ("lfo.cutoff", 12.),
                        ("lfo.positionA", 0.2),
                        ("lfo.positionB", -0.1),
                        ("lfo.level", 0.2),
                    ]
                    .map(|(k, v)| (k.into(), v)),
                );
            }
            if mode == "electronic" || mode.starts_with("layers") {
                values.extend(
                    [
                        ("oscA.octave", 1.),
                        ("oscB.octave", -1.),
                        ("sub.wave", 4.),
                        ("sub.octave", -2.),
                        ("oscA.bank", 2.),
                        ("oscA.warpMode", 2.),
                        ("oscA.warp", 0.4),
                        ("fm", 0.2),
                        ("amp.decayCurve", -0.5),
                        ("mod.0.source", 2.),
                        ("mod.0.target", 2.),
                        ("mod.0.amount", 0.2),
                        ("mod.1.source", 5.),
                        ("mod.1.target", 6.),
                        ("mod.1.amount", 0.3),
                    ]
                    .map(|(k, v)| (k.into(), v)),
                );
            }
            if mode.starts_with("layers") {
                values.extend(
                    [
                        ("oscC.level", 0.3),
                        ("oscC.unison", 3.),
                        ("oscC.pitch", 7.),
                        ("filter2.routing", 2.),
                        ("filter2.type", 2.),
                        ("lfo3.beats", 0.5),
                        ("mod.8.source", 13.),
                        ("mod.8.target", 15.),
                        ("mod.8.amount", 0.2),
                        ("mod.15.source", 14.),
                        ("mod.15.target", 19.),
                        ("mod.15.amount", 0.4),
                    ]
                    .map(|(k, v)| (k.into(), v)),
                );
            }
            let state = match mode {
                "hybrid" => {
                    values.extend([
                        ("oscA.unison".into(), 1.),
                        ("oscB.unison".into(), 1.),
                        ("oscC.level".into(), 0.15),
                    ]);
                    let pcm = (0..4096)
                        .map(|i| (i as f64 * std::f64::consts::TAU / 128.).sin())
                        .collect::<Vec<_>>();
                    Some(serde_json::json!({"version":1,"oversampling":1,"layers":{
                        "oscA":{"source":{"mode":"granular","pcm":pcm,"sampleRate":48000,"rootHz":375}},
                        "oscB":{"source":{"mode":"spectral","pcm":pcm,"sampleRate":48000,"rootHz":375}},
                        "oscC":{"warp2":{"mode":"bend","amount":0.4}}
                    },"performance":{"keyRatio":0.5,"buses":[{"sends":[1,0,0,0],"drive":0.3},{"sends":[0,1,1,1]}]}}))
                }
                "layers_2x" => Some(serde_json::json!({"version":1,"oversampling":2})),
                "layers_4x" => Some(serde_json::json!({"version":1,"oversampling":4})),
                _ => None,
            };
            let resources = PluginResources::new();
            let mut synth = WavetableSynthPlugin
                .try_create_v3(&CreateContext {
                    host: &host,
                    resample_quality: ResampleQuality::Sinc256,
                    parameters: &values,
                    state: state.as_ref(),
                    resources: &resources,
                    callbacks: None,
                })
                .unwrap();
            let events = (0..voices)
                .map(|i| NoteEvent {
                    frame_offset: 17,
                    kind: NoteEventKind::NoteOn,
                    pitch: 48 + i,
                    velocity: 0.6,
                    event_token: i as u64 + 1,
                })
                .collect::<Vec<_>>();
            let (mut left, mut right) = ([0.; 128], [0.; 128]);
            synth.process(&mut ProcessContext {
                frames: 128,
                sample_rate: 48000.,
                inputs: &[],
                outputs: &mut [&mut left, &mut right],
                note_events: &events,
                parameter_events: &[],
                sidechain: None,
                transport: None,
            });
            group.bench_function(format!("{}_{}_voices_128", mode, voices), |b| {
                b.iter(|| {
                    synth.process(&mut ProcessContext {
                        frames: 128,
                        sample_rate: 48000.,
                        inputs: &[],
                        outputs: &mut [&mut left, &mut right],
                        note_events: &[],
                        parameter_events: &[],
                        sidechain: None,
                        transport: None,
                    });
                    black_box((&left, &right));
                });
            });
            assert!(left.iter().any(|v| v.abs() > 0.001));
        }
    }
    group.finish();
}
criterion_group!(benches, benchmark);
criterion_main!(benches);
