use super::ParameterSmoothing;
#[test]
fn one_pole_uses_only_public_wire_spelling() {
    assert_eq!(
        serde_json::to_string(&ParameterSmoothing::OnePole).unwrap(),
        "\"one-pole\""
    );
    assert_eq!(
        serde_json::from_str::<ParameterSmoothing>("\"one-pole\"").unwrap(),
        ParameterSmoothing::OnePole
    );
    assert!(serde_json::from_str::<ParameterSmoothing>("\"onePole\"").is_err());
}
