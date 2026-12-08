use super::*;

#[test]
fn accepts_current_version() {
    assert!(check_protocol_version("1.0").is_ok());
    assert!(check_protocol_version("1.1").is_ok());
}

#[test]
fn rejects_unknown_major_and_newer_minor() {
    for version in ["2.0", "0.9", "1.8", "banana", "1", "1.0.0"] {
        let err = check_protocol_version(version).unwrap_err();
        assert_eq!(err.code, codes::PROTOCOL_VERSION_UNSUPPORTED, "{version}");
    }
}
