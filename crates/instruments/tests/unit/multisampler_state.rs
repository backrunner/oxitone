use super::*;
use serde_json::json;
#[test]
fn boundaries_and_invalid_regions() {
    let region = json!({"resource":"a","rootKey":60,"keyRange":[48,72],"velocityRange":[1,64]});
    let state = json!({"version":1,"regions":[region.clone()]});
    let resources = BTreeMap::from([("a".into(), "smp_a".into())]);
    let (_, lookup) = parse(&state, Some(&resources), "$").unwrap();
    assert_eq!(lookup[48 * 128 + 1], 0);
    assert_eq!(lookup[72 * 128 + 64], 0);
    assert_eq!(lookup[72 * 128 + 65], u16::MAX);
    assert!(parse(&state, None, "$").is_err());
    let mut tuned = state.clone();
    tuned["regions"][0]["tuneCents"] = json!(-12.5);
    assert_eq!(
        parse(&tuned, Some(&resources), "$").unwrap().0.regions[0].tune_cents,
        -12.5
    );
    assert_eq!(
        parse(&state, Some(&resources), "$").unwrap().0.regions[0].tune_cents,
        0.
    );
    for bad in [
        json!({"version":2,"regions":[region.clone()]}),
        json!({"version":1,"regions":[]}),
        json!({"version":1,"regions":[region.clone(),region.clone()]}),
    ] {
        assert_eq!(
            parse(&bad, Some(&resources), "$").unwrap_err().code,
            codes::INVALID_PROJECT
        );
    }
    for (field, value) in [
        ("keyRange", json!([72, 48])),
        ("keyRange", json!([0, 128])),
        ("velocityRange", json!([0, 127])),
        ("velocityRange", json!([65, 64])),
        ("gain", json!(5)),
        ("tuneCents", json!(100.5)),
        ("tuneCents", json!(-101)),
        ("rootKey", json!(128)),
        ("resource", json!("absent")),
    ] {
        let mut bad = state.clone();
        bad["regions"][0][field] = value;
        assert!(parse(&bad, Some(&resources), "$").is_err(), "{field}");
    }
}
