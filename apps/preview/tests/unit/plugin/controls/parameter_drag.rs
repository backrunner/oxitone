use super::*;

#[test]
fn waveform_drag_stays_inside_the_sample_without_altering_the_initial_offset() {
    let d = crate::plugin::plot::tests::details(oxitone_instruments::sampler::descriptor().clone());
    let mut start = d
        .parameters
        .into_iter()
        .find(|p| p.spec.id == "start")
        .unwrap();
    start.value = 40.;
    let mut binding = Binding::new(start, Range::linear(0., 2.), true, 400.).within_display();
    assert_eq!(binding.parameter.value, 40.);
    assert_eq!(binding.advance(0., 20., false), 40.);
    assert_eq!(binding.advance(-100., 0., false), 1.5);
    assert_eq!(binding.advance(300., 0., false), 2.);
    assert_eq!(binding.advance(-800., 0., false), 0.);
}

#[test]
fn echo_gain_covers_silence_and_quiet_repeats_without_changing_the_drag_mapping() {
    let range = Range::echo_gain();
    for i in 0..=1000 {
        let v = (i as f64 / 1000.).powi(5);
        assert!((range.value(range.fraction(v)) - v).abs() < 1e-10);
    }
    assert_eq!(range.fraction(0.), 0.);
    assert_eq!(range.value(0.), 0.);
    assert!(range.fraction(0.001) > 0.25);
    assert_eq!(range.fraction(1.), 1.);
}

#[test]
fn logarithmic_graph_drag_tracks_octaves_and_preserves_untouched_values() {
    let descriptor = oxitone_instruments::wavetable::descriptor();
    let mut parameter = crate::plugin::plot::tests::details(descriptor.clone())
        .parameters
        .into_iter()
        .find(|p| p.spec.id == "filter.cutoff")
        .unwrap();
    parameter.value = 1000.;
    let range = Range::frequency(20_000.);
    let mut binding = Binding::new(parameter, range, true, 600.);
    assert_eq!(binding.advance(0., 80., false), 1000.);
    let octave = 600. * 2f64.ln() / 1000f64.ln();
    assert!((binding.advance(octave, 0., false) - 2000.).abs() < 1e-8);
    assert!((binding.advance(-octave * 10., 0., true) - 1000.).abs() < 1e-8);
    assert_eq!(binding.advance(1e6, 0., false), binding.parameter.spec.max);
}
