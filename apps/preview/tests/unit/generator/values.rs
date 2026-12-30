use super::{submission, GeneratorField, Values};
use serde_json::json;

fn fields() -> Vec<GeneratorField> {
    serde_json::from_value(json!([
       {"id":"name","label":"Name","kind":"text","required":true},
       {"id":"seed","label":"Seed","kind":"number","min":-1,"max":100,"defaultNumber":-1},
       {"id":"type","label":"Style","kind":"select","options":["A","B"]},
       {"id":"split","label":"Split","kind":"toggle","required":true},
    ]))
    .unwrap()
}

#[test]
fn current_defaults_and_keys_match_the_visible_controls() {
    let mut draft = Values::from([("name".into(), json!("test")), ("removed".into(), json!(1))]);
    let values = submission(&fields(), Some(&draft)).unwrap();
    assert_eq!(values.len(), 4);
    assert!(!values.contains_key("removed"));
    assert_eq!(values["seed"], json!(-1.));
    assert_eq!(values["split"], false);
    assert_eq!(values["type"], "A");
    draft.insert("seed".into(), json!(100));
    assert_eq!(submission(&fields(), Some(&draft)).unwrap()["seed"], 100);
}

#[test]
fn stale_options_blank_text_and_out_of_range_numbers_are_not_submitted() {
    for (key, value, label) in [
        ("name", json!("  "), "Name"),
        ("type", json!("X"), "Style"),
        ("seed", json!(101), "Seed"),
        ("seed", json!(-2), "Seed"),
        ("seed", json!("0"), "Seed"),
        ("split", json!("false"), "Split"),
    ] {
        let mut draft = Values::from([("name".into(), json!("test"))]);
        draft.insert(key.into(), value);
        assert!(submission(&fields(), Some(&draft))
            .unwrap_err()
            .contains(label));
    }
}
