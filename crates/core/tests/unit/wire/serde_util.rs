use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Holder {
    #[serde(with = "super::u64_string")]
    frame: u64,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "super::opt_u64_string"
    )]
    at: Option<u64>,
}

#[test]
fn u64_round_trips_as_decimal_string() {
    let holder = Holder {
        frame: u64::MAX,
        at: Some(42),
    };
    let json = serde_json::to_string(&holder).unwrap();
    assert_eq!(json, r#"{"frame":"18446744073709551615","at":"42"}"#);
    assert_eq!(serde_json::from_str::<Holder>(&json).unwrap(), holder);
}

#[test]
fn rejects_non_canonical_strings() {
    assert!(serde_json::from_str::<Holder>(r#"{"frame":"042"}"#).is_err());
    assert!(serde_json::from_str::<Holder>(r#"{"frame":"-1"}"#).is_err());
    assert!(serde_json::from_str::<Holder>(r#"{"frame":"18446744073709551616"}"#).is_err());
}
