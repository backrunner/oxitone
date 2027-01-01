use super::*;
use oxitone_dsp::biquad::{design, BiquadF64};

#[test]
fn static_impulse_response_matches_the_biquad_in_all_modes() {
    for mode in [
        BiquadKind::Lowpass,
        BiquadKind::Highpass,
        BiquadKind::Bandpass,
    ] {
        for cutoff in [20., 1200., 23520.] {
            for q in [0.707, 10.] {
                let mut filter = VoiceFilter::new();
                filter.set_coeffs(Tuning::new(mode, 48000., cutoff, q).coefficients());
                let mut reference = BiquadF64::new(design(mode, 48000., cutoff, q, 0.));
                for i in 0..8192 {
                    let x = if i == 0 { 1. } else { 0. };
                    assert!((filter.next(x) - reference.next(x)).abs() < 1e-6);
                }
            }
        }
    }
}

#[test]
fn large_resonant_cutoff_jumps_do_not_turn_a_tail_into_a_burst() {
    let mut filter = VoiceFilter::new();
    for i in 0..48000 {
        if i % 32 == 0 {
            let hz = if i % 64 == 0 { 10000. } else { 25. };
            filter.set_coeffs(Tuning::new(BiquadKind::Lowpass, 48000., hz, 10.).coefficients());
        }
        let y = filter.next(if i == 0 { 1. } else { 0. });
        assert!(y.abs() < 1.1, "sample {i}: {y}");
        if i > 24000 {
            assert!(y.abs() < 1e-8);
        }
    }
}

#[test]
fn a_ramp_sweeps_evenly_and_switches_type_at_once() {
    let low = |hz| Some(Tuning::new(BiquadKind::Lowpass, 48000., hz, 2.));
    let mut ramp = FilterRamp::new();
    ramp.snap(low(400.));
    assert!(!ramp.is_moving());
    ramp.aim(1., low(4000.));
    assert!(ramp.is_moving());
    let middle = ramp.at(0.5).unwrap().g;
    assert!((middle - 0.5 * (low(400.).unwrap().g + low(4000.).unwrap().g)).abs() < 1e-12);
    ramp.aim(0., low(4000.));
    assert!(
        !ramp.is_moving(),
        "a finished ramp rests exactly on its target"
    );
    ramp.aim(
        0.,
        Some(Tuning::new(BiquadKind::Highpass, 48000., 200., 1.)),
    );
    assert!(!ramp.is_moving());
    ramp.aim(0., None);
    let (mut left, mut right) = (VoiceFilter::new(), VoiceFilter::new());
    ramp.tune(1., [&mut left, &mut right]);
    assert_eq!((left.next(0.3), right.next(-0.2)), (0.3, -0.2));
}
