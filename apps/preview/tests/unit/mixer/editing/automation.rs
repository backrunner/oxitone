use super::{AutomationTarget, ParameterAutomation};

#[test]
fn request_matches_the_document_protocol_shape() {
    let edit = ParameterAutomation {
        target: AutomationTarget::BusInsert {
            index: 1,
            slot: 0,
            plugin_id: "oxitone.delay".into(),
            plugin_version: "1.0.0".into(),
        },
        scope: "effectHost".into(),
        parameter: "mix".into(),
        value: 0.35,
        interpolation: None,
        start_beat: 0.,
        duration_beats: 16.,
        track_name: "Delay mix".into(),
    };
    let json = serde_json::to_value(&edit).unwrap();
    assert_eq!(json["target"]["kind"], "busInsert");
    assert_eq!(json["target"]["pluginVersion"], "1.0.0");
    assert_eq!(json["durationBeats"], 16.);
    assert_eq!(json["trackName"], "Delay mix");
    assert!(json.get("interpolation").is_none());

    let step_edit = ParameterAutomation {
        target: AutomationTarget::Instrument {
            index: 0,
            plugin_id: "oxitone.wavetable".into(),
            plugin_version: "1.0.0".into(),
        },
        scope: "plugin".into(),
        parameter: "oscA.wavetable".into(),
        value: 0.5,
        interpolation: Some("step".into()),
        start_beat: 0.,
        duration_beats: 8.,
        track_name: "Wavetable Wave".into(),
    };
    let step_json = serde_json::to_value(&step_edit).unwrap();
    assert_eq!(step_json["target"]["kind"], "instrument");
    assert_eq!(step_json["scope"], "plugin");
    assert_eq!(step_json["interpolation"], "step");
}
