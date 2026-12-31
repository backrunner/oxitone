//! Numerical checks at known operating points in source-derived effect displays.
use super::{dispatch::Input, effects, tests::details};
use crate::plugin::details::PluginDetails;
use oxitone_graph::{HostContext, ProcessContext};

fn device(id: &str, controls: &[(&str, f64)]) -> PluginDetails {
    let plugin = oxitone_mixer::plugin_by_id(id).unwrap();
    let mut d = details(plugin.descriptor().clone());
    for &(key, value) in controls {
        d.parameters
            .iter_mut()
            .find(|p| p.spec.id == key)
            .unwrap()
            .value = value;
    }
    d
}

fn input(d: &PluginDetails) -> Input<'_> {
    Input {
        details: d,
        sample_rate: 48000.,
    }
}

#[test]
fn nonlinear_bandpass_uses_the_same_resonance_compensation_as_the_ota() {
    for (resonance, expected) in [(0., 1.), (0.5, 1.), (1., 0.25 / 0.06)] {
        let d = device(
            "oxitone.nonlinear-filter",
            &[("mode", 2.), ("resonance", resonance), ("driveDb", 0.)],
        );
        let db = effects::filter::filter_db(&input(&d), 1800.);
        assert!((10f64.powf(db / 20.) - expected).abs() < 1e-6);
    }
}

#[test]
fn convolver_wet_response_tracks_partial_bypass_at_both_edges() {
    let at = |hp, lp, hz| {
        let d = device(
            "oxitone.convolver",
            &[("highpassHz", hp), ("lowpassHz", lp), ("outputDb", 0.)],
        );
        effects::filter::filter_db(&input(&d), hz)
    };
    assert!(at(20., 20000., 20.).abs() < 1e-7);
    assert!(at(21., 20000., 20.) < at(20.5, 20000., 20.));
    assert!(at(20.5, 20000., 20.) < -0.1);
    assert!(at(20., 19800., 18000.) < at(20., 19900., 18000.));
    assert!(at(20., 19900., 18000.) < -0.1);
}

#[test]
fn dynamic_eq_trim_moves_both_envelopes_without_moving_band_handles() {
    let d = device("oxitone.dynamic-eq", &[("outputDb", -6.)]);
    let plot = &effects::mastering::build(&input(&d))[0];
    for trace in &plot.traces {
        assert!(trace.points.iter().all(|p| (p.1 - 0.625).abs() < 1e-5));
    }
    assert!(plot.handles.iter().all(|h| h.position.1 == 0.5));
}

#[test]
fn ensemble_shows_both_delay_pairs_and_the_opposing_modulation() {
    let d = device("oxitone.chorus", &[("voices", 1.)]);
    let plot = &effects::time::build(&input(&d))[0];
    assert_eq!(plot.traces.len(), 4);
    let ms = |name| {
        let trace = plot.traces.iter().find(|t| t.label == name).unwrap();
        (1. - trace.points[64].1) * 56.
    };
    assert!((ms("L1") - 23.).abs() < 1e-4);
    assert!((ms("L2") - 15. * 1.37).abs() < 1e-4);
}

#[test]
fn exciter_amount_traces_stop_at_their_crossovers_and_shape_saturates() {
    let d = device(
        "oxitone.exciter",
        &[("highDriveDb", 30.), ("color", 1.), ("highAmount", 0.5)],
    );
    let plots = effects::tone::build(&input(&d));
    for (trace, region) in plots[0].traces.iter().zip(&plots[0].regions) {
        assert_eq!(trace.points[0].0, region.rect[0]);
        assert!((trace.points.last().unwrap().0 - region.rect[0] - region.rect[2]).abs() < 1e-6);
    }
    let high = &plots[1].traces[1];
    assert_eq!(high.points[144].1, 0.5 - (0.125 + 0.5) / 4.);
}

#[test]
fn bitcrush_reference_agrees_sample_for_sample_with_processing_at_bypassed_lowpass() {
    const N: usize = 192;
    let host = HostContext {
        sample_rate: 48000.,
        max_block_size: N as u32,
    };
    for mode in [0., 1.] {
        let d = device(
            "oxitone.bitcrush",
            &[
                ("driveDb", 12.),
                ("bits", 5.),
                ("mode", mode),
                ("jitter", 0.75),
                ("rateHz", 7250.),
            ],
        );
        let curve = &effects::color::build(&input(&d))[0].traces[1].points;
        let plugin = oxitone_mixer::plugin_by_id(&d.name).unwrap();
        let map = d
            .parameters
            .iter()
            .map(|p| (p.spec.id.clone(), p.value))
            .collect();
        let mut instance = plugin.try_create_configured(&host, &map, None).unwrap();
        instance.prepare(48000., N as u32);
        let signal: [f32; N] =
            std::array::from_fn(|i| (0.8 * (std::f64::consts::TAU * i as f64 / 48.).sin()) as f32);
        let mut left = [0.; N];
        let mut right = [0.; N];
        instance.process(&mut ProcessContext {
            frames: N,
            sample_rate: 48000.,
            inputs: &[&signal, &signal],
            outputs: &mut [&mut left, &mut right],
            note_events: &[],
            parameter_events: &[],
            sidechain: None,
            transport: None,
        });
        assert!(left.iter().any(|v| v.abs() > 0.5));
        for (i, s) in left.into_iter().enumerate() {
            let x = i as f32 / N as f32;
            let idx = curve.partition_point(|p| p.0 <= x) - 1;
            assert_eq!(curve[idx].1, 0.5 - 0.5 * s, "frame {i} mode {mode}");
        }
    }
}
