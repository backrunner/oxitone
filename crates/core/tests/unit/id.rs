use super::*;

#[test]
fn recognizes_documented_prefixes() {
    assert_eq!(id_kind("trk_0001"), Some(IdKind::Track));
    assert_eq!(id_kind("mix_0002"), Some(IdKind::MixerChannel));
    assert_eq!(id_kind("auto_0003"), Some(IdKind::Automation));
    assert_eq!(id_kind("prj_0001"), None);
}

#[test]
fn validates_charset_and_length() {
    assert!(validate_id("chn_0001-x").is_ok());
    assert!(validate_id("").is_err());
    assert!(validate_id("has space").is_err());
    assert!(validate_id(&"x".repeat(129)).is_err());
}
