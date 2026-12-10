//! Regression tests for DSP stability, oversized blocks, NaN immunity, and `prepare()` retention.

use crate::common::{configured, render, rms, set, sine, RATE};
use oxitone_graph::{HostContext, ParameterEvent, ProcessContext};

#[test]
fn oversampled_effects_handle_oversized_blocks_without_panicking() {
    let input = sine(500., 0.5, 512);
    for id in [
        "oxitone.clipper",
        "oxitone.saturator",
        "oxitone.distortion",
        "oxitone.nonlinear-filter",
        "oxitone.phaser",
    ] {
        let plugin = oxitone_mixer::builtin_effect_plugins()
            .into_iter()
            .find(|p| p.descriptor().plugin_id == id)
            .unwrap();
        let mut small = plugin.create(&HostContext {
            sample_rate: RATE,
            max_block_size: 64,
        });
        small.prepare(RATE, 64);
        let big_out = render(small.as_mut(), &input, &input, 512);
        small.reset();
        let chunked_out = render(small.as_mut(), &input, &input, 64);
        assert!(big_out[0].iter().all(|v| v.is_finite()), "{id} finite");
        let delta = big_out[0]
            .iter()
            .zip(&chunked_out[0])
            .map(|(a, b)| (a - b).abs())
            .fold(0f32, f32::max);
        assert!(delta < 1e-5, "{id} oversized-block parity delta {delta}");

        small.prepare(RATE, 0);
        let zero_out = render(small.as_mut(), &input[..128], &input[..128], 128);
        assert!(
            zero_out[0].iter().all(|v| v.is_finite()),
            "{id} max_block=0"
        );
    }
}

#[test]
fn reverb_damping_one_decays_without_dc_lockup() {
    let mut burst = sine(880., 0.6, 2048);
    burst.resize(48_000 * 3, 0.0);
    let mut rev = configured(
        "oxitone.reverb",
        &[("decaySeconds", 0.25), ("damping", 1.0), ("predelayMs", 0.)],
    );
    let out = render(rev.as_mut(), &burst, &burst, 256);
    assert!(
        rms(&out[0][2500..6000]) > 1e-3,
        "reverb must ring at damping=1"
    );
    assert!(
        rms(&out[0][48_000 * 2..]) < 1e-3,
        "reverb must decay cleanly without DC lockup: rms={}",
        rms(&out[0][48_000 * 2..])
    );

    rev.reset();
    set(rev.as_mut(), &[("damping", 0.2)]);
    let _ = render(rev.as_mut(), &burst[..4096], &burst[..4096], 256);
    set(rev.as_mut(), &[("damping", 1.0)]);
    let tail = render(rev.as_mut(), &burst[4096..], &burst[4096..], 256);
    let end_rms = rms(&tail[0][tail[0].len() - 4096..]);
    assert!(end_rms < 1e-3, "automated damping=1 DC lockup: {end_rms}");
}

#[test]
fn phaser_remains_stable_at_low_sample_rates() {
    let plugin = oxitone_mixer::builtin_effect_plugins()
        .into_iter()
        .find(|p| p.descriptor().plugin_id == "oxitone.phaser")
        .unwrap();
    let sr = 22_050.0;
    let mut inst = plugin.create(&HostContext {
        sample_rate: sr,
        max_block_size: 128,
    });
    let events = [
        ParameterEvent {
            frame_offset: 0,
            parameter_id: "centerHz",
            value: 8000.,
        },
        ParameterEvent {
            frame_offset: 0,
            parameter_id: "depth",
            value: 1.0,
        },
        ParameterEvent {
            frame_offset: 0,
            parameter_id: "feedback",
            value: 0.9,
        },
        ParameterEvent {
            frame_offset: 0,
            parameter_id: "stages",
            value: 1.0,
        },
    ];
    let input: Vec<f32> = (0..128)
        .map(|i| 0.4 * (std::f32::consts::TAU * 440. * i as f32 / sr as f32).sin())
        .collect();
    let mut out_l = [0f32; 128];
    let mut out_r = [0f32; 128];
    for block in 0..32 {
        inst.process(&mut ProcessContext {
            frames: 128,
            sample_rate: sr,
            inputs: &[&input, &input],
            outputs: &mut [&mut out_l, &mut out_r],
            note_events: &[],
            parameter_events: if block == 0 { &events } else { &[] },
            sidechain: None,
            transport: None,
        });
        assert!(
            out_l
                .iter()
                .chain(&out_r)
                .all(|v| v.is_finite() && v.abs() < 4.0),
            "phaser blew up at 22.05 kHz in block {block}"
        );
    }
}

#[test]
fn nan_parameters_are_ignored_and_prepare_preserves_settings() {
    let tone = sine(440., 0.3, 1024);
    for plugin in oxitone_mixer::builtin_effect_plugins() {
        let id = plugin.descriptor().plugin_id.as_str();
        let mut inst = plugin.create(&HostContext {
            sample_rate: RATE,
            max_block_size: 256,
        });
        let bad: Vec<_> = plugin
            .descriptor()
            .parameters
            .iter()
            .flat_map(|p| {
                [
                    ParameterEvent {
                        frame_offset: 0,
                        parameter_id: &p.id,
                        value: f64::NAN,
                    },
                    ParameterEvent {
                        frame_offset: 0,
                        parameter_id: &p.id,
                        value: f64::INFINITY,
                    },
                ]
            })
            .collect();
        let (mut l, mut r) = ([0f32; 256], [0f32; 256]);
        inst.process(&mut ProcessContext {
            frames: 256,
            sample_rate: RATE,
            inputs: &[&tone[..256], &tone[..256]],
            outputs: &mut [&mut l, &mut r],
            note_events: &[],
            parameter_events: &bad,
            sidechain: None,
            transport: None,
        });
        assert!(l.iter().chain(&r).all(|v| v.is_finite()), "{id} NaN event");
    }

    let cases: [(&str, &str, f64); 10] = [
        ("oxitone.utility", "gainDb", -12.),
        ("oxitone.eq", "band1.gainDb", -12.),
        ("oxitone.clipper", "outputDb", -12.),
        ("oxitone.saturator", "outputDb", -12.),
        ("oxitone.distortion", "outputDb", -18.),
        ("oxitone.bitcrush", "outputDb", -12.),
        ("oxitone.isolator", "outputDb", -12.),
        ("oxitone.multiband", "outputDb", -12.),
        ("oxitone.compressor", "makeupDb", 12.),
        ("oxitone.gate", "thresholdDb", 0.),
    ];
    for (id, param, value) in cases {
        let mut a = configured(id, &[(param, value)]);
        a.prepare(RATE, 256);
        let mut b = configured(id, &[]);
        b.prepare(RATE, 256);
        let out_a = render(a.as_mut(), &tone, &tone, 256);
        let out_b = render(b.as_mut(), &tone, &tone, 256);
        let diff = out_a[0]
            .iter()
            .zip(&out_b[0])
            .map(|(x, y)| (x - y).abs())
            .fold(0f32, f32::max);
        assert!(diff > 0.01, "{id} prepare() wiped {param}={value}");
    }
}

#[test]
fn delay_saturation_decays_without_self_oscillation_and_detectors_recover_from_nan() {
    let mut impulse = vec![0.0f32; 48000];
    impulse[0] = 0.25;
    let mut dly = configured(
        "oxitone.delay",
        &[
            ("timeSeconds", 0.05),
            ("feedback", 0.35),
            ("saturation", 1.0),
        ],
    );
    let out = render(dly.as_mut(), &impulse, &impulse, 128);
    assert!(
        rms(&out[0][36000..]) < 1e-4,
        "delay saturated feedback must decay cleanly"
    );

    // NaN spike followed by finite tone must not permanently latch detectors or wet_shape.
    let mut sig = sine(1000., 0.8, 16000);
    sig[10] = f32::NAN;
    for (id, params) in [
        (
            "oxitone.limiter",
            &[("ceilingDb", -12.), ("sidechainHighpassHz", 120.)][..],
        ),
        (
            "oxitone.compressor",
            &[
                ("thresholdDb", -24.),
                ("ratio", 8.),
                ("detector", 1.),
                ("sidechainHighpassHz", 120.),
            ][..],
        ),
        (
            "oxitone.gate",
            &[
                ("thresholdDb", -30.),
                ("sidechainHpHz", 120.),
                ("sidechainLpHz", 8000.),
            ][..],
        ),
        (
            "oxitone.reverb",
            &[("highpassHz", 120.), ("lowpassHz", 8000.)][..],
        ),
    ] {
        let mut fx = configured(id, params);
        let y = render(fx.as_mut(), &sig, &sig, 128);
        let tail = &y[0][8000..];
        assert!(
            tail.iter().all(|s| s.is_finite()),
            "{id} latched non-finite after NaN"
        );
        assert!(
            rms(tail) > 0.05,
            "{id} remained muted/blinded after NaN recovery"
        );
    }

    // Bass enhancer rumble HPF applied post-sum avoids crossover phase notch.
    let xover = sine(70., 0.4, 24000);
    let mut beh = configured(
        "oxitone.bass-enhancer",
        &[
            ("frequencyHz", 70.),
            ("rumbleHz", 50.),
            ("harmonics", 0.),
            ("subAmount", 0.),
            ("dryLow", 1.),
        ],
    );
    let b_out = render(beh.as_mut(), &xover, &xover, 128);
    assert!(rms(&b_out[0][12000..]) > rms(&xover[12000..]) * 0.75);
}
