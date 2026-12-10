use std::collections::BTreeMap;

use oxitone_dsp::biquad::{design, BiquadF64, BiquadKind};
use oxitone_graph::abi::{ParameterEvent, PluginInstance};

use super::*;
use crate::testutil::*;

fn configured(pairs: &[(&str, f64)]) -> Box<dyn PluginInstance> {
    let map: BTreeMap<String, f64> = pairs.iter().map(|&(k, v)| (k.into(), v)).collect();
    create_v3(&NoiseSynthPlugin, &host(), &map, None, None, None).unwrap()
}

fn band_rms(buf: &[f32], kind: BiquadKind, cutoff_hz: f64, sr: f64) -> f64 {
    let coeffs = design(kind, sr, cutoff_hz, std::f64::consts::FRAC_1_SQRT_2, 0.0);
    let mut filter = BiquadF64::new(coeffs);
    let warm = buf.len() / 8;
    let mut acc = 0.0f64;
    let mut count = 0usize;
    for (i, &s) in buf.iter().enumerate() {
        let y = f64::from(filter.next(s));
        if i >= warm {
            acc += y * y;
            count += 1;
        }
    }
    (acc / count.max(1) as f64).sqrt()
}

#[test]
fn descriptor_and_config_validation() {
    let d = descriptor();
    assert_eq!(d.plugin_id, "oxitone.noise");
    assert_eq!(d.parameters.len(), params::COUNT);

    let bad = BTreeMap::from([("color".into(), 9.0)]);
    assert!(create_v3(&NoiseSynthPlugin, &host(), &bad, None, None, None).is_err());

    let empty = BTreeMap::new();
    let res = BTreeMap::from([("sample".into(), "smp_1".into())]);
    let samples = MapSamples(BTreeMap::from([(
        "smp_1".into(),
        std::sync::Arc::new(prepared(vec![vec![0.0; 64]], None)),
    )]));
    assert!(create_v3(
        &NoiseSynthPlugin,
        &host(),
        &empty,
        Some(&res),
        None,
        Some(&samples)
    )
    .is_err());
}

#[test]
fn white_noise_has_broadband_energy_and_low_dc() {
    let mut inst = configured(&[("color", 0.0), ("amp.attack", 0.0), ("level", 1.0)]);
    let mut blocks = silence(160);
    blocks[0].notes.push(note_on(0, 60, 1.0));
    let (l, r) = run(&mut inst, &blocks);
    assert!(l.iter().chain(&r).all(|v| v.is_finite()));
    let steady = &l[1024..];
    let mean = steady.iter().map(|&s| f64::from(s)).sum::<f64>() / steady.len() as f64;
    assert!(mean.abs() < 0.02, "unexpected DC offset {mean}");

    let low = band_rms(steady, BiquadKind::Bandpass, 400.0, 48_000.0);
    let mid = band_rms(steady, BiquadKind::Bandpass, 2_000.0, 48_000.0);
    let high = band_rms(steady, BiquadKind::Bandpass, 8_000.0, 48_000.0);
    assert!(low > 0.05 && mid > 0.05 && high > 0.05);
}

#[test]
fn width_zero_is_mono_and_width_one_is_uncorrelated_stereo() {
    let mut mono = configured(&[("width", 0.0), ("amp.attack", 0.0), ("level", 1.0)]);
    let mut blocks = silence(40);
    blocks[0].notes.push(note_on(0, 60, 1.0));
    let (ml, mr) = run(&mut mono, &blocks);
    let max_diff = ml
        .iter()
        .zip(&mr)
        .map(|(&a, &b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(max_diff < 1e-6, "mono width diff {max_diff}");

    let mut wide = configured(&[("width", 1.0), ("amp.attack", 0.0), ("level", 1.0)]);
    let (wl, wr) = run(&mut wide, &blocks);
    let mut dot = 0.0f64;
    let mut el = 0.0f64;
    let mut er = 0.0f64;
    for (&a, &b) in wl.iter().zip(&wr) {
        let (a, b) = (f64::from(a), f64::from(b));
        dot += a * b;
        el += a * a;
        er += b * b;
    }
    let corr = dot / (el.sqrt() * er.sqrt()).max(1e-12);
    assert!(
        corr.abs() < 0.15,
        "stereo channels overly correlated: {corr}"
    );
}

#[test]
fn colors_follow_spectral_tilt_order() {
    let mut ratios = Vec::new();
    for color in 0..=4 {
        let mut inst = configured(&[
            ("color", color as f64),
            ("width", 0.0),
            ("amp.attack", 0.0),
            ("level", 1.0),
        ]);
        let mut blocks = silence(240);
        blocks[0].notes.push(note_on(0, 60, 1.0));
        let (l, _) = run(&mut inst, &blocks);
        let steady = &l[2048..];
        let low = band_rms(steady, BiquadKind::Lowpass, 500.0, 48_000.0);
        let high = band_rms(steady, BiquadKind::Highpass, 4_000.0, 48_000.0);
        ratios.push((color, high / low.max(1e-9)));
    }
    let r = |idx: usize| ratios.iter().find(|&&(c, _)| c == idx).unwrap().1;
    // Brown < Pink < White < Blue < Violet in high-to-low ratio.
    assert!(
        r(2) < r(1) && r(1) < r(0) && r(0) < r(3) && r(3) < r(4),
        "unexpected color tilt ordering: {ratios:?}"
    );
}

#[test]
fn crackle_density_controls_impulse_activity() {
    let mut sparse = configured(&[("color", 5.0), ("density", 0.05), ("amp.attack", 0.0)]);
    let mut dense = configured(&[("color", 5.0), ("density", 0.95), ("amp.attack", 0.0)]);
    let mut blocks = silence(120);
    blocks[0].notes.push(note_on(0, 60, 1.0));
    let (sl, _) = run(&mut sparse, &blocks);
    let (dl, _) = run(&mut dense, &blocks);
    assert!(rms(&dl) > rms(&sl) * 2.0);
}

#[test]
fn seed_decorrelates_and_reset_is_deterministic() {
    let mut blocks = silence(32);
    blocks[0].notes.push(note_on(0, 60, 1.0));

    let mut inst1 = configured(&[("seed", 1.0), ("amp.attack", 0.0)]);
    let (l1a, _) = run(&mut inst1, &blocks);
    inst1.reset();
    let (l1b, _) = run(&mut inst1, &blocks);
    assert_eq!(l1a, l1b);

    let mut inst2 = configured(&[("seed", 42.0), ("amp.attack", 0.0)]);
    let (l2, _) = run(&mut inst2, &blocks);
    assert_ne!(l1a, l2);
}

#[test]
fn filter_key_track_and_adsr_envelope_shape_output() {
    let mut inst = configured(&[
        ("filter.type", 0.0),
        ("filter.cutoff", 400.0),
        ("filter.keyTrack", 1.0),
        ("amp.attack", 0.0),
        ("amp.release", 0.01),
    ]);
    let mut low_blocks = silence(60);
    low_blocks[0].notes.push(note_on(0, 36, 1.0));
    let (low_out, _) = run(&mut inst, &low_blocks);

    inst.reset();
    let mut high_blocks = silence(60);
    high_blocks[0].notes.push(note_on(0, 84, 1.0));
    let (high_out, _) = run(&mut inst, &high_blocks);

    assert!(rms(&high_out) > rms(&low_out) * 1.4);

    inst.reset();
    let mut release_blocks = silence(8);
    release_blocks[0].notes.push(note_on(0, 60, 1.0));
    release_blocks[2].notes.push(note_off(0, 60));
    let _ = run(&mut inst, &release_blocks);
    let tail = run(&mut inst, &silence(40));
    assert!(peak(&tail.0[tail.0.len() - 128..]) < 1e-4);
}

#[test]
fn block_size_parity_during_smoothing() {
    let map = BTreeMap::from([("amp.attack".into(), 0.0), ("amp.sustain".into(), 0.9)]);
    let mut wide = create_v3(
        &NoiseSynthPlugin,
        &oxitone_graph::abi::HostContext {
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
        &NoiseSynthPlugin,
        &oxitone_graph::abi::HostContext {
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
            parameter_id: "filter.cutoff",
            value: 600.0,
        },
        ParameterEvent {
            frame_offset: 0,
            parameter_id: "width",
            value: 0.1,
        },
        ParameterEvent {
            frame_offset: 0,
            parameter_id: "density",
            value: 0.4,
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
fn non_32_block_size_keeps_finite_glide_and_tone() {
    let map = BTreeMap::from([
        ("voiceMode".into(), 2.0),
        ("glide".into(), 0.02),
        ("filter.keyTrack".into(), 1.0),
        ("filter.cutoff".into(), 800.0),
    ]);
    let mut inst = create_v3(
        &NoiseSynthPlugin,
        &oxitone_graph::abi::HostContext {
            sample_rate: 48_000.0,
            max_block_size: 20,
        },
        &map,
        None,
        None,
        None,
    )
    .unwrap();
    let n1 = [note_on(0, 48, 0.9)];
    let n2 = [note_on(0, 72, 0.9)];
    let (mut l, mut r) = ([0.0f32; 20], [0.0f32; 20]);
    for b in 0..16 {
        inst.process(&mut oxitone_graph::abi::ProcessContext {
            frames: 20,
            sample_rate: 48_000.0,
            inputs: &[],
            outputs: &mut [&mut l, &mut r],
            note_events: if b == 0 {
                &n1
            } else if b == 1 {
                &n2
            } else {
                &[]
            },
            parameter_events: &[],
            sidechain: None,
            transport: None,
        });
        assert!(l.iter().chain(&r).all(|v| v.is_finite()));
    }
    assert!(rms(&l) > 0.01);
}
