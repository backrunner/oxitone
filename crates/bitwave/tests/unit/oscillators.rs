use super::*;

#[test]
fn all_pulse_duties_are_centered_and_have_the_requested_high_time() {
    for duty in [0.125, 0.25, 0.5, 0.75] {
        let mut phase = Phase::default();
        let samples = std::array::from_fn::<_, 256, _>(|_| phase.pulse(1.0 / 256.0, duty));
        assert!(samples.iter().sum::<f64>().abs() < 1e-12);
        let positive = samples.iter().filter(|&&x| x > 0.0).count();
        assert!((positive as f64 - duty * 256.0).abs() <= 1.0);
        assert_eq!(phase.pulse(0.5, duty), 0.0);
    }
}

#[test]
fn dac_matches_all_32_codes_and_integrates_across_the_wrap() {
    let mut phase = Phase(0.75);
    for i in 0..32 {
        let code = 2 * i.min(31 - i) - 15;
        assert_eq!(phase.triangle(1.0 / 32.0), f64::from(code) / 15.0);
    }
    let mut phase = Phase(0.75 - 1.5 / 32.0);
    assert!((phase.triangle(3.0 / 32.0) + 43.0 / 45.0).abs() < 1e-12);
    assert_eq!(phase.triangle(0.5 / crate::FACTOR as f64), 0.0);
    assert_eq!(phase.triangle(0.6), 0.0);
}

#[test]
fn feedback_taps_produce_distinct_known_periods_and_preserve_the_clock() {
    for (short, period) in [(false, 32767), (true, 93)] {
        let mut noise = Noise::default();
        for tick in 1..=period {
            let before = noise.bits;
            let first = noise.tick(0.5, short, 0.0);
            assert_eq!(before, noise.bits);
            assert_eq!(first, noise.tick(0.5, short, 0.0));
            assert_ne!(noise.bits, 0);
            if noise.bits == SEED {
                assert_eq!(tick, period);
            }
        }
        assert_eq!(noise.bits, SEED);
    }
}
