use serde_json::json;

#[test]
fn equal_width_clips_cache_their_own_source_window() {
    let mut project = crate::engine::tests::engine().current.unwrap();
    let project = std::sync::Arc::get_mut(&mut project).unwrap();
    project.snapshot.automation.push(
        serde_json::from_value(json!({
            "id": "auto_window",
            "target": { "entityId": "chn_keys", "parameterId": "level" },
            "source": {
                "kind": "curve", "interpolation": "linear",
                "points": [
                    { "beat": { "numerator": 0, "denominator": 1 }, "value": 0.0 },
                    { "beat": { "numerator": 4, "denominator": 1 }, "value": 1.0 }
                ]
            }
        }))
        .unwrap(),
    );
    let first = project.curve_samples("auto_window", 0., 2., 2).unwrap();
    let last = project.curve_samples("auto_window", 2., 2., 2).unwrap();
    assert_eq!(&*first, &[0., 0.25, 0.5]);
    assert_eq!(&*last, &[0.5, 0.75, 1.]);
}
