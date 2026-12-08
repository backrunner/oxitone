use super::{design, response_db, BiquadKind};
#[test]
fn source_response_agrees_with_butterworth_cutoff_and_stopbands() {
    let rate = 48000.;
    let low = design(
        BiquadKind::Lowpass,
        rate,
        1000.,
        std::f64::consts::FRAC_1_SQRT_2,
        0.,
    );
    let high = design(
        BiquadKind::Highpass,
        rate,
        1000.,
        std::f64::consts::FRAC_1_SQRT_2,
        0.,
    );
    for c in [low, high] {
        assert!((response_db(c, 1000., rate) + 3.0103).abs() < 0.001);
    }
    assert!(response_db(low, 20., rate).abs() < 0.01);
    assert!(response_db(high, 20., rate) < -60.);
    assert!(response_db(low, 10000., rate) < -40.);
    assert!(response_db(high, 10000., rate).abs() < 0.01);
}
