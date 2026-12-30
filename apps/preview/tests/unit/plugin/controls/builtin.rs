use super::*;

#[test]
fn exciter_keeps_the_full_descriptor_and_a_short_bipolar_dial_caption() {
    let fx = oxitone_mixer::builtin_effect_plugins();
    let exciter = fx
        .iter()
        .map(|p| p.descriptor())
        .find(|d| d.plugin_id == "oxitone.exciter")
        .unwrap();
    let dial = control(exciter, "color");
    assert_eq!(dial.label(), Some("Color"));
    let Control::Knob { parameter, .. } = dial else {
        panic!("expected the color dial");
    };
    assert_eq!(parameter, "color");
    let spec = exciter
        .parameters
        .iter()
        .find(|p| p.id == parameter)
        .unwrap();
    assert_eq!(spec.label, "Harmonic Color");
    assert_eq!((spec.min, spec.max), (-1., 1.));
}

#[test]
fn compact_dials_keep_direction_units_and_the_descriptor_binding() {
    use crate::plugin::plot::tests::details;
    let fx = oxitone_mixer::builtin_effect_plugins();
    for (name, id, label, input, expected) in [
        ("balance", "pan", "Stereo Pan", 0., "Center"),
        ("balance", "pan", "Stereo Pan", -0.42, "L 42%"),
        ("balance", "balance", "Balance", 1., "R 100%"),
        ("bass-contour", "punch", "Soft / Punch", -0.25, "-25%"),
        ("bass-contour", "punch", "Soft / Punch", 0.47, "+47%"),
        (
            "transient-shaper",
            "detectorHz",
            "Detector HP",
            1250.,
            "1.25 kHz",
        ),
    ] {
        let plugin = fx
            .iter()
            .map(|p| p.descriptor())
            .find(|d| d.plugin_id == format!("oxitone.{name}"))
            .unwrap();
        let dial = control(plugin, id);
        assert_eq!(dial.label(), Some(label));
        assert_eq!(dial.bindings(), [id]);
        let mut params = details(plugin.clone()).parameters;
        let p = params.iter_mut().find(|p| p.spec.id == id).unwrap();
        p.value = input;
        assert_eq!(p.display_value(), expected);
    }
    let mut params = details(oxitone_instruments::sampler::descriptor().clone()).parameters;
    let level = params.iter_mut().find(|p| p.spec.id == "level").unwrap();
    assert_eq!(level.display_value(), "100%");
    level.value = 1.47;
    assert_eq!(level.display_value(), "147%");
}
