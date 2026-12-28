//! Stereo utility paths must preserve asymmetric float32 channels and
//! representable results even when an intermediate sum exceeds float32.
use oxitone_core::wire::ResampleQuality;
use oxitone_graph::{CreateContext, HostContext, PluginResources, ProcessContext};
use oxitone_mixer::builtin_effect_plugins;

fn run(id: &str, params: &[(&str, f64)], input: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let plugin = builtin_effect_plugins()
        .into_iter()
        .find(|p| p.descriptor().plugin_id == id)
        .unwrap();
    let host = HostContext {
        sample_rate: 48_000.,
        max_block_size: 128,
    };
    let params = params
        .iter()
        .map(|&(key, value)| (key.to_owned(), value))
        .collect();
    let mut instance = plugin
        .try_create_v3(&CreateContext {
            host: &host,
            resample_quality: ResampleQuality::Sinc256,
            parameters: &params,
            state: None,
            resources: &PluginResources::new(),
            callbacks: None,
        })
        .unwrap();
    instance.prepare(host.sample_rate, host.max_block_size);
    let mut output = Vec::with_capacity(input.len());
    for block in input.chunks(128) {
        let frames = block.len();
        let left: Vec<_> = block.iter().map(|pair| pair[0]).collect();
        let right: Vec<_> = block.iter().map(|pair| pair[1]).collect();
        let (mut l, mut r) = (vec![0.; frames], vec![0.; frames]);
        instance.process(&mut ProcessContext {
            frames,
            sample_rate: host.sample_rate,
            inputs: &[&left, &right],
            outputs: &mut [&mut l, &mut r],
            note_events: &[],
            parameter_events: &[],
            sidechain: None,
            transport: None,
        });
        output.extend(l.into_iter().zip(r).map(|(l, r)| [l, r]));
    }
    output
}

#[test]
fn neutral_utility_is_a_bitwise_identity_even_with_a_quiet_opposite_channel() {
    let input = [
        [1., 2.0f32.powi(-26)],
        [-2.0f32.powi(-80), -1.],
        [0.3, -0.7],
        [0., -0.],
        [f32::MAX, f32::MAX],
        [-f32::MAX, f32::MAX],
    ];
    for id in ["oxitone.utility", "oxitone.balance"] {
        for (got, want) in run(id, &[], &input).into_iter().zip(input) {
            assert_eq!(
                got.map(f32::to_bits),
                want.map(f32::to_bits),
                "{id}: {want:?}"
            );
        }
    }
}

#[test]
fn width_uses_the_configured_coefficient_on_both_sides_of_unity() {
    for width in [1. - 2.0f64.powi(-25), 1. + 2.0f64.powi(-25)] {
        let cross = ((1. - width) * 0.5) as f32;
        for id in ["oxitone.utility", "oxitone.balance"] {
            let got = run(id, &[("width", width)], &[[1., 0.], [0., 1.]]);
            assert_eq!(got, [[1., cross], [cross, 1.]], "{id}: {width}");
        }
    }
}

#[test]
fn mono_and_side_folds_do_not_overflow_before_attenuation() {
    let max = f32::MAX;
    assert_eq!(
        run("oxitone.utility", &[("mono", 1.)], &[[max, max]]),
        [[max, max]]
    );
    assert_eq!(
        run("oxitone.balance", &[("channelMode", 4.)], &[[max, -max]]),
        [[max, -max]]
    );
    let gain = 10f64.powf(-12. / 20.);
    let expected = (2. * f64::from(max) * gain) as f32;
    for id in ["oxitone.utility", "oxitone.balance"] {
        let got = run(id, &[("width", 2.), ("gainDb", -12.)], &[[max, -max]]);
        assert_eq!(got, [[expected, -expected]], "{id}");
    }
}

#[test]
fn delay_ping_pong_keeps_finite_over_unity_mono_input() {
    let mut signal = [[0.; 2]; 129];
    signal[0] = [f32::MAX * 0.625; 2];
    let got = run(
        "oxitone.delay",
        &[("timeSeconds", 0.002), ("feedback", 0.), ("pingPong", 1.)],
        &signal,
    );
    assert_eq!(got[96], [signal[0][0], 0.]);
    assert!(got.iter().flatten().all(|x| x.is_finite()));
}

#[test]
fn chorus_width_survives_a_small_control_change_and_a_half_wet_blend() {
    let mut signal = [[0.; 2]; 513];
    signal[0] = [1., 0.];
    let width = 1. + 2.0f64.powi(-24);
    let got = run(
        "oxitone.chorus",
        &[("delayMs", 10.), ("depth", 0.), ("width", width)],
        &signal,
    );
    assert_eq!(got[0], [0.5, 0.]);
    assert_eq!(got[480], [0.5, ((1. - width) * 0.25) as f32]);
}

#[cfg(feature = "effects-full")]
#[test]
fn bass_contour_at_zero_mono_strength_keeps_low_band_channels_independent() {
    let params = [("listenLow", 1.), ("monoStrength", 0.), ("punch", 0.)];
    let ratio = 2.0f32.powi(-26);
    let got = run("oxitone.bass-contour", &params, &[[0.5, 0.5 * ratio]; 1024]);
    let reference = run("oxitone.bass-contour", &params, &[[0., 0.5 * ratio]; 1024]);
    assert!(reference.iter().any(|pair| pair[1].abs() > 1e-9));
    for (out, expected) in got.iter().zip(reference) {
        assert_eq!(out[1], expected[1]);
    }
}

#[cfg(feature = "effects-full")]
#[test]
fn uncompressed_bus_is_bitwise_transparent_at_partial_parallel_mix() {
    let samples: Vec<_> = (1..=4096)
        .map(|n| {
            let v = n as f32 / 1_000_000.;
            [v, -v]
        })
        .collect();
    for mix in [0.35, 0.37, 1. - 2.0f64.powi(-25)] {
        let got = run("oxitone.bus-compressor", &[("parallelMix", mix)], &samples);
        let changed = got.iter().zip(&samples).filter(|(a, b)| a != b).count();
        assert_eq!(changed, 0, "mix={mix}");
    }
}

#[cfg(feature = "effects-full")]
#[test]
fn neutral_imager_keeps_quiet_bands_independent_through_the_crossover() {
    let settings = [("lowWidth", 1.), ("midWidth", 1.), ("highWidth", 1.)];
    let mut impulse = [[0.; 2]; 512];
    impulse[0][1] = 2.0f32.powi(-62);
    let isolated = run("oxitone.stereo-imager", &settings, &impulse);
    impulse[0][0] = 1.;
    let both = run("oxitone.stereo-imager", &settings, &impulse);
    assert_ne!(isolated[0][1], 0.);
    for (v, single) in both.iter().zip(isolated) {
        assert_eq!(v[1], single[1]);
    }
}

#[cfg(feature = "effects-full")]
#[test]
fn flanger_can_average_correlated_high_headroom_taps() {
    let input = [f32::MAX * 0.625; 2];
    let got = run(
        "oxitone.flanger",
        &[("delayMs", 2.), ("depthMs", 0.), ("feedback", 0.)],
        &[input; 128],
    );
    assert_eq!(got[96], input);
}

#[cfg(feature = "effects-full")]
#[path = "stereo_precision/harmonics.rs"]
mod harmonics;
