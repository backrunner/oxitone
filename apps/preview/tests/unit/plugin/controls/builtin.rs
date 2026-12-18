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
