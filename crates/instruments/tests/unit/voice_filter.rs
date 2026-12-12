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
                filter.set_coeffs(Coefficients::new(mode, 48000., cutoff, q));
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
            filter.set_coeffs(Coefficients::new(BiquadKind::Lowpass, 48000., hz, 10.));
        }
        let y = filter.next(if i == 0 { 1. } else { 0. });
        assert!(y.abs() < 1.1, "sample {i}: {y}");
        if i > 24000 {
            assert!(y.abs() < 1e-8);
        }
    }
}
