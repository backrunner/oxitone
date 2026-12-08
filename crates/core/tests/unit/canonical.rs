use super::*;

fn fmt(v: f64) -> String {
    format_f64_js(v).unwrap()
}

#[test]
fn floats_match_ecmascript_tostring() {
    // Expected strings are the exact ECMAScript Number::toString results.
    assert_eq!(fmt(0.0), "0");
    assert_eq!(fmt(-0.0), "0");
    assert_eq!(fmt(120.0), "120");
    assert_eq!(fmt(-1.0), "-1");
    assert_eq!(fmt(0.5), "0.5");
    assert_eq!(fmt(0.1), "0.1");
    assert_eq!(fmt(0.72), "0.72");
    assert_eq!(fmt(0.04), "0.04");
    assert_eq!(fmt(0.000025), "0.000025");
    assert_eq!(fmt(0.000001), "0.000001");
    assert_eq!(fmt(1e-7), "1e-7");
    assert_eq!(fmt(1.5e-7), "1.5e-7");
    assert_eq!(fmt(1e20), "100000000000000000000");
    assert_eq!(fmt(1e21), "1e+21");
    assert_eq!(fmt(123.456), "123.456");
    assert_eq!(fmt(960.0), "960");
    assert_eq!(fmt(-12.5), "-12.5");
    assert_eq!(fmt(0.14773134794086218), "0.14773134794086218");
}

#[test]
fn rejects_non_finite() {
    assert!(format_f64_js(f64::NAN).is_err());
    assert!(format_f64_js(f64::INFINITY).is_err());
}

#[test]
fn canonicalize_sorts_keys_and_id_arrays() {
    let value: Value = serde_json::json!({
        "b": 1,
        "a": [{"id": "z_9"}, {"id": "a_1"}, 7],
        "c": [{"id": "b_2"}, {"id": "a_1"}],
    });
    let text = write_canonical(&value).unwrap();
    let expected = "{\n  \"a\": [\n    {\n      \"id\": \"z_9\"\n    },\n    {\n      \"id\": \"a_1\"\n    },\n    7\n  ],\n  \"b\": 1,\n  \"c\": [\n    {\n      \"id\": \"a_1\"\n    },\n    {\n      \"id\": \"b_2\"\n    }\n  ]\n}\n";
    assert_eq!(text, expected);
}

#[test]
fn empty_containers_stay_inline() {
    let text = write_canonical(&serde_json::json!({"a": [], "o": {}})).unwrap();
    assert_eq!(text, "{\n  \"a\": [],\n  \"o\": {}\n}\n");
}

#[test]
fn string_escapes_match_json_stringify() {
    let text = write_canonical(&serde_json::json!("\u{1}\n\"\\")).unwrap();
    assert_eq!(text, "\"\\u0001\\n\\\"\\\\\"\n");
}
