use super::*;

#[test]
fn display_includes_code_and_message() {
    let err = OxitoneError::with_path(codes::AUTOMATION_POINTS, "empty points", "$.source.points");
    assert_eq!(err.to_string(), "AutomationPoints: empty points");
    assert_eq!(err.path.as_deref(), Some("$.source.points"));
}
