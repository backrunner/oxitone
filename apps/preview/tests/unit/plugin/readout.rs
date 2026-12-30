use super::*;
use crate::plugin::plot::tests::details;

fn effect(name: &str, id: &str) -> ParameterDetail {
    let plugins = oxitone_mixer::builtin_effect_plugins();
    let plugin = plugins
        .iter()
        .map(|p| p.descriptor())
        .find(|p| p.plugin_id == format!("oxitone.{name}"))
        .unwrap();
    details(plugin.clone())
        .parameters
        .into_iter()
        .find(|p| p.spec.id == id)
        .unwrap()
}

#[test]
fn tuning_time_and_stereo_controls_express_their_physical_units() {
    for (plugin, id, input, want) in [
        ("gate", "attackMs", 0.01, "0.01 ms"),
        ("frequency-shifter", "shiftHz", 100., "+100 Hz"),
        ("frequency-shifter", "stereoHz", -0.84, "-0.84 Hz"),
        ("pitch-shifter", "shiftHz", 0., "0 Hz"),
        ("pitch-shifter", "cents", 24.6, "24.6 ct"),
        ("pitch-shifter", "semitones", -7., "-7 st"),
        ("chorus", "feedback", -0.75, "-75%"),
        ("tape", "bias", -0.001, "0%"),
        ("tape", "crosstalk", 0.07, "7%"),
        ("stereo-imager", "midWidth", 1.68, "168%"),
        ("compressor", "lfoPhase", 0.25, "90°"),
    ] {
        let mut p = effect(plugin, id);
        p.value = input;
        assert_eq!(p.display_value(), want, "{plugin} {id}");
    }
}

#[test]
fn declared_units_are_authoritative_for_third_party_parameter_names() {
    let mut p = effect("balance", "pan");
    p.readout = Readout::Descriptor;
    p.value = 0.4;
    assert_eq!(p.display_value(), "0.4");
    p.spec.id = "attackMs".to_string();
    p.spec.unit = ParameterUnit::Seconds;
    assert_eq!(p.display_value(), "400.0 ms");
    p.spec.id = "ratio".to_string();
    p.spec.unit = ParameterUnit::Db;
    assert_eq!(p.display_value(), "0.4 dB");
}

#[test]
fn common_subdivisions_are_exact_without_snapping_live_tempo_changes() {
    assert_eq!(beats(1. / 32.), "1/32 beat");
    assert_eq!(beats(0.5), "1/2 beat");
    assert_eq!(beats(2. / 3.), "2/3 beat");
    assert_eq!(beats(0.5007), "0.5007 beats");
    assert_eq!(beats(1.), "1 beat");
    assert_eq!(beats(2.5), "2.5 beats");
}
