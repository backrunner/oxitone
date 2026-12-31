use super::parse_package_spec;

#[test]
fn presents_the_compatible_update_and_marks_a_cached_registry() {
    let entry: super::CatalogEntry = serde_json::from_value(serde_json::json!({
        "handle":"a","pluginId":"demo.gain","pluginVersion":"1.0.0",
        "displayName":"Gain","vendor":"Demo","kind":"effect","source":"oxp-global",
        "availability":"available","validation":"unverified","parameters":[],"usages":[],
        "hostRange":">=0.1.0 <0.2.0",
        "registryStatus":{"status":"available","version":"1.2.0","cached":true}
    }))
    .unwrap();
    assert_eq!(entry.host_range.as_deref(), Some(">=0.1.0 <0.2.0"));
    let status = entry.registry_status.unwrap();
    assert_eq!(status.status, "available");
    assert_eq!(status.label(), "Update available · 1.2.0 (cached)");
}

#[test]
fn filters_match_printed_and_source_names_without_renaming_external_plugins() {
    let mut e: super::CatalogEntry = serde_json::from_value(serde_json::json!({
        "handle":"a","pluginId":"oxitone.dynamic-eq","pluginVersion":"1.0.0",
        "displayName":"dynamic-eq","vendor":"Oxitone","kind":"effect","source":"builtin",
        "availability":"available","validation":"valid","parameters":[],"usages":[]
    }))
    .unwrap();
    assert_eq!(e.title(), "Dynamic EQ");
    for q in ["dynamic eq", "oxitone.dynamic-eq", "Filter & EQ"] {
        assert!(e.matches(2, q));
        assert!(!e.matches(1, q));
    }
    e.source = "package".into();
    e.display_name = "My.dynamic/EQ".into();
    assert_eq!(e.title(), "My.dynamic/EQ");
    assert_eq!(e.family(), "Effect");
}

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
