use super::*;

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
