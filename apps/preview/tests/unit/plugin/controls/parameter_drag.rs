use super::*;

#[test]
fn host_mix_keeps_whole_percents_across_panel_widths_without_stepping_other_values() {
    use oxitone_graph::builtin_params::{insert_parameter, InsertParam};

    let mut mix = ParameterDetail {
        spec: insert_parameter(InsertParam::Mix),
        readout: crate::plugin::readout::Readout::Descriptor,
        value: 1.,
        host: true,
        explicit: true,
        automation: Vec::new(),
    };
    // Reproduce native f32 pointer subtraction, including fractional rail lengths.
    for (left, width) in [(714_f32, 108_f32), (641.5, 76.), (803., 135.)] {
        let dx = f64::from((left - width * 0.3) - left);
        let mut drag = Drag::Fader(width).bind(&mix);
        assert_eq!(drag.advance(dx, 0., false), 0.7);
        assert_eq!(drag.advance(-dx, 0., false), 1.);
    }
    let mut drag = Drag::Fader(108.).bind(&mix);
    let fine = drag.advance(-0.5, 0., true);
    assert_eq!(fine, 1. - 0.05 / 108.);
    mix.value = 0.70000005;
    let mut drag = Drag::Fader(108.).bind(&mix);
    assert_eq!(drag.advance(0., 15., false), mix.value);
    assert!(drag.advance(-1., 0., true) < mix.value);
    assert_eq!(drag.advance(1., 0., true), mix.value);

    // An author's parameter named "mix" is a separate, continuous control.
    mix.value = 1.;
    mix.host = false;
    let dx = f64::from(-32.399994_f32);
    let mut drag = Drag::Fader(108.).bind(&mix);
    assert_eq!(drag.advance(dx, 0., false), 1. + dx / 108.);
    assert_ne!(drag.parameter.value, 0.7);
}

#[test]
fn horizontal_rails_follow_the_thumb_at_any_width_and_respect_shift() {
    let descriptor = oxitone_instruments::wavetable::descriptor();
    let mut parameter = crate::plugin::plot::tests::details(descriptor.clone())
        .parameters
        .into_iter()
        .find(|p| p.spec.id == "oscA.position")
        .unwrap();
    parameter.value = 0.5;
    for width in [76., 135., 312., 388., 774.] {
        let mut drag = Drag::Fader(width).bind(&parameter);
        let dx = f64::from(width) * 0.25;
        assert_eq!(drag.advance(0., 80., false), 0.5);
        assert!((drag.advance(dx, 0., false) - 0.75).abs() < 1e-9);
        assert!((drag.advance(-dx, 0., true) - 0.725).abs() < 1e-9);
    }
    assert!((Drag::Dial.bind(&parameter).advance(30., -36., false) - 0.7).abs() < 1e-9);
    assert!((Drag::Waveform.bind(&parameter).advance(-36., 30., false) - 0.3).abs() < 1e-9);
}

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
    assert_eq!(binding.advance(-octave * 10., 0., true), 1000.);
    assert_eq!(binding.advance(1e6, 0., false), binding.parameter.spec.max);
}

#[test]
fn returning_to_the_source_never_serializes_roundoff() {
    let mut p =
        crate::plugin::plot::tests::details(oxitone_instruments::wavetable::descriptor().clone())
            .parameters
            .into_iter()
            .find(|p| p.spec.id == "filter.cutoff")
            .unwrap();
    let range = Range::frequency(20_000.);
    for original in [300., 440., 1000., 2410., 3850.75] {
        p.value = original;
        let mut b = Binding::new(p.clone(), range, true, 640.);
        for _ in 0..60 {
            b.advance(0.25, 0., false);
        }
        assert!(b.parameter.value > original);
        for _ in 0..60 {
            b.advance(-2.5, 0., true);
        }
        assert_eq!(b.parameter.value.to_bits(), original.to_bits());
        assert_eq!(b.advance(0., 120., true), original);
        assert_ne!(b.advance(0.01, 0., true), original);
    }
}
