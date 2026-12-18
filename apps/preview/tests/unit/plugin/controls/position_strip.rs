use super::{step, WaveSource, STEPS};
use crate::plugin::{layout::synth::pages, plot::tests::details};
use oxitone_instruments::wavetable::{descriptor, preview_cycle};

#[test]
fn source_positions_reach_both_ends_and_highlight_only_adjacent_slices() {
    assert_eq!(step(0, 0.), (0., 1.));
    assert_eq!(step(STEPS - 1, 1.), (1., 1.));
    for position in [0., 0.125, 0.31, 0.5, 0.97, 1.] {
        let weights: Vec<_> = (0..STEPS).map(|i| step(i, position)).collect();
        assert!(weights.iter().filter(|(_, w)| *w > 0.).count() <= 2);
        assert!((weights.iter().map(|(_, w)| w).sum::<f32>() - 1.).abs() < 1e-6);
        let blended: f64 = weights.iter().map(|(p, w)| p * f64::from(*w)).sum();
        assert!((blended - position).abs() < 1e-6);
    }
}

#[test]
fn source_slices_follow_bank_warp_phase_custom_cycles_and_imported_pcm() {
    let mut d = details(descriptor().clone());
    let pages = pages();
    let source = |d: &crate::plugin::details::PluginDetails, blend: f32| {
        let wave = pages[0].groups[0]
            .controls
            .iter()
            .find_map(|c| WaveSource::new(c, d))
            .unwrap();
        (wave.title(), wave.cycle(blend))
    };
    let change = |d: &mut crate::plugin::details::PluginDetails, field: &str, value| {
        d.parameters
            .iter_mut()
            .find(|p| p.spec.id == field)
            .unwrap()
            .value = value;
    };
    change(&mut d, "oscA.bank", 13.);
    change(&mut d, "oscA.warpMode", 2.);
    change(&mut d, "oscA.warp", 0.65);
    change(&mut d, "oscA.phase", 0.25);
    for i in 0..STEPS {
        let pos = step(i, 0.).0 as f32;
        let (title, points) = source(&d, pos);
        assert_eq!(title, "Felt Tine");
        assert_eq!(points, preview_cycle(13, 0, 0, pos, 0.25, 2, 0.65));
    }
    change(&mut d, "oscA.bank", 0.);
    d.state = Some(serde_json::json!({"oscA": [vec![-0.7; 32],vec![0.7; 32]]}));
    let (label, mid) = source(&d, 0.5);
    assert_eq!(label, "Custom · 2 frames");
    assert!(mid.iter().all(|v| v.abs() < 1e-6));
    d.state = Some(
        serde_json::json!({"layers":{"oscA":{"source":{"mode":"spectral","pcm":(0..1024).collect::<Vec<_>>()}}}}),
    );
    let (label, ending) = source(&d, 1.);
    assert_eq!(label, "Spectral · 1024 samples");
    assert_eq!(ending.first(), Some(&512.));
    assert_eq!(ending.last(), Some(&1023.));
}
