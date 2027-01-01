use std::collections::BTreeMap;

use oxitone_graph::abi::{ParameterEvent, PluginInstance};

use super::*;
use crate::testutil::*;

fn configured(pairs: &[(&str, f64)]) -> Box<dyn PluginInstance> {
    let map: BTreeMap<String, f64> = pairs.iter().map(|&(k, v)| (k.into(), v)).collect();
    create_v3(&AdditiveSynthPlugin, &host(), &map, None, None, None).unwrap()
}

fn dft_mag(buf: &[f32], freq_hz: f64, sr: f64) -> f64 {
    let slice = &buf[buf.len() / 4..];
    let n = slice.len();
    let (mut re, mut im, mut win_sum) = (0.0f64, 0.0f64, 0.0f64);
    for (i, &s) in slice.iter().enumerate() {
        let w = 0.5 * (1.0 - (std::f64::consts::TAU * i as f64 / n as f64).cos());
        let phase = std::f64::consts::TAU * freq_hz * i as f64 / sr;
        re += f64::from(s) * w * phase.cos();
        im += f64::from(s) * w * phase.sin();
        win_sum += w;
    }
    2.0 * (re * re + im * im).sqrt() / win_sum.max(1.0)
}

#[test]
fn descriptor_and_config_validation() {
    let d = descriptor();
    assert_eq!(d.plugin_id, "oxitone.additive");
    assert_eq!(d.parameters.len(), params::COUNT);

    let mut bad = BTreeMap::from([("partials".into(), 65.0)]);
    assert!(create_v3(&AdditiveSynthPlugin, &host(), &bad, None, None, None).is_err());

    bad.clear();
    let res = BTreeMap::from([("sample".into(), "smp_1".into())]);
    let samples = MapSamples(BTreeMap::from([(
        "smp_1".into(),
        std::sync::Arc::new(prepared(vec![vec![0.0; 64]], None)),
    )]));
    assert!(create_v3(
        &AdditiveSynthPlugin,
        &host(),
        &bad,
        Some(&res),
        None,
        Some(&samples)
    )
    .is_err());
}

#[test]
fn additive_nyquist_suppresses_aliasing_at_high_notes() {
    let mut inst = configured(&[
        ("partials", 64.0),
        ("rolloff", 0.0),
        ("amp.attack", 0.0),
        ("spread", 0.0),
    ]);
    let mut blocks = silence(40);
    blocks[0].notes.push(note_on(0, 108, 1.0)); // C8 ~ 4186 Hz
    let (l, r) = run(&mut inst, &blocks);
    assert!(l.iter().chain(&r).all(|v| v.is_finite()));
    assert!(rms(&l) > 0.01);
    // Above 0.49 * 48kHz (e.g. 6th harmonic = 25,116 Hz): nothing leaks above Nyquist.
    let fold = 48_000.0 - 6.0 * 4186.01;
    assert!(dft_mag(&l, fold, 48_000.0) < 1e-4);
}

#[test]
fn odd_even_and_stretch_shape_harmonics_predictably() {
    let mut blocks = silence(36);
    blocks[0].notes.push(note_on(0, 69, 1.0)); // A4 = 440 Hz

    let mut odd_only = configured(&[
        ("partials", 8.0),
        ("evenOdd", -1.0),
        ("rolloff", 0.5),
        ("spread", 0.0),
        ("amp.attack", 0.0),
    ]);
    let (l_odd, _) = run(&mut odd_only, &blocks);
    assert!(dft_mag(&l_odd, 880.0, 48_000.0) < 1e-4);
    assert!(dft_mag(&l_odd, 1320.0, 48_000.0) > 0.02);

    let mut stretched = configured(&[
        ("partials", 8.0),
        ("stretch", 0.5),
        ("rolloff", 0.5),
        ("spread", 0.0),
        ("amp.attack", 0.0),
    ]);
    let (l_stretch, _) = run(&mut stretched, &blocks);
    let expected_h2 = 440.0 * 2f64.powf(1.0 + 0.5 * 0.35);
    assert!(dft_mag(&l_stretch, expected_h2, 48_000.0) > 0.02);
    assert!(dft_mag(&l_stretch, 880.0, 48_000.0) < 0.01);
}

#[test]
fn harmonic_decay_damps_upper_partials_over_time() {
    let mut inst = configured(&[
        ("partials", 32.0),
        ("rolloff", 0.2),
        ("harmonicDecay", 1.0),
        ("amp.attack", 0.0),
        ("amp.sustain", 1.0),
        ("spread", 0.0),
    ]);
    let mut blocks = silence(160);
    blocks[0].notes.push(note_on(0, 57, 1.0)); // A3 = 220 Hz
    let (l, _) = run(&mut inst, &blocks);
    let early = dft_mag(&l[0..2560], 220.0 * 16.0, 48_000.0);
    let late = dft_mag(&l[l.len() - 2560..], 220.0 * 16.0, 48_000.0);
    assert!(early > late * 2.5, "early={early} late={late}");
}

#[test]
fn mono_legato_glide_and_reset_are_deterministic() {
    let mut inst = configured(&[
        ("voiceMode", 2.0), // legato
        ("glide", 0.05),
        ("amp.attack", 0.0),
    ]);
    let mut blocks = silence(20);
    blocks[0].notes.push(note_on(0, 60, 0.9));
    blocks[4].notes.push(note_on(0, 72, 0.9));
    blocks[10].params.push(ParameterEvent {
        frame_offset: 0,
        parameter_id: "formant.center",
        value: 2400.0,
    });
    blocks[14].notes.push(note_off(0, 72));
    blocks[16].notes.push(note_off(0, 60));

    let first = run(&mut inst, &blocks);
    assert!(rms(&first.0) > 0.02);
    inst.reset();
    // Parameter state carries updated formant.center across reset; re-configure baseline check:
    let mut clean = configured(&[("voiceMode", 2.0), ("glide", 0.05), ("amp.attack", 0.0)]);
    let a = run(&mut clean, &silence(1));
    assert_eq!(rms(&a.0), 0.0);
    let b = run(&mut clean, &blocks[..4]);
    clean.reset();
    let c = run(&mut clean, &blocks[..4]);
    assert_eq!(b, c);
}

#[test]
fn block_size_parity_during_parameter_smoothing() {
    let map = BTreeMap::from([("amp.attack".into(), 0.0), ("amp.sustain".into(), 0.9)]);
    let mut wide = create_v3(
        &AdditiveSynthPlugin,
        &HostContext {
            sample_rate: 48_000.0,
            max_block_size: 128,
        },
        &map,
        None,
        None,
        None,
    )
    .unwrap();
    let mut narrow = create_v3(
        &AdditiveSynthPlugin,
        &HostContext {
            sample_rate: 48_000.0,
            max_block_size: 32,
        },
        &map,
        None,
        None,
        None,
    )
    .unwrap();

    let (mut l128, mut r128) = ([0.0f32; 128], [0.0f32; 128]);
    let note = [note_on(0, 60, 0.9)];
    let param = [
        ParameterEvent {
            frame_offset: 0,
            parameter_id: "rolloff",
            value: 0.25,
        },
        ParameterEvent {
            frame_offset: 0,
            parameter_id: "formant.center",
            value: 3200.0,
        },
    ];
    wide.process(&mut oxitone_graph::abi::ProcessContext {
        frames: 128,
        sample_rate: 48_000.0,
        inputs: &[],
        outputs: &mut [&mut l128, &mut r128],
        note_events: &note,
        parameter_events: &param,
        sidechain: None,
        transport: None,
    });

    let mut l32_all = Vec::new();
    let mut r32_all = Vec::new();
    for b in 0..4 {
        let (mut l32, mut r32) = ([0.0f32; 32], [0.0f32; 32]);
        narrow.process(&mut oxitone_graph::abi::ProcessContext {
            frames: 32,
            sample_rate: 48_000.0,
            inputs: &[],
            outputs: &mut [&mut l32, &mut r32],
            note_events: if b == 0 { &note } else { &[] },
            parameter_events: if b == 0 { &param } else { &[] },
            sidechain: None,
            transport: None,
        });
        l32_all.extend_from_slice(&l32);
        r32_all.extend_from_slice(&r32);
    }
    assert_eq!(&l128[..], &l32_all[..]);
    assert_eq!(&r128[..], &r32_all[..]);
}

#[test]
fn harmonic_decay_parity_across_non_32_block_sizes() {
    let map = BTreeMap::from([("harmonicDecay".into(), 0.8), ("amp.attack".into(), 0.0)]);
    let mut wide = create_v3(
        &AdditiveSynthPlugin,
        &HostContext {
            sample_rate: 48_000.0,
            max_block_size: 128,
        },
        &map,
        None,
        None,
        None,
    )
    .unwrap();
    let mut small = create_v3(
        &AdditiveSynthPlugin,
        &HostContext {
            sample_rate: 48_000.0,
            max_block_size: 20,
        },
        &map,
        None,
        None,
        None,
    )
    .unwrap();
    let note = [note_on(0, 60, 0.9)];
    let (mut l128, mut r128) = (vec![0.0f32; 640], vec![0.0f32; 640]);
    for b in 0..5 {
        let (mut l, mut r) = ([0.0f32; 128], [0.0f32; 128]);
        wide.process(&mut oxitone_graph::abi::ProcessContext {
            frames: 128,
            sample_rate: 48_000.0,
            inputs: &[],
            outputs: &mut [&mut l, &mut r],
            note_events: if b == 0 { &note } else { &[] },
            parameter_events: &[],
            sidechain: None,
            transport: None,
        });
        l128[b * 128..(b + 1) * 128].copy_from_slice(&l);
        r128[b * 128..(b + 1) * 128].copy_from_slice(&r);
    }
    let (mut l20, mut r20) = (vec![0.0f32; 640], vec![0.0f32; 640]);
    for b in 0..32 {
        let (mut l, mut r) = ([0.0f32; 20], [0.0f32; 20]);
        small.process(&mut oxitone_graph::abi::ProcessContext {
            frames: 20,
            sample_rate: 48_000.0,
            inputs: &[],
            outputs: &mut [&mut l, &mut r],
            note_events: if b == 0 { &note } else { &[] },
            parameter_events: &[],
            sidechain: None,
            transport: None,
        });
        l20[b * 20..(b + 1) * 20].copy_from_slice(&l);
        r20[b * 20..(b + 1) * 20].copy_from_slice(&r);
    }
    let max_delta = l128
        .iter()
        .zip(&l20)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(
        max_delta < 5e-3,
        "non-32 block delta too large: {max_delta}"
    );
}

#[test]
fn pitch_modulation_moves_every_sample() {
    let mut synth = configured(&[
        ("partials", 1.),
        ("amp.attack", 0.),
        ("amp.sustain", 1.),
        ("lfo.rateHz", 8.),
        ("lfo.pitch", 12.),
    ]);
    let mut blocks = silence(330);
    blocks[0].notes.push(note_on(0, 69, 0.8));
    let pcm = run(&mut synth, &blocks).0;
    // Held for 32 samples at a time, the pitch left sidebands at about -69 dB.
    let level = energy_above_db(&pcm[8192..40960], 3000., 48_000.);
    println!("{level:.1} dB");
    assert!(level < -100., "{level:.1} dB");
}
