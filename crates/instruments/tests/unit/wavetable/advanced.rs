use super::tuning_tests::{configured, notes};
use crate::testutil::*;

#[test]
fn banks_warps_fm_ring_curves_and_matrix_change_pcm_and_reset() {
    let reference = run(&mut configured(&[]), &notes()).0;
    for values in [
        vec![("oscA.bank", 1.), ("oscA.position", 0.6)],
        vec![("oscA.bank", 2.), ("oscA.position", 0.4)],
        vec![("oscA.bank", 3.), ("oscA.position", 0.7)],
        vec![("oscA.warpMode", 1.), ("oscA.warp", 0.8)],
        vec![("oscA.warpMode", 2.), ("oscA.warp", 0.8)],
        vec![("oscA.warpMode", 3.), ("oscA.warp", 0.8)],
        vec![("fm", 0.7), ("oscB.octave", 1.)],
        vec![("ring", 0.7)],
        vec![("amp.attack", 0.1), ("amp.attackCurve", 0.8)],
        vec![
            ("mod.0.source", 2.),
            ("mod.0.target", 0.),
            ("mod.0.amount", 0.3),
        ],
        vec![
            ("mod.0.source", 5.),
            ("mod.0.target", 10.),
            ("mod.0.amount", -0.8),
            ("modEnv.decay", 0.3),
        ],
        vec![
            ("mod.0.source", 9.),
            ("mod.0.target", 7.),
            ("mod.0.amount", 0.8),
            ("macro1", 0.7),
        ],
        vec![
            ("mod.0.source", 8.),
            ("mod.0.target", 9.),
            ("mod.0.amount", 0.7),
        ],
    ] {
        let mut synth = configured(&values);
        let (left, right) = run(&mut synth, &notes());
        assert!(left.iter().chain(&right).all(|v| v.is_finite()));
        let delta: Vec<_> = left
            .iter()
            .chain(&right)
            .zip(reference.iter().chain(&reference))
            .map(|(a, b)| a - b)
            .collect();
        assert!(rms(&delta) > 0.001, "ineffective {values:?}");
        synth.reset();
        assert_eq!((left, right), run(&mut synth, &notes()), "reset {values:?}");
    }
}

#[test]
fn all_wavetable_banks_render_finite_distinct_morphs() {
    let baseline = run(
        &mut configured(&[("oscA.bank", 1.), ("oscA.position", 0.5)]),
        &notes(),
    )
    .0;
    let mut rendered = Vec::<Vec<f32>>::new();
    for bank in 1..=super::banks::BANKS {
        let mut s0 = configured(&[("oscA.bank", bank as f64), ("oscA.position", 0.05)]);
        let mut s1 = configured(&[("oscA.bank", bank as f64), ("oscA.position", 0.95)]);
        let (l0, r0) = run(&mut s0, &notes());
        let (l1, _) = run(&mut s1, &notes());
        assert!(l0.iter().chain(&r0).chain(&l1).all(|v| v.is_finite()));
        assert!(rms(&l0) > 0.05, "silent start for bank {bank}");
        assert!(rms(&l1) > 0.05, "silent end for bank {bank}");
        let morph_delta: Vec<_> = l0.iter().zip(&l1).map(|(a, b)| a - b).collect();
        assert!(
            rms(&morph_delta) > 0.01,
            "bank {bank} does not morph across position"
        );
        assert!(!rendered.contains(&l1), "duplicate bank {bank}");
        rendered.push(l1.clone());
        if bank > 1 {
            let pair_delta: Vec<_> = l1.iter().zip(&baseline).map(|(a, b)| a - b).collect();
            assert!(rms(&pair_delta) > 0.01, "bank {bank} matches analog");
        }
    }
}

#[test]
fn new_neutral_controls_preserve_omitted_defaults() {
    assert_eq!(
        run(&mut configured(&[]), &notes()),
        run(
            &mut configured(&[
                ("oscA.octave", 0.),
                ("oscB.octave", 0.),
                ("oscA.level", 1.),
                ("oscB.level", 1.),
                ("sub.wave", 0.),
                ("sub.octave", -1.),
                ("oscA.bank", 0.),
                ("oscB.bank", 0.),
                ("oscA.warpMode", 0.),
                ("oscA.warp", 0.),
                ("fm", 0.),
                ("ring", 0.),
                ("amp.attackCurve", 0.),
                ("amp.decayCurve", 0.),
                ("amp.releaseCurve", 0.),
            ]),
            &notes()
        )
    );
}
