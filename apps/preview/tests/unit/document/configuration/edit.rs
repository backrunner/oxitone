use super::committed_value;

#[test]
fn typed_values_are_clamped_to_the_control_range() {
    assert_eq!(committed_value("0.25", (0., 1.)), Some(0.25));
    assert_eq!(committed_value("50", (0., 1.)), Some(1.));
    assert_eq!(committed_value("-3", (0., 1.)), Some(0.));
    assert_eq!(committed_value(" 1e-2 ", (0., 1.)), Some(0.01));
    assert_eq!(committed_value("inf", (0., 1.)), None);
    assert_eq!(committed_value("", (0., 1.)), None);
    assert_eq!(committed_value("1.", (-24., 24.)), Some(1.));
}
