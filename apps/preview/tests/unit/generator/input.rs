use super::{clean, value, Value};

#[test]
fn bound_text_and_preserve_multiline_ime_content() {
    let text = "手动输入\r\nedit\t1\u{0007}";
    assert_eq!(clean(text, true), "手动输入\nedit\t1");
    assert_eq!(clean(text, false), "手动输入 edit1");
    assert_eq!(clean(&"声".repeat(4097), true), "声".repeat(4096));
}

#[test]
fn numeric_edits_clear_or_reject_without_substituting_zero() {
    assert_eq!(value("   ", true), Ok(None));
    assert_eq!(value(" -1 ", true), Ok(Some(Value::from(-1.))));
    assert_eq!(
        value("  -1  ", false),
        Ok(Some(Value::String("  -1  ".into())))
    );
    for s in ["NaN", "-inf", "-", "abc"] {
        assert!(value(s, true).is_err());
    }
}
