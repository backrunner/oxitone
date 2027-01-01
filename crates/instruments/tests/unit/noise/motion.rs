use super::{descriptor, NoiseSynthPlugin, Sweep};
use crate::testutil::{create_v3, host, note_on, peak, rms, run, silence};
use oxitone_graph::abi::{HostContext, ParameterEvent};

fn render(rate: f64, params: &[(&str, f64)]) -> Vec<f32> {
    let h = HostContext {
        sample_rate: rate,
        ..host()
    };
    let map = [("amp.attack", 0.), ("level", 1.), ("filter.type", 3.)]
        .iter()
        .chain(params)
        .map(|&(id, v)| (id.into(), v))
        .collect();
    let mut synth = create_v3(&NoiseSynthPlugin, &h, &map, None, None, None).unwrap();
    let mut blocks = silence(320);
    blocks[0].notes.push(note_on(0, 60, 1.));
    run(&mut synth, &blocks).0
}

#[test]
fn bypass_preserves_white_power_and_low_cut_removes_rumble_independently() {
    for sr in [44100., 48000., 96000.] {
        let white = render(sr, &[]);
        let rms_white = rms(&white);
        assert!((rms_white - 1. / 3f64.sqrt()).abs() < 0.012);
        let lag = white
            .windows(2)
            .map(|s| f64::from(s[0] * s[1]))
            .sum::<f64>()
            / (white.len() as f64 * rms_white.powi(2));
        assert!(lag.abs() < 0.02, "white lag-one correlation at {sr}: {lag}");
        let brown = render(sr, &[("color", 2.)]);
        let cut = render(sr, &[("color", 2.), ("filter.lowCutHz", 850.)]);
        assert!(rms(&cut) < rms(&brown) * 0.35);
        assert!(peak(&cut) > 0.02);
    }
}

#[test]
fn beat_curve_uses_log_pitch_and_fades_without_changing_the_endpoints() {
    let straight = Sweep::new(12800., 0., -1.);
    assert!((straight.cutoff(200., 0.5) - 1600.).abs() < 1e-8);
    for curve in [-1., 0., 1.] {
        let rise = Sweep::new(12800., curve, 1.);
        let fall = Sweep::new(200., curve, -1.);
        assert_eq!(rise.cutoff(200., 0.), 200.);
        assert_eq!(rise.cutoff(200., 1.), 12800.);
        assert_eq!(rise.gain(0.), 0.);
        assert_eq!(fall.gain(1.), 0.);
        assert!((rise.gain(0.3) + fall.gain(0.3) - 1.).abs() < 1e-9);
    }
    assert!(Sweep::new(12800., 1., 0.).cutoff(200., 0.5) < 1600.);
    assert!(Sweep::new(12800., -1., 0.).cutoff(200., 0.5) > 1600.);
}

#[test]
fn invalid_motion_parameters_fail_before_render() {
    assert!(descriptor().capabilities.transport_aware);
    for (id, value) in [
        ("sweep.enabled", 0.5),
        ("sweep.toHz", 0.),
        ("sweep.beats", 65.),
        ("sweep.curve", f64::NAN),
        ("filter.lowCutHz", -1.),
        ("drift.rateHz", 4.01),
    ] {
        let map = [(id.to_owned(), value)].into_iter().collect();
        assert!(
            create_v3(&NoiseSynthPlugin, &host(), &map, None, None, None).is_err(),
            "{id}"
        );
    }
}

#[test]
fn fastest_sweep_and_live_filter_edits_remain_finite_and_repeatable() {
    let mut blocks = silence(60);
    blocks[0].notes.push(note_on(7, 60, 1.));
    for (index, block) in blocks.iter_mut().enumerate() {
        block.params.push(ParameterEvent {
            frame_offset: 13,
            parameter_id: "filter.lowCutHz",
            value: if index % 2 == 0 { 2000. } else { 0. },
        });
    }
    let params = [
        ("sweep.enabled", 1.),
        ("sweep.beats", 0.0625),
        ("sweep.toHz", 20.),
        ("sweep.curve", 1.),
        ("filter.resonance", 1.),
        ("drift.cutoff", 48.),
        ("drift.rateHz", 4.),
    ]
    .into_iter()
    .map(|(k, v)| (k.into(), v))
    .collect();
    let mut synth = create_v3(&NoiseSynthPlugin, &host(), &params, None, None, None).unwrap();
    let (a, b) = run(&mut synth, &blocks);
    assert!(a.iter().chain(&b).all(|x| x.is_finite() && x.abs() < 16.));
    assert!(peak(&a) > 0.01);
    synth.reset();
    assert_eq!(a, run(&mut synth, &blocks).0);
}

#[test]
fn multi_rate_pink_blue_and_violet_preserve_audible_band_energy_without_clipping() {
    use oxitone_dsp::biquad::BiquadKind;
    use std::collections::BTreeMap;

    for (color, label) in [(1.0, "pink"), (3.0, "blue"), (4.0, "violet")] {
        let mut audible_db = Vec::new();
        for sr in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            let map = BTreeMap::from([
                ("color".into(), color),
                ("width".into(), 1.0),
                ("amp.attack".into(), 0.0),
                ("filter.type".into(), 3.0),
                ("level".into(), 1.0),
            ]);
            let mut inst = create_v3(
                &NoiseSynthPlugin,
                &HostContext {
                    sample_rate: sr,
                    max_block_size: 256,
                },
                &map,
                None,
                None,
                None,
            )
            .unwrap();
            let total_frames = (sr * 0.35) as usize;
            let mut out_l = vec![0.0f32; total_frames];
            let mut out_r = vec![0.0f32; total_frames];
            let on = [note_on(0, 60, 1.0)];
            let mut pos = 0;
            while pos < total_frames {
                let n = (total_frames - pos).min(256);
                inst.process(&mut oxitone_graph::abi::ProcessContext {
                    frames: n,
                    sample_rate: sr,
                    inputs: &[],
                    outputs: &mut [&mut out_l[pos..pos + n], &mut out_r[pos..pos + n]],
                    note_events: if pos == 0 { &on } else { &[] },
                    parameter_events: &[],
                    sidechain: None,
                    transport: None,
                });
                pos += n;
            }
            let clipped = out_l.iter().filter(|&&x| x.abs() >= 0.9999).count();
            assert_eq!(clipped, 0, "{label} @ {sr} Hz hard-clipped {clipped}");
            let mid = super::tests::band_rms(&out_l, BiquadKind::Bandpass, 2_000.0, sr);
            audible_db.push((sr, 20.0 * mid.max(1e-12).log10()));
        }
        let ref_db = audible_db[1].1;
        for &(sr, db) in &audible_db {
            assert!((db - ref_db).abs() < 1.8, "{label} @ {sr} Hz: {db:.2} dB");
        }
    }
}

#[test]
fn low_cut_smoothing_to_zero_on_brown_noise_has_no_delayed_bypass_click() {
    let base_params: std::collections::BTreeMap<String, f64> = [
        ("color", 2.0),
        ("amp.attack", 0.0),
        ("filter.type", 3.0),
        ("filter.lowCutHz", 0.0),
        ("level", 1.0),
    ]
    .into_iter()
    .map(|(k, v)| (k.into(), v))
    .collect();
    let mut blocks = silence(90);
    blocks[0].notes.push(note_on(0, 60, 1.0));
    let mut baseline =
        create_v3(&NoiseSynthPlugin, &host(), &base_params, None, None, None).unwrap();
    let (ref_l, _) = run(&mut baseline, &blocks);
    let ref_max_step = ref_l[10 * 128..]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0f32, f32::max);

    let mut params = base_params;
    params.insert("filter.lowCutHz".into(), 120.0);
    let mut synth = create_v3(&NoiseSynthPlugin, &host(), &params, None, None, None).unwrap();
    blocks[10].params.push(ParameterEvent {
        frame_offset: 0,
        parameter_id: "filter.lowCutHz",
        value: 0.0,
    });
    let (l, _) = run(&mut synth, &blocks);
    let max_step = l[10 * 128..]
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0f32, f32::max);
    assert!(
        max_step <= ref_max_step * 1.15,
        "delayed bypass click when smoothing lowCutHz to 0: max_step={max_step}, ref={ref_max_step}"
    );
}

#[test]
fn non_32_block_size_keeps_finite_glide_and_tone() {
    let map = std::collections::BTreeMap::from([
        ("voiceMode".into(), 2.0),
        ("glide".into(), 0.02),
        ("filter.keyTrack".into(), 1.0),
        ("filter.cutoff".into(), 800.0),
    ]);
    let mut inst = create_v3(
        &NoiseSynthPlugin,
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

#[test]
fn level_and_pan_modulation_have_no_steps() {
    let lfo = [("lfo.rateHz", 30.), ("lfo.level", 0.8), ("lfo.pan", 0.7)];
    let (still, moving) = (render(48000., &[]), render(48000., &lfo));
    let gains: Vec<_> = still
        .iter()
        .zip(&moving)
        .map(|(a, b)| (a.abs() > 0.1).then(|| b / a))
        .collect();
    let largest = gains
        .windows(2)
        .filter_map(|pair| Some((pair[0]? - pair[1]?).abs()))
        .fold(0f32, f32::max);
    // The steepest slope of both sines together is 0.006 per sample; a held value jumps by 0.1.
    println!("largest step {largest}");
    assert!(largest < 0.008, "{largest}");
}
