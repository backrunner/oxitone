use super::{
    tuning_tests::{configured, notes},
    WavetableSynthPlugin,
};
use crate::testutil::*;
use oxitone_graph::{PluginInstance, ProcessContext, TransportInfo};
use serde_json::json;
use std::collections::BTreeMap;

pub(super) fn synth(params: &[(&str, f64)], state: serde_json::Value) -> Box<dyn PluginInstance> {
    let values: BTreeMap<_, _> = params.iter().map(|(id, v)| ((*id).into(), *v)).collect();
    create_v3(
        &WavetableSynthPlugin,
        &host(),
        &values,
        None,
        Some(&state),
        None,
    )
    .unwrap()
}

pub(super) fn amplitude(pcm: &[f32], hz: f64) -> f64 {
    let (mut s, mut c) = (0., 0.);
    for (i, x) in pcm.iter().enumerate() {
        let (sin, cos) = (std::f64::consts::TAU * hz * i as f64 / 48_000.).sin_cos();
        s += sin * f64::from(*x);
        c += cos * f64::from(*x);
    }
    2. * s.hypot(c) / pcm.len() as f64
}

#[test]
fn fm_foldback_is_suppressed_without_losing_the_first_sideband() {
    // Carrier 1760 Hz, modulator 7040 Hz. Sideband 4 at 29920 aliases to 18080.
    let mut reference = 0.;
    for (factor, delay) in [(1, 0), (2, 24), (4, 36)] {
        let mut inst = synth(
            &[
                ("oscA.wavetable", 0.),
                ("oscA.octave", 2.),
                ("oscB.wavetable", 0.),
                ("oscB.octave", 4.),
                ("fm", 1.),
                ("filter.cutoff", 20000.),
                ("amp.sustain", 1.),
            ],
            json!({"version":1,"oversampling":factor}),
        );
        assert_eq!(inst.latency_frames(), delay);
        let (left, right) = run(&mut inst, &notes());
        assert_eq!(left, right);
        let pcm = &left[24000..48000];
        let alias = amplitude(pcm, 18080.);
        let wanted = amplitude(pcm, 8800.);
        eprintln!(
            "{factor}x alias {:.2} dBFS, sideband {:.2} dBFS",
            20. * alias.log10(),
            20. * wanted.log10()
        );
        assert!(wanted > 0.2 && wanted < 0.42);
        if factor == 1 {
            reference = alias;
            assert!(reference > 0.01);
        } else {
            assert!(
                alias < reference * 0.01,
                "{factor}x alias {alias} vs {reference}"
            );
        }
        inst.reset();
        assert_eq!(run(&mut inst, &notes()).0, left);
    }
}

#[test]
fn custom_c_scans_mixed_lengths_and_rejects_unsupported_state() {
    let cycle = |n: usize, h: f64| {
        (0..n)
            .map(|i| 0.2 + 0.7 * (std::f64::consts::TAU * i as f64 * h / n as f64).sin())
            .collect::<Vec<_>>()
    };
    let state = json!({"version":1,"oversampling":1,"oscC":[cycle(32,1.),cycle(97,2.)]});
    for (position, expected) in [(0., [0.39, 0.]), (0.5, [0.195, 0.195]), (1., [0., 0.39])] {
        let mut inst = synth(
            &[
                ("oscA.level", 0.),
                ("oscC.level", 1.),
                ("oscC.position", position),
                ("amp.sustain", 1.),
            ],
            state.clone(),
        );
        let (left, right) = run(&mut inst, &notes());
        assert_eq!(left, right);
        let pcm = &left[24000..];
        assert!(amplitude(pcm, 0.) < 1e-6);
        for (hz, target) in [440., 880.].into_iter().zip(expected) {
            assert!((amplitude(pcm, hz) - target).abs() < 0.01);
        }
    }
    for bad in [
        json!({"version":2,"oversampling":1}),
        json!({"version":1,"oversampling":3}),
        json!({"version":1,"oversampling":2,"oscA":[]}),
        json!({"version":1,"oversampling":2,"oscC":[[1,2,3]]}),
        json!({"version":1,"oversampling":1,"oscB":[vec![1.1;32]]}),
        json!({"version":1,"oversampling":1,"extra":false}),
    ] {
        assert!(create_v3(
            &WavetableSynthPlugin,
            &host(),
            &BTreeMap::new(),
            None,
            Some(&bad),
            None
        )
        .is_err());
    }
}

#[test]
fn serial_parallel_and_split_route_distinct_signals_and_leave_sub_alone() {
    let render = |routing, sub_only| {
        let mut instance = configured(&[
            ("oscA.level", if sub_only { 0. } else { 1. }),
            ("oscB.level", 0.),
            ("oscC.level", if sub_only { 0. } else { 0.7 }),
            ("oscC.wavetable", 0.),
            ("oscC.octave", 2.),
            ("filter.cutoff", 600.),
            ("filter2.routing", routing),
            ("filter2.type", 1.),
            ("filter2.cutoff", 1050.),
            ("filter2.mix", 0.8),
            ("sub.level", if sub_only { 0.5 } else { 0. }),
        ]);
        run(&mut instance, &notes()).0
    };
    let sub = render(0., true);
    let mut previous = vec![render(0., false)];
    for mode in 1..=3 {
        assert_eq!(render(mode as f64, true), sub);
        let output = render(mode as f64, false);
        for other in &previous {
            let diff: Vec<_> = output.iter().zip(other).map(|(a, b)| a - b).collect();
            assert!(rms(&diff) > 0.005);
        }
        previous.push(output);
    }
}

fn tempo_probe(block: usize, bpm: f64, mode: f64) -> Vec<f32> {
    clocked_probe(block, mode, true, |seconds| seconds * bpm / 60.)
}

/// Renders one second of an LFO 3 level route on a clock given as beats over seconds.
fn clocked_probe(
    block: usize,
    mode: f64,
    constant: bool,
    beat_at: impl Fn(f64) -> f64,
) -> Vec<f32> {
    let mut inst = synth(
        &[
            ("oscA.level", 0.),
            ("oscC.wavetable", 0.),
            ("oscC.level", 0.5),
            ("mod.15.source", 13.),
            ("mod.15.target", 15.),
            ("mod.15.amount", 0.5),
            ("lfo3.count", 2.),
            ("lfo3.point1", -1.),
            ("lfo3.point2", 1.),
            ("lfo3.mode", mode),
            ("lfo3.beats", 1.),
            ("amp.sustain", 1.),
        ],
        json!({"version":1,"oversampling":2}),
    );
    let mut pcm = vec![0.; 48000];
    for (i, left) in pcm.chunks_mut(block).enumerate() {
        let mut right = vec![0.; block];
        let notes = [note_on(17, 69, 1.)];
        let seconds = (i * block) as f64 / 48000.;
        let left_frames = left.len();
        inst.process(&mut ProcessContext {
            frames: left.len(),
            sample_rate: 48000.,
            inputs: &[],
            outputs: &mut [left, &mut right],
            note_events: if i == 0 { &notes } else { &[] },
            parameter_events: &[],
            sidechain: None,
            transport: Some(TransportInfo {
                bpm: (beat_at(seconds + 1e-6) - beat_at(seconds)) * 60. / 1e-6,
                block_start_frame: (i * block) as u64,
                block_start_beat: beat_at(seconds),
                block_end_beat: beat_at(seconds + left_frames as f64 / 48000.),
                is_playing: true,
                tempo_is_constant: constant,
                seeked: false,
                loop_active: false,
                beat_lock: false,
                sync_rate_beats: 0.,
            }),
        });
    }
    pcm
}

#[test]
fn final_route_tracks_tempo_and_one_shot_holds_across_uneven_blocks() {
    let looped = tempo_probe(128, 120., 0.);
    assert_eq!(looped, tempo_probe(53, 120., 0.));
    assert!(rms(&looped[11500..12500]) > 0.43);
    assert!(rms(&looped[23500..24500]) < 0.005);
    assert!(rms(&tempo_probe(128, 60., 0.)[23500..24500]) > 0.43);
    assert!(rms(&tempo_probe(128, 120., 1.)[35000..36000]) > 0.43);
}

#[test]
fn synced_curves_follow_a_tempo_ramp_at_any_block_size() {
    // 60 BPM rising by 240 BPM per second: LFO 3 passes three cycles.
    let ramp = |seconds: f64| seconds + 2. * seconds * seconds;
    let fine = clocked_probe(32, 0., false, ramp);
    let coarse = clocked_probe(1024, 0., false, ramp);
    let error: Vec<f32> = fine.iter().zip(&coarse).map(|(a, b)| a - b).collect();
    assert!(rms(&error) < 0.01 * rms(&fine), "{}", rms(&error));
}
