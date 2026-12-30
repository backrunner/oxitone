use super::{pair, GeneratorField};

#[test]
fn desktop_and_narrow_generator_field_spans() {
    let mut text: GeneratorField =
        serde_json::from_str(r#"{"id":"notes","kind":"textarea","label":"Notes"}"#).unwrap();
    assert!(pair(&text, &text, 630.));
    assert!(!pair(&text, &text, 410.));
    text.required = Some(true);
    assert!(!pair(&text, &text, 840.));
    let mut select: GeneratorField = serde_json::from_str(
        r#"{"id":"stems","kind":"select","label":"Stems","options":["All","Off"]}"#,
    )
    .unwrap();
    assert!(pair(&select, &select, 630.));
    assert!(!pair(&select, &text, 630.));
    select.options = Some(vec!["A long option".into(); 5]);
    assert!(!pair(&select, &select, 630.));
}
