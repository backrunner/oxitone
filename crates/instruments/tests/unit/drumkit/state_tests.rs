use super::*;
use serde_json::json;

#[test]
fn validates_boundaries_defaults_and_rejects_invalid_regions() {
    let region = json!({
        "resource": "pad_0",
        "rootKey": 42,
        "keyRange": [42, 42],
        "velocityRange": [1, 127],
        "role": "hat",
        "chokeGroup": 1
    });
    let state = json!({"version": 1, "regions": [region.clone()]});
    let resources = BTreeMap::from([("pad_0".into(), "smp_hat".into())]);
    let (parsed, lookup) = parse(&state, Some(&resources), "$").unwrap();
    assert_eq!(parsed.regions[0].role, Role::Hat);
    assert_eq!(parsed.regions[0].gain, 1.0);
    assert_eq!(parsed.regions[0].pan, 0.0);
    assert_eq!(parsed.regions[0].tune_semitones, 0.0);
    assert_eq!(parsed.regions[0].choke_group, 1);
    assert_eq!(lookup[42 * 128 + 1], 0);
    assert_eq!(lookup[42 * 128 + 127], 0);
    assert_eq!(lookup[43 * 128 + 64], u16::MAX);
    assert!(parse(&state, None, "$").is_err());

    for bad in [
        json!({"version": 2, "regions": [region.clone()]}),
        json!({"version": 1, "regions": []}),
        json!({"version": 1, "regions": [region.clone(), region.clone()]}),
    ] {
        assert_eq!(
            parse(&bad, Some(&resources), "$").unwrap_err().code,
            codes::INVALID_PROJECT
        );
    }
    for (field, value) in [
        ("keyRange", json!([43, 42])),
        ("keyRange", json!([0, 128])),
        ("velocityRange", json!([0, 127])),
        ("velocityRange", json!([65, 64])),
        ("gain", json!(5)),
        ("pan", json!(-1.5)),
        ("tuneSemitones", json!(25)),
        ("chokeGroup", json!(17)),
        ("role", json!("brass")),
        ("resource", json!("absent")),
    ] {
        let mut bad = state.clone();
        bad["regions"][0][field] = value;
        assert!(parse(&bad, Some(&resources), "$").is_err(), "{field}");
    }
}
