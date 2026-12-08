use super::parse_package_spec;

#[test]
fn parses_scoped_and_unscoped_package_specs() {
    assert_eq!(parse_package_spec("synth"), Some(("synth".into(), None)));
    assert_eq!(
        parse_package_spec("synth@1.2.3"),
        Some(("synth".into(), Some("1.2.3".into())))
    );
    assert_eq!(
        parse_package_spec("@acme/synth@2.0.0"),
        Some(("@acme/synth".into(), Some("2.0.0".into())))
    );
    assert_eq!(
        parse_package_spec("@acme/synth"),
        Some(("@acme/synth".into(), None))
    );
    assert_eq!(parse_package_spec("@acme/synth@"), None);
    for invalid in [
        "",
        "@acme",
        "@acme/a/b",
        "two packages",
        "../file",
        "--force",
        "synth@v 2",
        "synth@@latest",
    ] {
        assert_eq!(parse_package_spec(invalid), None);
    }
}
